use super::{
    super::{
        CartridgeProbe, CartridgeRead, computed_cartridge_hash,
        receipt::{RecordedPlacement, bind_prepared_output},
        write_ra_observation,
    },
    ArchiveReadLimits, CartridgeSystem, Library, PreparationSourceFormat, ProbeSource, Result,
    apple2_desktop_extension, desktop_nintendo_ds_extension, matches_extension, probe_source,
    read_cartridge_source, selected_listing, verified_arduboy_package, verified_seekable_cartridge,
};
use crate::{
    Availability, Compatibility, Error, LibraryEntry, inventory, jobs,
    paths::{try_claim_scan, workspace_files},
    scanner::{CopyObservation, observe_verified_copy},
    store::copy_relink::{FileLocation, location_is_occupied},
};
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Debug, Deserialize, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaPreparedCopyOpenRequest {
    pub source_copy_id: String,
    pub source_sha256: String,
    pub output: PathBuf,
    pub output_sha256: String,
    pub output_bytes: u32,
    pub ra_hash: String,
    pub system_id: u32,
    pub page_game_id: u32,
    pub listing_capture_sha256: String,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RaPreparedCopyOpen {
    Opened { entry: Box<LibraryEntry> },
    OutsideLibraryFolder,
    ReceiptForAnotherSource,
    ReceiptVersionChanged,
    ReceiptNotRecorded,
    SourceChanged,
    OutputMissing,
    OutputChanged,
    ListingChanged,
    LocationOccupied,
    ReadLimitExceeded,
}

impl Library {
    /// Add one raw prepared image to its source's registered folder without scanning other files.
    pub async fn open_prepared_ra_copy(
        &self,
        request: RaPreparedCopyOpenRequest,
    ) -> Result<RaPreparedCopyOpen> {
        self.open_prepared_copy(request, false, None).await
    }

    /// Open a desktop preparation receipt after checking its original and separate output.
    pub async fn open_desktop_prepared_ra_copy(
        &self,
        request: RaPreparedCopyOpenRequest,
    ) -> Result<RaPreparedCopyOpen> {
        self.open_prepared_copy(request, true, None).await
    }

    pub(in crate::store::ra_identity) async fn open_prepared_copy(
        &self,
        request: RaPreparedCopyOpenRequest,
        desktop: bool,
        placement: Option<&RecordedPlacement>,
    ) -> Result<RaPreparedCopyOpen> {
        use RaPreparedCopyOpen as Outcome;

        // A recorded receipt preserves its original capture. Re-entry checks the
        // same version against the current unique listing.
        let expected_capture = placement
            .is_none()
            .then_some(request.listing_capture_sha256.as_str());

        let Some(
            cartridge @ (CartridgeSystem::Nes
            | CartridgeSystem::MegaDrive
            | CartridgeSystem::MasterSystem
            | CartridgeSystem::GameGear
            | CartridgeSystem::Sega32x
            | CartridgeSystem::Sg1000
            | CartridgeSystem::Atari2600
            | CartridgeSystem::Atari7800
            | CartridgeSystem::AtariLynx
            | CartridgeSystem::AtariJaguar
            | CartridgeSystem::NeoGeoPocket
            | CartridgeSystem::WonderSwan
            | CartridgeSystem::VirtualBoy
            | CartridgeSystem::PokemonMini
            | CartridgeSystem::FamicomDisk
            | CartridgeSystem::Nintendo64
            | CartridgeSystem::Snes
            | CartridgeSystem::NintendoDs
            | CartridgeSystem::NintendoDsi
            | CartridgeSystem::GameBoy
            | CartridgeSystem::GameBoyColor
            | CartridgeSystem::GameBoyAdvance
            | CartridgeSystem::PcEngine
            | CartridgeSystem::Apple2
            | CartridgeSystem::Msx
            | CartridgeSystem::AmstradCpc
            | CartridgeSystem::Pc8800
            | CartridgeSystem::MegaDuck
            | CartridgeSystem::NeoGeoCartridge
            | CartridgeSystem::ColecoVision
            | CartridgeSystem::Vectrex
            | CartridgeSystem::ChannelF
            | CartridgeSystem::Supervision
            | CartridgeSystem::ElektorTvc
            | CartridgeSystem::Uzebox
            | CartridgeSystem::Arduboy),
        ) = CartridgeSystem::for_system(request.system_id).filter(|cartridge| {
            desktop
                || (!cartridge.is_dedicated_desktop_image()
                    && !matches!(
                        cartridge,
                        CartridgeSystem::Arduboy
                            | CartridgeSystem::VirtualBoy
                            | CartridgeSystem::Msx
                            | CartridgeSystem::PokemonMini
                            | CartridgeSystem::NintendoDs
                            | CartridgeSystem::NintendoDsi
                    ))
        })
        else {
            return Ok(Outcome::OutputChanged);
        };
        let format = if matches!(cartridge, CartridgeSystem::Arduboy) {
            PreparationSourceFormat::ArduboyPackage
        } else if requires_identical_raw_source(cartridge, desktop) {
            PreparationSourceFormat::Raw
        } else {
            PreparationSourceFormat::Auto
        };
        let identical_copy = format != PreparationSourceFormat::Auto;
        let verify_original = desktop || identical_copy;
        // These operations preserve the complete image, including package metadata and headers.
        if identical_copy && request.output_sha256 != request.source_sha256 {
            return Ok(Outcome::OutputChanged);
        }
        let limits = self
            .ra_read_limits
            .resolve(ArchiveReadLimits::for_seekable_desktop(request.system_id));
        let read_limit = limits
            .source_bytes
            .min(limits.decoded_bytes)
            .min(isize::MAX as u64 - 1);
        if u64::from(request.output_bytes) > read_limit {
            return Ok(Outcome::ReadLimitExceeded);
        }
        let database = self.database_path.clone();
        let _lock = tokio::task::spawn_blocking(move || try_claim_scan(&database))
            .await??
            .ok_or(Error::ScanInProgress)?;
        let mut read = self.pool.acquire().await?;
        if let Some(placement) = placement {
            placement
                .require_current(&mut read, &request.source_copy_id)
                .await?;
        }
        let Some(source) = probe_source(&mut read, &request.source_copy_id)
            .await?
            .filter(|source| {
                source.availability == "present" && source.sha256 == request.source_sha256
            })
        else {
            return Ok(Outcome::SourceChanged);
        };
        let root = Path::new(&source.locator);
        let Ok(relative) = request.output.strip_prefix(root) else {
            return Ok(Outcome::OutsideLibraryFolder);
        };
        let relative_text = relative
            .to_str()
            .ok_or_else(|| Error::UnsupportedPath(request.output.clone()))?;
        let existing = inventory::entry_at_path(&mut read, &source.root_id, relative_text).await?;
        drop(read);
        let known_copy_id = placement.and_then(RecordedPlacement::output_copy_id);
        let acceptable = |entry: Option<&LibraryEntry>| {
            known_copy_id.is_none_or(|id| entry.is_some_and(|entry| entry.id == id))
                && entry.is_none_or(|entry| {
                    entry.id != request.source_copy_id
                        && entry.sha256 == request.output_sha256
                        && entry.size_bytes == u64::from(request.output_bytes)
                        && (entry.availability != Availability::Missing || placement.is_some())
                })
        };
        if !acceptable(existing.as_ref()) {
            return Ok(Outcome::LocationOccupied);
        }
        let valid_extension = if format == PreparationSourceFormat::ArduboyPackage {
            matches_extension(&request.output, "arduboy")
        } else if matches!(cartridge, CartridgeSystem::Msx) {
            matches_extension(&request.output, "cas")
        } else if let Some(extension) = desktop_nintendo_ds_extension(cartridge) {
            matches_extension(&request.output, extension)
        } else {
            cartridge
                .output_extensions()
                .iter()
                .any(|extension| matches_extension(&request.output, extension))
        };
        if !valid_extension || workspace_files(&self.database_path).contains(&request.output) {
            return Ok(Outcome::OutputChanged);
        }
        let source_observation = if verify_original {
            let Ok(expected_bytes) = u64::try_from(source.size_bytes) else {
                return Ok(Outcome::SourceChanged);
            };
            if identical_copy
                && (expected_bytes != u64::from(request.output_bytes)
                    || PreparationSourceFormat::for_reviewed_copy(
                        request.system_id,
                        Path::new(&source.relative_path),
                    ) != Some(format))
            {
                return Ok(Outcome::SourceChanged);
            }
            if expected_bytes > limits.source_bytes {
                return Ok(Outcome::ReadLimitExceeded);
            }
            let selected = source.clone();
            match tokio::task::spawn_blocking(move || {
                observe_verified_copy(
                    Path::new(&selected.locator),
                    Path::new(&selected.relative_path),
                    expected_bytes,
                    &selected.sha256,
                    selected.windows_ntfs_identity.as_deref(),
                )
            })
            .await?
            {
                Ok(Some(observation)) => Some(observation),
                Ok(None) | Err(Error::ScanSource { .. }) => return Ok(Outcome::SourceChanged),
                Err(error) => return Err(error),
            }
        } else {
            None
        };
        let output = request.output.clone();
        let target = ProbeSource {
            root_id: source.root_id.clone(),
            locator: source.locator.clone(),
            windows_ntfs_identity: source.windows_ntfs_identity.clone(),
            relative_path: relative_text.into(),
            size_bytes: i64::from(request.output_bytes),
            sha256: request.output_sha256.clone(),
            availability: "present".into(),
        };
        let ra_hash = request.ra_hash.clone();
        let verified = tokio::task::spawn_blocking(move || {
            if let Some(refusal) = output_path_refusal(&output) {
                return Ok(Err(refusal));
            }
            verify_output(output, target, cartridge, limits, &ra_hash, format)
                .map(|verified| verified.ok_or(Outcome::OutputChanged))
        })
        .await??;
        let current_id = existing.as_ref().map_or("", |entry| entry.id.as_str());
        let verified = match verified {
            Ok(verified) => verified,
            Err(Outcome::OutputMissing) => {
                return self
                    .check_missing_prepared_output(
                        &request,
                        root,
                        current_id,
                        expected_capture,
                        placement,
                    )
                    .await;
            }
            Err(refusal) => return Ok(refusal),
        };
        if matches!(cartridge, CartridgeSystem::Apple2)
            && apple2_desktop_extension(Path::new(&source.relative_path))
                != verified.entry.extension.as_deref()
        {
            return Ok(Outcome::SourceChanged);
        }
        // The prepared file must remain an independent copy even if a replacement
        // points at the same bytes through a different directory entry.
        if let Some(original) = &source_observation
            && original.file_identity()? == verified.observation.file_identity()?
        {
            return Ok(Outcome::OutputChanged);
        }
        let occupied = {
            let mut read = self.pool.acquire().await?;
            location_is_occupied(&mut read, &verified.location, current_id).await?
        };
        if occupied {
            return Ok(Outcome::LocationOccupied);
        }

        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        if let Some(placement) = placement {
            placement
                .require_current(&mut write, &request.source_copy_id)
                .await?;
        }
        if verify_original
            && probe_source(&mut write, &request.source_copy_id)
                .await?
                .as_ref()
                != Some(&source)
        {
            return Ok(Outcome::SourceChanged);
        }
        if !prepared_listing_matches(&mut write, &request, expected_capture).await? {
            return Ok(Outcome::ListingChanged);
        }
        let existing = inventory::entry_at_path(&mut write, &source.root_id, relative_text).await?;
        if !acceptable(existing.as_ref()) {
            return Ok(Outcome::LocationOccupied);
        }
        let entry = match existing {
            Some(entry) if entry.availability == Availability::Missing => {
                inventory::restore_prepared_copy(&mut write, entry, verified.entry.scanned_at)
                    .await?
            }
            Some(entry) => entry,
            None => inventory::insert_prepared_copy(&mut write, verified.entry).await?,
        };
        if desktop {
            bind_prepared_output(&mut write, &request, placement, &entry.id).await?;
        }
        write_ra_observation(&mut write, &entry.id, request.system_id, &verified.probe).await?;
        inventory::advance_revision(&mut write).await?;
        let entry_path = entry.path.clone();
        let checked = tokio::task::spawn_blocking(move || {
            verified.observation.recheck()?;
            verified.location.recheck_parent()?;
            if !output_has_receipt_path(Path::new(&entry_path)) {
                return Ok(Err(Outcome::OutputChanged));
            }
            if let Some(source) = &source_observation
                && source.recheck().is_err()
            {
                return Ok(Err(Outcome::SourceChanged));
            }
            Ok::<_, Error>(Ok((verified.observation, source_observation)))
        })
        .await??;
        let observations = match checked {
            Ok(observations) => observations,
            Err(outcome) => return Ok(outcome),
        };
        write.commit().await?;
        drop(observations);
        Ok(Outcome::Opened {
            entry: Box::new(entry),
        })
    }

    async fn check_missing_prepared_output(
        &self,
        request: &RaPreparedCopyOpenRequest,
        root: &Path,
        current_id: &str,
        expected_capture: Option<&str>,
        placement: Option<&RecordedPlacement>,
    ) -> Result<RaPreparedCopyOpen> {
        let output = request.output.clone();
        let root = root.to_owned();
        let location =
            tokio::task::spawn_blocking(move || FileLocation::capture_destination(&output, &root))
                .await??;
        let mut read = self.pool.acquire().await?;
        if let Some(placement) = placement {
            placement
                .require_current(&mut read, &request.source_copy_id)
                .await?;
        }
        if location_is_occupied(&mut read, &Arc::new(location), current_id).await? {
            return Ok(RaPreparedCopyOpen::LocationOccupied);
        }
        if !prepared_listing_matches(&mut read, request, expected_capture).await? {
            return Ok(RaPreparedCopyOpen::ListingChanged);
        }
        Ok(RaPreparedCopyOpen::OutputMissing)
    }
}

async fn prepared_listing_matches(
    connection: &mut SqliteConnection,
    request: &RaPreparedCopyOpenRequest,
    expected_capture: Option<&str>,
) -> Result<bool> {
    Ok(selected_listing(
        connection,
        request.system_id,
        request.page_game_id,
        &request.ra_hash,
    )
    .await?
    .is_some_and(|listing| {
        expected_capture.is_none_or(|capture| listing.capture_sha256 == capture)
    }))
}

struct VerifiedOutput {
    entry: LibraryEntry,
    probe: CartridgeProbe,
    observation: CopyObservation,
    location: Arc<FileLocation>,
}

fn output_has_receipt_path(path: &Path) -> bool {
    // Scanner publication keys use the spelling seen in directory entries.
    // On Windows an obsolete spelling may still open after a case-only rename.
    fs::canonicalize(path).is_ok_and(|resolved| resolved == path)
}

fn output_path_refusal(path: &Path) -> Option<RaPreparedCopyOpen> {
    match fs::canonicalize(path) {
        Ok(resolved) if resolved == path => None,
        // A dangling symlink or unavailable parent is not an unused recorded filename.
        Err(error)
            if error.kind() == ErrorKind::NotFound
                && fs::symlink_metadata(path)
                    .is_err_and(|error| error.kind() == ErrorKind::NotFound)
                && path.parent().is_some_and(output_has_receipt_path) =>
        {
            Some(RaPreparedCopyOpen::OutputMissing)
        }
        _ => Some(RaPreparedCopyOpen::OutputChanged),
    }
}

fn requires_identical_raw_source(cartridge: CartridgeSystem, desktop: bool) -> bool {
    matches!(
        cartridge,
        CartridgeSystem::Sega32x
            | CartridgeSystem::Sg1000
            | CartridgeSystem::Atari2600
            | CartridgeSystem::Atari7800
            | CartridgeSystem::AtariLynx
            | CartridgeSystem::AtariJaguar
            | CartridgeSystem::NeoGeoPocket
            | CartridgeSystem::WonderSwan
            | CartridgeSystem::FamicomDisk
    ) || (desktop
        && (cartridge.is_dedicated_desktop_image()
            || matches!(
                cartridge,
                CartridgeSystem::MegaDrive
                    | CartridgeSystem::MasterSystem
                    | CartridgeSystem::GameGear
                    | CartridgeSystem::Nintendo64
                    | CartridgeSystem::Snes
                    | CartridgeSystem::Msx
                    | CartridgeSystem::VirtualBoy
                    | CartridgeSystem::PokemonMini
                    | CartridgeSystem::NintendoDs
                    | CartridgeSystem::NintendoDsi
            )))
}

fn verify_output(
    output: PathBuf,
    target: ProbeSource,
    cartridge: CartridgeSystem,
    limits: ArchiveReadLimits,
    expected_ra_hash: &str,
    format: PreparationSourceFormat,
) -> Result<Option<VerifiedOutput>> {
    let (extension, ra_hash, raw_input) = if let (Some(dsi), Some(extension)) = (
        cartridge.nintendo_ds_mode(),
        desktop_nintendo_ds_extension(cartridge),
    ) {
        let Ok((_image, hash)) =
            verified_seekable_cartridge(&target, cartridge, dsi, limits, CartridgeRead::RawOnly)?
        else {
            return Ok(None);
        };
        (extension, hash, true)
    } else if format == PreparationSourceFormat::ArduboyPackage {
        let Ok((_, hash)) = verified_arduboy_package(&target, limits)? else {
            return Ok(None);
        };
        ("arduboy", hash, false)
    } else {
        let Ok(bytes) = read_cartridge_source(&target, limits)? else {
            return Ok(None);
        };
        let raw_input = PreparationSourceFormat::Raw.accepts(&bytes);
        if format == PreparationSourceFormat::Raw && !raw_input {
            return Ok(None);
        }
        let extension = cartridge.prepared_extension(&bytes);
        if !matches_extension(&output, extension) {
            return Ok(None);
        }
        let Ok(hash) = cartridge.hash(&bytes) else {
            return Ok(None);
        };
        (extension, hash, raw_input)
    };
    if ra_hash != expected_ra_hash {
        return Ok(None);
    }
    let probe = CartridgeProbe {
        result: computed_cartridge_hash(cartridge, ra_hash, &target.sha256),
        raw_input,
    };
    let root = Path::new(&target.locator);
    let relative = Path::new(&target.relative_path);
    let size_bytes = target.size_bytes as u64;
    let Some(observation) = observe_verified_copy(
        root,
        relative,
        size_bytes,
        &target.sha256,
        target.windows_ntfs_identity.as_deref(),
    )?
    else {
        return Ok(None);
    };
    let location = Arc::new(FileLocation::capture(&output, root, &observation)?);
    let file_name = relative
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| Error::UnsupportedPath(output.clone()))?;
    let time = jobs::now();
    Ok(Some(VerifiedOutput {
        entry: LibraryEntry {
            id: String::new(),
            root_id: target.root_id,
            path: output
                .to_str()
                .ok_or_else(|| Error::UnsupportedPath(output.clone()))?
                .into(),
            file_name: file_name.into(),
            relative_path: target.relative_path,
            extension: Some(extension.into()),
            sha256: target.sha256,
            size_bytes,
            compatibility: Compatibility::NotChecked,
            availability: Availability::Present,
            first_seen_at: time.clone(),
            scanned_at: time,
        },
        probe,
        observation,
        location,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ArchiveReadLimitOverrides, LibraryPageRequest, RaIdentityState};
    use sha2::{Digest, Sha256};

    #[tokio::test]
    async fn opens_only_the_verified_output_and_keeps_the_same_copy_after_rescan() {
        let folder = tempfile::tempdir().unwrap();
        let games = folder.path().join("games");
        fs::create_dir(&games).unwrap();
        let original = games.join("source.nes");
        let save = games.join("source.srm");
        let mut bytes = vec![0_u8; 16 + 16_384];
        bytes[..4].copy_from_slice(b"NES\x1a");
        bytes[4] = 1;
        fs::write(&original, &bytes).unwrap();
        fs::write(&save, b"original save").unwrap();
        let library = Library::open(folder.path().join("collection.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let initial = library.snapshot().await.unwrap();
        let source = initial
            .entries
            .iter()
            .find(|entry| entry.file_name == "source.nes")
            .unwrap();
        let revision_before_import = library.library_overview().await.unwrap().revision;

        let mut prepared = bytes.clone();
        prepared[17] = 41;
        let ra_hash = rabbitden_rcheevos::hash_ines(&prepared).unwrap();
        let capture = folder.path().join("hashes.json");
        fs::write(
            &capture,
            serde_json::to_vec(&serde_json::json!({
                "formatVersion": 1, "systemId": 7, "pageGameId": 99,
                "sourceUrl": "https://retroachievements.org/game/99/hashes",
                "title": "Synthetic preparation target",
                "capturedAt": "2026-01-01T00:00:00Z", "listedHashCount": 1,
                "hashes": [{ "md5": ra_hash, "labels": ["synthetic"] }]
            }))
            .unwrap(),
        )
        .unwrap();
        let listing = library.import_ra_capture(&capture).await.unwrap();
        let revision = library.library_overview().await.unwrap().revision;
        assert_ne!(revision, revision_before_import);
        let output = Path::new(&initial.roots[0].path).join("prepared.nes");
        let request = |listing_capture_sha256: String| RaPreparedCopyOpenRequest {
            source_copy_id: source.id.clone(),
            source_sha256: source.sha256.clone(),
            output: output.clone(),
            output_sha256: hex::encode(Sha256::digest(&prepared)),
            output_bytes: prepared.len() as u32,
            ra_hash: ra_hash.clone(),
            system_id: 7,
            page_game_id: 99,
            listing_capture_sha256,
        };

        fs::write(&output, &bytes).unwrap();
        assert!(matches!(
            library
                .open_desktop_prepared_ra_copy(request(listing.capture_sha256.clone()))
                .await
                .unwrap(),
            RaPreparedCopyOpen::OutputChanged
        ));
        fs::write(&output, &prepared).unwrap();
        let mut changed = bytes.clone();
        changed[18] ^= 1;
        fs::write(&original, changed).unwrap();
        assert!(matches!(
            library
                .open_desktop_prepared_ra_copy(request(listing.capture_sha256.clone()))
                .await
                .unwrap(),
            RaPreparedCopyOpen::SourceChanged
        ));
        assert_eq!(library.library_overview().await.unwrap().revision, revision);
        assert_eq!(fs::read(&output).unwrap(), prepared);
        fs::write(&original, &bytes).unwrap();
        let moved = output.with_file_name("moving.nes");
        let uppercase = output.with_file_name("PREPARED.NES");
        fs::rename(&output, &moved).unwrap();
        fs::rename(&moved, &uppercase).unwrap();
        let outcome = library
            .open_desktop_prepared_ra_copy(request(listing.capture_sha256.clone()))
            .await
            .unwrap();
        assert!(matches!(
            (output.exists(), outcome),
            (true, RaPreparedCopyOpen::OutputChanged) | (false, RaPreparedCopyOpen::OutputMissing)
        ));
        fs::rename(&uppercase, &moved).unwrap();
        assert!(matches!(
            library
                .open_desktop_prepared_ra_copy(request("0".repeat(64)))
                .await
                .unwrap(),
            RaPreparedCopyOpen::ListingChanged
        ));
        fs::rename(&moved, &output).unwrap();
        let limited = library
            .clone()
            .with_ra_read_limit_overrides(ArchiveReadLimitOverrides {
                decoded_bytes: Some(prepared.len() as u64 - 1),
                ..ArchiveReadLimitOverrides::default()
            });
        assert!(matches!(
            limited
                .open_desktop_prepared_ra_copy(request(listing.capture_sha256.clone()))
                .await
                .unwrap(),
            RaPreparedCopyOpen::ReadLimitExceeded
        ));
        assert!(matches!(
            library
                .open_desktop_prepared_ra_copy(request("0".repeat(64)))
                .await
                .unwrap(),
            RaPreparedCopyOpen::ListingChanged
        ));
        assert_eq!(library.snapshot().await.unwrap().entries.len(), 2);
        assert_eq!(library.library_overview().await.unwrap().revision, revision);

        let RaPreparedCopyOpen::Opened { entry } = library
            .open_desktop_prepared_ra_copy(request(listing.capture_sha256.clone()))
            .await
            .unwrap()
        else {
            panic!("The matching prepared copy should open");
        };
        assert_ne!(entry.id, source.id);
        assert_ne!(library.library_overview().await.unwrap().revision, revision);
        assert!(matches!(
            library.ra_identity(&entry.id, 7).await.unwrap().state,
            RaIdentityState::ListedCompatible { listing } if listing.page_game_id == 99
        ));
        library.scan(&games).await.unwrap();
        assert!(matches!(
            library.open_desktop_prepared_ra_copy(request(listing.capture_sha256)).await.unwrap(),
            RaPreparedCopyOpen::Opened { entry: current } if current.id == entry.id
        ));
        let page = library
            .library_page(LibraryPageRequest {
                root_id: Some(entry.root_id),
                availability: Some(Availability::Present),
                query: Some("prepared.nes".into()),
                page_size: 8,
                cursor: None,
            })
            .await
            .unwrap();
        assert_eq!(page.entries.len(), 1);
        assert_eq!(page.entries[0].id, entry.id);
        assert_eq!(fs::read(original).unwrap(), bytes);
        assert_eq!(fs::read(output).unwrap(), prepared);
        assert_eq!(fs::read(save).unwrap(), b"original save");
    }
}

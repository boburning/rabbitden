use super::{
    DesktopCartridge, ProbeSource, RaHashStatus, archive, probe_source, ra_catalog,
    read_cartridge_source, rejected_cartridge,
};
use crate::{
    Error, Library, RaListingMatch, Result,
    backup::{StagedOutput, available_destination, file_error},
};
use rabbitden_rcheevos::VERSION;
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::SqliteConnection;
use std::{
    io::{self, Read, Seek, Write},
    path::{Path, PathBuf},
};

mod bps;

#[derive(Debug, Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RaPreparation {
    CopyRejected { reason: RaHashStatus },
    PatchRejected { reason: String },
    ListingUnverified { ra_hash: String },
    InvalidOutputExtension { expected: &'static str },
    OutputExists { output: PathBuf },
    Prepared { copy: Box<RaPreparedCopy> },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPreparedCopy {
    pub copy_id: String,
    pub system_id: u32,
    pub source_sha256: String,
    pub output: PathBuf,
    pub output_sha256: String,
    pub output_bytes: usize,
    pub directory_sync_error: Option<String>,
    pub ra_hash: String,
    pub engine_version: &'static str,
    pub listing: RaListingMatch,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub patch: Option<RaPreparedPatch>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPreparedPatch {
    pub format: &'static str,
    pub patch_sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archive_sha256: Option<String>,
    pub input_ra_hash: String,
}

struct VerifiedImage {
    bytes: Vec<u8>,
    ra_hash: String,
    patch: Option<RaPreparedPatch>,
}

impl Library {
    /// Prepare a separate raw cartridge from a locally verified, listed copy.
    pub async fn prepare_ra_copy(
        &self,
        copy_id: &str,
        system_id: u32,
        page_game_id: u32,
        output: &Path,
    ) -> Result<RaPreparation> {
        self.start_cartridge_preparation(copy_id, system_id, page_game_id, output, None)
            .await
    }

    /// Apply a local BPS patch and prepare a separate copy matching the selected listing.
    pub async fn prepare_ra_copy_with_bps(
        &self,
        copy_id: &str,
        system_id: u32,
        page_game_id: u32,
        output: &Path,
        patch: &Path,
    ) -> Result<RaPreparation> {
        self.start_cartridge_preparation(
            copy_id,
            system_id,
            page_game_id,
            output,
            Some(patch.to_owned()),
        )
        .await
    }

    async fn start_cartridge_preparation(
        &self,
        copy_id: &str,
        system_id: u32,
        page_game_id: u32,
        output: &Path,
        patch: Option<PathBuf>,
    ) -> Result<RaPreparation> {
        let library = self.clone();
        let copy_id = copy_id.to_owned();
        let output = output.to_owned();
        // Keep the publication guard with the operation if the caller stops waiting.
        tokio::spawn(async move {
            library
                .prepare_listed_cartridge(copy_id, system_id, page_game_id, output, patch)
                .await
        })
        .await?
    }

    async fn prepare_listed_cartridge(
        &self,
        copy_id: String,
        system_id: u32,
        page_game_id: u32,
        output: PathBuf,
        patch: Option<PathBuf>,
    ) -> Result<RaPreparation> {
        let mut read = self.pool.acquire().await?;
        let Some(source) = probe_source(&mut read, &copy_id).await? else {
            return Ok(rejected(RaHashStatus::CopyUnavailable));
        };
        if source.availability != "present" {
            return Ok(rejected(RaHashStatus::CopyUnavailable));
        }
        let Some(cartridge) = DesktopCartridge::for_system(system_id) else {
            return Ok(rejected(RaHashStatus::UnsupportedSystem));
        };
        let expected = cartridge.extension();
        if !output
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case(expected))
        {
            return Ok(RaPreparation::InvalidOutputExtension { expected });
        }
        require_serializable_path(&output)?;
        drop(read);

        let (source, verified) = tokio::task::spawn_blocking(move || {
            let verified = verified_image(&source, cartridge, patch.as_deref())?;
            Ok::<_, Error>((source, verified))
        })
        .await??;
        let VerifiedImage {
            bytes,
            ra_hash,
            patch,
        } = match verified {
            Ok(verified) => verified,
            Err(refusal) => return Ok(refusal),
        };

        let mut read = self.pool.acquire().await?;
        if selected_listing(&mut read, system_id, page_game_id, &ra_hash)
            .await?
            .is_none()
        {
            return Ok(RaPreparation::ListingUnverified { ra_hash });
        }
        drop(read);

        let output_bytes = bytes.len();
        let staged = tokio::task::spawn_blocking(move || stage_image(&output, &bytes)).await?;
        let (staged, output, output_sha256) = match staged {
            Ok(staged) => staged,
            Err(Error::BackupDestinationInUse(output)) => {
                require_serializable_path(&output)?;
                return Ok(RaPreparation::OutputExists { output });
            }
            Err(error) => return Err(error),
        };
        let mut guard = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        if probe_source(&mut guard, &copy_id).await?.as_ref() != Some(&source) {
            return Ok(rejected(RaHashStatus::CopyChanged));
        }
        let Some(listing) = selected_listing(&mut guard, system_id, page_game_id, &ra_hash).await?
        else {
            return Ok(RaPreparation::ListingUnverified { ra_hash });
        };
        let publication = tokio::task::spawn_blocking(move || {
            let publication = staged.publish_with_directory_sync(&output);
            (output, publication)
        })
        .await?;
        drop(guard);
        let (output, publication) = publication;
        match publication {
            Ok(directory_error) => Ok(RaPreparation::Prepared {
                copy: Box::new(RaPreparedCopy {
                    copy_id,
                    system_id,
                    source_sha256: source.sha256,
                    output,
                    output_sha256,
                    output_bytes,
                    directory_sync_error: directory_error.map(|error| error.to_string()),
                    ra_hash,
                    engine_version: VERSION,
                    listing,
                    patch,
                }),
            }),
            Err(Error::BackupDestinationInUse(output)) => {
                Ok(RaPreparation::OutputExists { output })
            }
            Err(error) => Err(error),
        }
    }
}

fn rejected(reason: RaHashStatus) -> RaPreparation {
    RaPreparation::CopyRejected { reason }
}

fn verified_image(
    source: &ProbeSource,
    cartridge: DesktopCartridge,
    patch: Option<&Path>,
) -> Result<std::result::Result<VerifiedImage, RaPreparation>> {
    let bytes = match read_cartridge_source(source)? {
        Ok(bytes) => bytes,
        Err(reason) => return Ok(Err(rejected(reason))),
    };
    let input = (|| {
        let image = archive::image(cartridge, &bytes)?;
        let ra_hash = cartridge.hash(&image)?;
        Ok((image, ra_hash))
    })();
    let (image, input_ra_hash) = match input {
        Ok(input) => input,
        Err(error) => return Ok(Err(rejected(rejected_cartridge(error)))),
    };
    let Some(patch) = patch else {
        return Ok(Ok(VerifiedImage {
            bytes: image.into_owned(),
            ra_hash: input_ra_hash,
            patch: None,
        }));
    };
    let bps::AppliedPatch {
        bytes,
        sha256,
        archive_sha256,
    } = match bps::apply(patch, &image, cartridge.max_bytes())? {
        Ok(applied) => applied,
        Err(reason) => return Ok(Err(RaPreparation::PatchRejected { reason })),
    };
    let ra_hash = match cartridge.hash(&bytes) {
        Ok(hash) => hash,
        Err(_) => {
            return Ok(Err(RaPreparation::PatchRejected {
                reason: "The patch output is not a supported raw cartridge for the selected system"
                    .into(),
            }));
        }
    };
    Ok(Ok(VerifiedImage {
        bytes,
        ra_hash,
        patch: Some(RaPreparedPatch {
            format: "bps",
            patch_sha256: sha256,
            archive_sha256,
            input_ra_hash,
        }),
    }))
}

async fn selected_listing(
    read: &mut SqliteConnection,
    system_id: u32,
    page_game_id: u32,
    ra_hash: &str,
) -> Result<Option<RaListingMatch>> {
    let mut candidates = ra_catalog::matches(read, i64::from(system_id), ra_hash).await?;
    Ok(candidates
        .pop()
        .filter(|listing| candidates.is_empty() && listing.page_game_id == page_game_id))
}

fn stage_image(output: &Path, image: &[u8]) -> Result<(StagedOutput, PathBuf, String)> {
    let output = available_destination(output)?;
    require_serializable_path(&output)?;
    let parent = output.parent().ok_or_else(|| {
        file_error(
            &output,
            io::Error::other("The output needs a parent folder"),
        )
    })?;
    let staged = StagedOutput::new(parent)?;
    let mut file = staged.file();
    file.write_all(image)
        .and_then(|()| file.rewind())
        .map_err(|error| file_error(&output, error))?;
    let mut checked = Vec::with_capacity(image.len());
    file.take(image.len() as u64 + 1)
        .read_to_end(&mut checked)
        .map_err(|error| file_error(&output, error))?;
    if checked != image {
        return Err(file_error(
            &output,
            io::Error::other("The staged cartridge differs from the verified image"),
        ));
    }
    Ok((staged, output, hex::encode(Sha256::digest(checked))))
}

fn require_serializable_path(path: &Path) -> Result<()> {
    if path.to_str().is_none() {
        return Err(file_error(
            path,
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "The prepared copy path must be representable in its JSON receipt",
            ),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::GzEncoder};
    use std::fs;

    #[tokio::test]
    async fn bps_checks_the_unpacked_input_and_requires_a_listing_for_the_patched_output() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        fs::create_dir(&games).unwrap();
        let mut input = vec![0_u8; 16 + 16_384];
        input[..4].copy_from_slice(b"NES\x1a");
        input[4] = 1;
        let mut target = input.clone();
        target[16] = 42;
        let mut gzip = GzEncoder::new(Vec::new(), Compression::fast());
        gzip.write_all(&input).unwrap();
        let archive = gzip.finish().unwrap();
        let source = games.join("game.gz");
        fs::write(&source, &archive).unwrap();
        let library = Library::open(temp.path().join("workspace/library.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let copy_id = library.snapshot().await.unwrap().entries[0].id.clone();
        let output = temp.path().join("patched.nes");
        let patch_path = temp.path().join("local.bps");
        let patch = literal_bps(&input, &target);
        fs::write(&patch_path, &patch).unwrap();

        let input_hash = rabbitden_rcheevos::hash_ines(&input).unwrap();
        let target_hash = rabbitden_rcheevos::hash_ines(&target).unwrap();
        let capture = temp.path().join("listing.json");
        let mut listing = serde_json::json!({
            "formatVersion": 1,
            "systemId": 7,
            "pageGameId": 99,
            "sourceUrl": "https://retroachievements.org/game/99/hashes",
            "title": "Synthetic cartridge",
            "capturedAt": "2026-01-01T00:00:00Z",
            "listedHashCount": 1,
            "hashes": [{ "md5": input_hash, "labels": ["synthetic"] }]
        });
        fs::write(&capture, serde_json::to_vec(&listing).unwrap()).unwrap();
        library.import_ra_capture(&capture).await.unwrap();
        assert!(matches!(
            library.prepare_ra_copy_with_bps(&copy_id, 7, 99, &output, &patch_path).await.unwrap(),
            RaPreparation::ListingUnverified { ra_hash } if ra_hash == target_hash
        ));
        assert!(!output.exists());

        listing["capturedAt"] = "2026-01-02T00:00:00Z".into();
        listing["hashes"][0]["md5"] = target_hash.clone().into();
        fs::write(&capture, serde_json::to_vec(&listing).unwrap()).unwrap();
        library.import_ra_capture(&capture).await.unwrap();
        let mut wrong_input = input.clone();
        wrong_input[16] = 43;
        fs::write(&patch_path, literal_bps(&wrong_input, &target)).unwrap();
        assert!(matches!(
            library
                .prepare_ra_copy_with_bps(&copy_id, 7, 99, &output, &patch_path)
                .await
                .unwrap(),
            RaPreparation::PatchRejected { .. }
        ));
        assert!(!output.exists());

        fs::write(&patch_path, &patch).unwrap();
        let RaPreparation::Prepared { copy } = library
            .prepare_ra_copy_with_bps(&copy_id, 7, 99, &output, &patch_path)
            .await
            .unwrap()
        else {
            panic!("Expected a prepared file");
        };
        let receipt = copy.patch.unwrap();
        assert_eq!(receipt.input_ra_hash, input_hash);
        assert_eq!(receipt.patch_sha256, hex::encode(Sha256::digest(&patch)));
        assert!(receipt.archive_sha256.is_none());
        assert_eq!(copy.ra_hash, target_hash);
        assert_eq!(fs::read(output).unwrap(), target);

        let descriptor_zip = |names: &[&str]| {
            let mut zip = zip::ZipWriter::new_stream(Vec::new());
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            for name in names {
                zip.start_file(*name, options).unwrap();
                zip.write_all(&patch).unwrap();
            }
            zip.finish().unwrap().into_inner()
        };
        let patch_archive = descriptor_zip(&["nested/game.BPS"]);
        let patch_archive_path = temp.path().join("patch.zip");
        fs::write(&patch_archive_path, &patch_archive).unwrap();
        let output = temp.path().join("archived-patch.nes");
        let RaPreparation::Prepared { copy } = library
            .prepare_ra_copy_with_bps(&copy_id, 7, 99, &output, &patch_archive_path)
            .await
            .unwrap()
        else {
            panic!("Expected a prepared file from an archived patch");
        };
        let archived_receipt = copy.patch.unwrap();
        assert_eq!(archived_receipt.patch_sha256, receipt.patch_sha256);
        assert_eq!(
            archived_receipt.archive_sha256,
            Some(hex::encode(Sha256::digest(&patch_archive)))
        );
        assert_eq!(fs::read(output).unwrap(), target);
        assert_eq!(fs::read(&patch_archive_path).unwrap(), patch_archive);

        fs::write(
            &patch_archive_path,
            descriptor_zip(&["first.bps", "second.bps"]),
        )
        .unwrap();
        let refused_output = temp.path().join("ambiguous.nes");
        assert!(matches!(
            library
                .prepare_ra_copy_with_bps(&copy_id, 7, 99, &refused_output, &patch_archive_path)
                .await
                .unwrap(),
            RaPreparation::PatchRejected { .. }
        ));
        assert!(!refused_output.exists());
        assert_eq!(fs::read(source).unwrap(), archive);
        assert_eq!(fs::read(patch_path).unwrap(), patch);
    }

    fn literal_bps(source: &[u8], target: &[u8]) -> Vec<u8> {
        fn number(out: &mut Vec<u8>, mut value: usize) {
            loop {
                if value < 128 {
                    out.push(value as u8 | 0x80);
                    break;
                }
                out.push((value & 0x7f) as u8);
                value = (value >> 7) - 1;
            }
        }
        fn crc(bytes: &[u8]) -> [u8; 4] {
            let mut crc = flate2::Crc::new();
            crc.update(bytes);
            crc.sum().to_le_bytes()
        }
        let mut patch = b"BPS1".to_vec();
        number(&mut patch, source.len());
        number(&mut patch, target.len());
        number(&mut patch, 0);
        number(&mut patch, ((target.len() - 1) << 2) | 1);
        patch.extend_from_slice(target);
        patch.extend_from_slice(&crc(source));
        patch.extend_from_slice(&crc(target));
        patch.extend_from_slice(&crc(&patch));
        patch
    }

    #[tokio::test]
    async fn prepares_only_a_verified_listed_image_without_replacing_output() {
        const RA_HASH: &str = "ce338fe6899778aacfc28414f2d9498b";
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        fs::create_dir(&games).unwrap();
        let mut image = vec![0_u8; 16 + 16_384];
        image[..4].copy_from_slice(b"NES\x1a");
        image[4] = 1;
        let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(&image).unwrap();
        let archive = encoder.finish().unwrap();
        let source = games.join("game.gz");
        fs::write(&source, &archive).unwrap();
        let library = Library::open(temp.path().join("workspace/library.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let copy_id = library.snapshot().await.unwrap().entries[0].id.clone();
        let output = temp.path().join("prepared.nes");
        assert!(matches!(
            library
                .prepare_ra_copy(&copy_id, 7, 99, &output)
                .await
                .unwrap(),
            RaPreparation::ListingUnverified { .. }
        ));
        assert!(!output.exists());

        let capture = temp.path().join("listing.json");
        let mut listing = serde_json::json!({
            "formatVersion": 1,
            "systemId": 7,
            "pageGameId": 99,
            "sourceUrl": "https://retroachievements.org/game/99/hashes",
            "title": "Synthetic cartridge",
            "capturedAt": "2026-01-01T00:00:00Z",
            "listedHashCount": 1,
            "hashes": [{ "md5": RA_HASH, "labels": ["synthetic"] }]
        });
        fs::write(&capture, serde_json::to_vec(&listing).unwrap()).unwrap();
        library.import_ra_capture(&capture).await.unwrap();

        let (first, second) = tokio::join!(
            library.prepare_ra_copy(&copy_id, 7, 99, &output),
            library.prepare_ra_copy(&copy_id, 7, 99, &output)
        );
        let copied = match (first.unwrap(), second.unwrap()) {
            (RaPreparation::Prepared { copy }, RaPreparation::OutputExists { .. })
            | (RaPreparation::OutputExists { .. }, RaPreparation::Prepared { copy }) => copy,
            other => panic!("Expected one publication and one refusal: {other:?}"),
        };
        assert_eq!(copied.copy_id, copy_id);
        assert_eq!(copied.listing.page_game_id, 99);
        assert_eq!(copied.source_sha256, hex::encode(Sha256::digest(&archive)));
        assert_eq!(copied.output_sha256, hex::encode(Sha256::digest(&image)));
        assert_eq!(copied.ra_hash, RA_HASH);
        assert_eq!(fs::read(&output).unwrap(), image);
        assert_eq!(fs::read(&source).unwrap(), archive);

        #[cfg(unix)]
        {
            use std::os::unix::{ffi::OsStrExt, fs::symlink};

            let undecodable = std::ffi::OsStr::from_bytes(b"\xff.nes");
            let output = temp.path().join(undecodable);
            assert!(matches!(
                library.prepare_ra_copy(&copy_id, 7, 99, &output).await,
                Err(Error::Io { source, .. }) if source.kind() == io::ErrorKind::InvalidInput
            ));
            assert!(!output.exists());

            let directory = temp.path().join(undecodable);
            let alias = temp.path().join("output");
            fs::create_dir(&directory).unwrap();
            symlink(&directory, &alias).unwrap();
            assert!(matches!(
                library.prepare_ra_copy(&copy_id, 7, 99, &alias.join("raw.nes")).await,
                Err(Error::Io { source, .. }) if source.kind() == io::ErrorKind::InvalidInput
            ));
            assert!(!directory.join("raw.nes").exists());
        }

        let other_output = temp.path().join("other.nes");
        listing["pageGameId"] = 100.into();
        listing["sourceUrl"] = "https://retroachievements.org/game/100/hashes".into();
        fs::write(&capture, serde_json::to_vec(&listing).unwrap()).unwrap();
        library.import_ra_capture(&capture).await.unwrap();
        assert!(matches!(
            library
                .prepare_ra_copy(&copy_id, 7, 99, &other_output)
                .await
                .unwrap(),
            RaPreparation::ListingUnverified { .. }
        ));

        fs::write(&source, [archive.as_slice(), b"changed"].concat()).unwrap();
        assert!(matches!(
            library
                .prepare_ra_copy(&copy_id, 7, 99, &other_output)
                .await
                .unwrap(),
            RaPreparation::CopyRejected {
                reason: RaHashStatus::CopyChanged
            }
        ));
        assert!(!other_output.exists());
        assert_eq!(fs::read(&output).unwrap(), image);
    }
}

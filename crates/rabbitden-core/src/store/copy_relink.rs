use super::{
    psp_homebrew::read_homebrew_zip,
    ra_identity::{
        check_prepared_relink, prepared_destination_alias, prepared_destination_recorded,
        prepared_source_recorded, probe_source,
    },
};
use crate::{
    Error, Library, RaSavedPreparedRelink, Result,
    backup::file_error,
    inventory, jobs,
    paths::{try_claim_scan, workspace_files},
    scanner::{CopyObservation, FileIdentity, observe_verified_copy},
};
use serde::Serialize;
use sqlx::SqliteConnection;
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CopyRelink {
    pub copy_id: String,
    pub file_name: String,
    pub path: String,
}

struct MissingCopy {
    path: String,
    availability: String,
    locator: String,
    relative_path: String,
    sha256: String,
    size_bytes: i64,
    windows_ntfs_identity: Option<Vec<u8>>,
}

impl Library {
    /// Update only the location of supported missing local media.
    pub async fn relink_cartridge(
        &self,
        copy_id: &str,
        expected_sha256: &str,
        selected: PathBuf,
    ) -> Result<CopyRelink> {
        self.relink_local_copy(copy_id, expected_sha256, selected, None)
            .await
    }

    /// Relink the recorded output and location reviewed before choosing a file.
    pub async fn relink_saved_prepared_copy(
        &self,
        review: RaSavedPreparedRelink,
        selected: PathBuf,
    ) -> Result<CopyRelink> {
        self.relink_local_copy(
            &review.copy_id,
            &review.output_sha256,
            selected,
            Some(&review),
        )
        .await
    }

    async fn relink_local_copy(
        &self,
        copy_id: &str,
        expected_sha256: &str,
        selected: PathBuf,
        reviewed_preparation: Option<&RaSavedPreparedRelink>,
    ) -> Result<CopyRelink> {
        let database = self.database_path.clone();
        let _lock = tokio::task::spawn_blocking(move || try_claim_scan(&database))
            .await??
            .ok_or(Error::ScanInProgress)?;
        let mut read = self.pool.acquire().await?;
        let missing = sqlx::query_as!(
            MissingCopy,
            "SELECT entry.path, entry.availability, root.locator, entry.relative_path, entry.sha256, entry.size_bytes,
                    root.windows_ntfs_identity
             FROM library_entries AS entry JOIN library_roots AS root ON root.id = entry.root_id
             WHERE entry.id = ? AND entry.sha256 = ?
               AND root.storage_kind = 'desktop_directory'",
            copy_id,
            expected_sha256,
        )
        .fetch_optional(&mut *read)
        .await?
        .ok_or(Error::InvalidCopyRelink(
            "Select the saved copy from the current Library.",
        ))?;
        let prepared = match reviewed_preparation {
            Some(review) if Path::new(&missing.path) == review.registered_path => {
                Some(check_prepared_relink(&mut read, review).await?)
            }
            Some(_) => {
                return Err(Error::InvalidCopyRelink(
                    "The prepared copy moved. Open it again in Library.",
                ));
            }
            None => None,
        };
        let recorded_archive = Path::new(&missing.relative_path)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("zip"))
            && prepared_source_recorded(&mut read, copy_id, expected_sha256).await?;
        drop(read);
        let database = self.database_path.clone();
        let original_source = prepared.as_ref().map(|(_, source)| source.clone());
        let (verified, missing, original) = tokio::task::spawn_blocking(move || {
            let verified = verify_location(&missing, &selected, &database, recorded_archive)?;
            let original = original_source
                .map(|source| {
                    let bytes =
                        u64::try_from(source.size_bytes).map_err(|_| Error::LibraryChanged)?;
                    let original = observe_verified_copy(
                        Path::new(&source.locator),
                        Path::new(&source.relative_path),
                        bytes,
                        &source.sha256,
                        source.windows_ntfs_identity.as_deref(),
                    )?
                    .ok_or(Error::LibraryChanged)?;
                    if original.file_identity()? == verified.observation.file_identity()? {
                        return Err(Error::InvalidCopyRelink(
                            "Choose a separate prepared file. This file links to the original.",
                        ));
                    }
                    Ok(original)
                })
                .transpose()?;
            Ok::<_, Error>((verified, missing, original))
        })
        .await??;
        let mut read = self.pool.acquire().await?;
        if prepared_destination_alias(&mut read, &verified.location, Some(copy_id)).await? {
            return Err(Error::InvalidCopyRelink(
                "Library saved that location for another prepared copy.",
            ));
        }
        let occupied = location_is_occupied(&mut read, &verified.location, copy_id).await?;
        drop(read);
        if occupied {
            return Err(Error::InvalidCopyRelink(
                "Library already tracks a copy at the selected location.",
            ));
        }
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        if let (Some(review), Some((placement, source))) = (reviewed_preparation, prepared) {
            placement
                .require_current(&mut write, &review.source_copy_id)
                .await?;
            if probe_source(&mut write, &review.source_copy_id)
                .await?
                .as_ref()
                != Some(&source)
            {
                return Err(Error::LibraryChanged);
            }
        }
        if prepared_destination_recorded(&mut write, Path::new(&verified.path), Some(copy_id))
            .await?
        {
            return Err(Error::InvalidCopyRelink(
                "Library saved that location for another prepared copy.",
            ));
        }
        if recorded_archive
            && !prepared_source_recorded(&mut write, copy_id, expected_sha256).await?
        {
            return Err(Error::InvalidCopyRelink(
                "The saved preparation changed. Select the original ZIP again.",
            ));
        }
        let checked_at = jobs::now();
        let updated = sqlx::query!(
            "UPDATE library_entries
             SET path = ?, relative_path = ?, file_name = ?, extension = ?,
                 availability = 'present', scanned_at = ?
             WHERE id = ? AND sha256 = ? AND path = ? AND availability = ?",
            verified.path,
            verified.relative_path,
            verified.file_name,
            verified.extension,
            checked_at,
            copy_id,
            expected_sha256,
            missing.path,
            missing.availability,
        )
        .execute(&mut *write)
        .await?;
        if updated.rows_affected() != 1 {
            return Err(Error::InvalidCopyRelink(
                "The missing copy changed. Select it again.",
            ));
        }
        inventory::advance_revision(&mut write).await?;
        let verified = tokio::task::spawn_blocking(move || {
            verified.observation.recheck()?;
            if let Some(original) = original {
                original.recheck()?;
            }
            require_absent(&verified.old)?;
            verified.location.recheck_parent()?;
            Ok::<_, Error>(verified)
        })
        .await??;
        write.commit().await?;
        Ok(CopyRelink {
            copy_id: copy_id.into(),
            file_name: verified.file_name,
            path: verified.path,
        })
    }
}

struct VerifiedLocation {
    old: PathBuf,
    path: String,
    relative_path: String,
    file_name: String,
    extension: String,
    observation: CopyObservation,
    location: Arc<FileLocation>,
}

pub(super) struct FileLocation {
    path: PathBuf,
    file: Option<FileIdentity>,
    parent: PathBuf,
    parent_identity: FileIdentity,
    directories: Vec<(usize, FileIdentity)>,
}

fn verify_location(
    missing: &MissingCopy,
    selected: &Path,
    database: &Path,
    recorded_archive: bool,
) -> Result<VerifiedLocation> {
    let root = Path::new(&missing.locator);
    let requested = fs::canonicalize(selected).map_err(|error| file_error(selected, error))?;
    let relative = requested.strip_prefix(root).map_err(|_| {
        Error::InvalidCopyRelink("Choose a file inside its registered Library folder.")
    })?;
    let previous = Path::new(&missing.relative_path);
    let extension = relink_extension(previous).ok_or(Error::InvalidCopyRelink(
        "Choose a missing cartridge, FDS or D88 disk image, PBP file, or supported ZIP.",
    ))?;
    if !requested
        .extension()
        .is_some_and(|selected| selected.eq_ignore_ascii_case(&extension))
        || workspace_files(database).contains(&requested)
    {
        return Err(Error::InvalidCopyRelink(
            "Choose a file with the same extension.",
        ));
    }
    let old = root.join(previous);
    require_absent(&old)?;
    let size = u64::try_from(missing.size_bytes)
        .map_err(|_| Error::InvalidStoredValue("Negative file size".into()))?;
    let mismatch = || {
        Error::InvalidCopyRelink("The selected file does not match the saved bytes for this copy.")
    };
    let ntfs_key = missing.windows_ntfs_identity.as_deref();
    let observation = if extension == "zip" && !recorded_archive {
        read_homebrew_zip(root, relative, size, &missing.sha256, ntfs_key)
            .map_err(|error| match error {
                Error::LibraryChanged => mismatch(),
                other => other,
            })?
            .1
    } else {
        observe_verified_copy(root, relative, size, &missing.sha256, ntfs_key)?
            .ok_or_else(mismatch)?
    };
    let to_text = |path: &Path| {
        path.to_str()
            .map(str::to_owned)
            .ok_or_else(|| Error::UnsupportedPath(requested.clone()))
    };
    let file_name = requested
        .file_name()
        .ok_or(Error::InvalidCopyRelink("Choose a file."))?;
    let location = FileLocation::capture(&requested, root, &observation)?;
    Ok(VerifiedLocation {
        old,
        path: to_text(&requested)?,
        relative_path: to_text(relative)?,
        file_name: to_text(Path::new(file_name))?,
        extension,
        observation,
        location: Arc::new(location),
    })
}

// Hold the inventory lock or the publication writer across these reads.
// Read only path records, in bounded batches, and check aliases on the actual filesystem.
pub(super) async fn location_is_occupied(
    connection: &mut SqliteConnection,
    location: &Arc<FileLocation>,
    copy_id: &str,
) -> Result<bool> {
    const BATCH: i64 = 128;
    let mut after_root = String::new();
    loop {
        let roots = sqlx::query!(
            "SELECT id, locator FROM library_roots
             WHERE id > ? AND storage_kind = 'desktop_directory' ORDER BY id LIMIT ?",
            after_root,
            BATCH,
        )
        .fetch_all(&mut *connection)
        .await?;
        let Some(last) = roots.last() else {
            return Ok(false);
        };
        after_root.clone_from(&last.id);
        for root in roots {
            let location_for_root = Arc::clone(location);
            let folder = PathBuf::from(root.locator);
            let (folder, distance) = tokio::task::spawn_blocking(move || {
                let distance = location_for_root
                    .path
                    .strip_prefix(&folder)
                    .ok()
                    .map(|path| path.components().count())
                    .or_else(|| {
                        let identity = FileIdentity::at_path(&folder).ok()?;
                        location_for_root
                            .directories
                            .iter()
                            .find_map(|(distance, ancestor)| {
                                (ancestor == &identity).then_some(*distance)
                            })
                    });
                (folder, distance)
            })
            .await?;
            let Some(distance) = distance else { continue };
            let mut after_path = String::new();
            loop {
                let paths = sqlx::query_scalar!(
                    r#"WITH copies AS (
                        SELECT relative_path FROM library_entries
                        WHERE root_id = ?1 AND relative_path > ?2 AND id <> ?3
                        ORDER BY relative_path LIMIT ?4
                    ), anchors AS (
                        SELECT relative_path FROM portable_copy_anchors
                        WHERE root_id = ?1 AND relative_path > ?2
                        ORDER BY relative_path LIMIT ?4
                    )
                    SELECT relative_path AS "relative_path!: String" FROM copies
                    UNION SELECT relative_path FROM anchors ORDER BY 1 LIMIT ?4"#,
                    root.id,
                    after_path,
                    copy_id,
                    BATCH,
                )
                .fetch_all(&mut *connection)
                .await?;
                let Some(last) = paths.last() else { break };
                after_path.clone_from(last);
                let folder = folder.clone();
                let location = Arc::clone(location);
                if tokio::task::spawn_blocking(move || {
                    paths.iter().map(Path::new).any(|path| {
                        // Aliases of the chosen location use the same directory depth.
                        if path.components().count() != distance {
                            return false;
                        }
                        let bound = folder.join(path);
                        location.matches_entry(&bound)
                    })
                })
                .await?
                {
                    return Ok(true);
                }
            }
        }
    }
}

impl FileLocation {
    pub(super) fn capture(path: &Path, root: &Path, observation: &CopyObservation) -> Result<Self> {
        Self::capture_bound(path, root, Some(observation.file_identity()?))
    }

    pub(super) fn capture_destination(path: &Path, root: &Path) -> Result<Self> {
        Self::capture_bound(path, root, None)
    }

    fn capture_bound(path: &Path, root: &Path, file: Option<FileIdentity>) -> Result<Self> {
        let parent = path
            .parent()
            .ok_or_else(|| Error::UnsupportedPath(path.into()))?;
        let location = Self {
            path: path.into(),
            file,
            parent: parent.into(),
            parent_identity: FileIdentity::at_path(parent)
                .map_err(|error| file_error(parent, error))?,
            // A second folder binding can name the same directory on a
            // case-insensitive filesystem.
            directories: path
                .ancestors()
                .skip(1)
                .take_while(|path| path.is_absolute())
                .enumerate()
                .filter_map(|(distance, folder)| {
                    FileIdentity::at_path(folder)
                        .ok()
                        .map(|handle| (distance + 1, handle))
                })
                .collect(),
        };
        let registered = FileIdentity::at_path(root).map_err(|error| file_error(root, error))?;
        if !location
            .directories
            .iter()
            .any(|(_, folder)| folder == &registered)
        {
            return Err(Error::RootBindingChanged);
        }
        Ok(location)
    }

    pub(super) fn recheck_parent(&self) -> Result<()> {
        let parent = &self.parent;
        let current = FileIdentity::at_path(parent).map_err(|error| file_error(parent, error))?;
        if current != self.parent_identity {
            return Err(Error::RootBindingChanged);
        }
        Ok(())
    }

    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    pub(super) fn matches_entry(&self, bound: &Path) -> bool {
        if bound == self.path {
            return true;
        }
        let Some(parent) = bound.parent() else {
            return false;
        };
        let selected_name = self.path.file_name();
        let bound_name = bound.file_name();
        let Some(file) = &self.file else {
            return matching_destination_name(selected_name, bound_name)
                && FileIdentity::at_path(parent)
                    .is_ok_and(|identity| identity == self.parent_identity);
        };
        if !FileIdentity::at_path(bound).is_ok_and(|identity| &identity == file)
            || !FileIdentity::at_path(parent).is_ok_and(|identity| identity == self.parent_identity)
        {
            return false;
        }
        if selected_name == bound_name {
            return true;
        }
        // Case aliases open the same file through one directory entry. Two
        // distinct directory entries may be hard links to the same file.
        let Ok(entries) = fs::read_dir(&self.parent) else {
            return true;
        };
        let mut selected_seen = false;
        let mut bound_seen = false;
        for entry in entries.flatten() {
            let name = entry.file_name();
            selected_seen |= selected_name == Some(name.as_os_str());
            bound_seen |= bound_name == Some(name.as_os_str());
            if selected_seen && bound_seen {
                return false;
            }
        }
        true
    }
}

fn matching_destination_name(
    selected: Option<&std::ffi::OsStr>,
    bound: Option<&std::ffi::OsStr>,
) -> bool {
    if selected == bound {
        return true;
    }
    // A case-insensitive volume can be mounted on any host. When the file is
    // absent, keep possible case aliases reserved until they can be checked.
    selected
        .and_then(std::ffi::OsStr::to_str)
        .zip(bound.and_then(std::ffi::OsStr::to_str))
        .is_some_and(|(selected, bound)| selected.to_uppercase() == bound.to_uppercase())
}

pub(super) fn relink_extension(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .filter(|extension| {
            matches!(
                extension.as_str(),
                "nes"
                    | "gb"
                    | "gbc"
                    | "gba"
                    | "md"
                    | "gen"
                    | "sfc"
                    | "smc"
                    | "z64"
                    | "v64"
                    | "n64"
                    | "sms"
                    | "gg"
                    | "32x"
                    | "sg"
                    | "a26"
                    | "a78"
                    | "lnx"
                    | "jag"
                    | "j64"
                    | "ngp"
                    | "ngc"
                    | "ngpc"
                    | "ws"
                    | "wsc"
                    | "vb"
                    | "vboy"
                    | "min"
                    | "nds"
                    | "dsi"
                    | "ids"
                    | "pce"
                    | "duck"
                    | "neo"
                    | "col"
                    | "cv"
                    | "vec"
                    | "chf"
                    | "sv"
                    | "fds"
                    | "d88"
                    | "pbp"
                    | "zip"
            )
        })
}

fn require_absent(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(file_error(path, error)),
        Ok(_) => Err(Error::InvalidCopyRelink(
            "A file is back at the saved location. Rescan the folder before trying again.",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Availability, LibraryPageRequest};

    #[tokio::test]
    async fn relink_checks_the_saved_location_before_a_scan_records_the_move() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("games");
        fs::create_dir(&root).unwrap();
        let old = root.join("old.nes");
        let moved = root.join("moved.nes");
        fs::write(&old, b"original cartridge").unwrap();
        let library = Library::open(temp.path().join("library.sqlite"))
            .await
            .unwrap();
        library.scan(&root).await.unwrap();
        let copy = library.snapshot().await.unwrap().entries.remove(0);
        let revision = library.library_overview().await.unwrap().revision;
        assert_eq!(copy.availability, Availability::Present);
        fs::copy(&old, &moved).unwrap();
        assert!(matches!(
            library.relink_cartridge(&copy.id, &copy.sha256, moved.clone()).await,
            Err(Error::InvalidCopyRelink(message)) if message.contains("saved location")
        ));
        assert_eq!(library.library_overview().await.unwrap().revision, revision);

        fs::remove_file(&old).unwrap();
        let result = library
            .relink_cartridge(&copy.id, &copy.sha256, moved.clone())
            .await
            .unwrap();
        let mut entries = library.snapshot().await.unwrap().entries;
        assert_eq!(entries.len(), 1);
        let relocated = entries.remove(0);
        assert_eq!(result.copy_id, copy.id);
        assert_eq!(relocated.id, copy.id);
        assert_eq!(relocated.sha256, copy.sha256);
        assert_eq!(relocated.file_name, "moved.nes");
        assert_eq!(relocated.availability, Availability::Present);
        assert_ne!(library.library_overview().await.unwrap().revision, revision);
        assert_eq!(fs::read(moved).unwrap(), b"original cartridge");
    }

    #[test]
    fn an_absent_destination_reserves_case_aliases_in_its_physical_parent() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let other_folder = root.join("other");
        fs::create_dir(&other_folder).unwrap();
        let output = root.join("Prepared.nes");
        let location = FileLocation::capture_destination(&output, root).unwrap();
        assert!(!output.exists());
        assert!(location.matches_entry(&root.join("prepared.NES")));
        assert!(!location.matches_entry(&other_folder.join("prepared.NES")));
        assert!(!location.matches_entry(&root.join("something-else.nes")));
    }

    #[tokio::test]
    async fn relink_keeps_the_recorded_source_zip_and_refuses_an_unrelated_archive() {
        use std::io::Write as _;

        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        fs::create_dir(&games).unwrap();
        let mut image = vec![0_u8; 16 + 16_384];
        image[..5].copy_from_slice(b"NES\x1a\x01");
        let encode = |comment: &str| -> std::result::Result<_, zip::result::ZipError> {
            let mut writer = zip::ZipWriter::new_stream(Vec::new());
            writer.set_comment(comment)?;
            writer.start_file(
                "cartridge/original.nes",
                zip::write::SimpleFileOptions::default(),
            )?;
            writer.write_all(&image)?;
            Ok(writer.finish()?.into_inner())
        };
        let archive = encode("original archive").unwrap();
        let repacked = encode("repacked archive").unwrap();
        assert_eq!(archive.len(), repacked.len());
        let original = games.join("original.zip");
        let unrelated = games.join("unrelated.zip");
        fs::write(&original, &archive).unwrap();
        fs::write(&unrelated, &archive).unwrap();

        let library = Library::open(temp.path().join("library.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let entries = library.snapshot().await.unwrap().entries;
        let source = entries
            .iter()
            .find(|entry| entry.file_name == "original.zip")
            .unwrap();
        let other = entries
            .iter()
            .find(|entry| entry.file_name == "unrelated.zip")
            .unwrap();
        assert_ne!(source.id, other.id);
        assert_eq!(source.sha256, other.sha256);

        let capture = temp.path().join("listing.json");
        fs::write(
            &capture,
            serde_json::json!({
                "formatVersion": 1, "systemId": 7, "pageGameId": 99, "listedHashCount": 1,
                "capturedAt": "2026-01-01T00:00:00Z", "title": "Synthetic NES cartridge",
                "sourceUrl": "https://retroachievements.org/game/99/hashes",
                "hashes": [{"md5": rabbitden_rcheevos::hash_ines(&image).unwrap(), "labels": []}],
            })
            .to_string(),
        )
        .unwrap();
        let listing = library.import_ra_capture(&capture).await.unwrap();
        let result = library
            .prepare_reviewed_nes_copy(
                &source.id,
                source.sha256.clone(),
                99,
                listing.capture_sha256,
                &games.join("prepared.nes"),
            )
            .await
            .unwrap();
        let crate::RaPreparation::Prepared { copy } = result else {
            panic!("Expected the verified archive preparation");
        };
        let output = copy.output.to_str().unwrap();
        let reopen = || library.open_saved_prepared_copy(&source.id, &source.sha256, output);
        let crate::RaPreparedCopyOpen::Opened { entry: prepared } = reopen().await.unwrap() else {
            panic!("Expected to open the prepared version");
        };

        // Even a full page of newer invalid receipts cannot hide the authentic one.
        let bytes: Vec<u8> = sqlx::query_scalar(
            "SELECT receipt_json FROM prepared_copy_receipts WHERE source_copy_id = ? AND output_path = ?",
        )
        .bind(&source.id)
        .bind(output)
        .fetch_one(&library.pool)
        .await
        .unwrap();
        let mut forged: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let bogus_fingerprint = "0".repeat(64);
        for index in 0..=13 {
            let id = if index == 13 { &other.id } else { &source.id };
            let path = games.join(format!("a-unverified-{index:02}.nes"));
            let path = path.to_str().unwrap();
            forged["copy"]["copyId"] = serde_json::json!(id);
            forged["copy"]["output"] = serde_json::json!(path);
            sqlx::query(
                "INSERT INTO prepared_copy_receipts
                     (source_copy_id, output_path, receipt_sha256, recorded_at, receipt_json)
                 VALUES (?, ?, ?, '2099-01-01T00:00:00Z', ?)",
            )
            .bind(id)
            .bind(path)
            .bind(&bogus_fingerprint)
            .bind(serde_json::to_vec(&forged).unwrap())
            .execute(&library.pool)
            .await
            .unwrap();
        }

        fs::remove_file(&original).unwrap();
        fs::remove_file(&unrelated).unwrap();
        library.scan(&games).await.unwrap();
        let revision = library.library_overview().await.unwrap().revision;
        let new_path = games.join("located.zip");
        fs::write(&new_path, &archive).unwrap();
        assert!(matches!(
            library
                .relink_cartridge(&other.id, &other.sha256, new_path.clone())
                .await,
            Err(Error::InvalidPspHomebrewZip(_))
        ));
        fs::write(&new_path, repacked).unwrap();
        assert!(matches!(
            library
                .relink_cartridge(&source.id, &source.sha256, new_path.clone())
                .await,
            Err(Error::InvalidCopyRelink(_))
        ));
        assert_eq!(library.library_overview().await.unwrap().revision, revision);

        fs::write(&new_path, &archive).unwrap();
        let moved = library
            .relink_cartridge(&source.id, &source.sha256, new_path.clone())
            .await
            .unwrap();
        assert_eq!(moved.copy_id, source.id);
        let crate::RaPreparedCopyOpen::Opened { entry: reopened } = reopen().await.unwrap() else {
            panic!("Expected to reopen the exact preparation from the moved original");
        };
        assert_eq!(reopened.id, prepared.id);
        assert_eq!(fs::read(&new_path).unwrap(), archive);
        assert_eq!(fs::read(&copy.output).unwrap(), image);
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn relink_refuses_a_replacement_for_a_registered_ntfs_folder() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("games");
        let moved_root = temp.path().join("moved games");
        fs::create_dir(&root).unwrap();
        if crate::scanner::open_root_directory(&root)
            .unwrap()
            .ntfs_key()
            .is_none()
        {
            // This boundary applies only to qualified local NTFS directories.
            return;
        }
        let original = root.join("original.nes");
        let selected = root.join("relocated.nes");
        let bytes = b"synthetic cartridge";
        fs::write(&original, bytes).unwrap();
        let library = Library::open(temp.path().join("library.sqlite"))
            .await
            .unwrap();
        library.scan(&root).await.unwrap();
        let copy = library.snapshot().await.unwrap().entries.remove(0);
        fs::remove_file(&original).unwrap();
        library.scan(&root).await.unwrap();
        let revision = library.library_overview().await.unwrap().revision;

        fs::rename(&root, &moved_root).unwrap();
        fs::create_dir(&root).unwrap();
        fs::write(&selected, bytes).unwrap();
        assert!(matches!(
            library
                .relink_cartridge(&copy.id, &copy.sha256, selected.clone())
                .await,
            Err(Error::RootBindingChanged),
        ));
        assert_eq!(library.library_overview().await.unwrap().revision, revision);
        let refused = library.snapshot().await.unwrap();
        assert_eq!(refused.entries[0].id, copy.id);
        assert_eq!(refused.entries[0].relative_path, copy.relative_path);
        assert_eq!(refused.entries[0].availability, Availability::Missing);

        fs::rename(&root, temp.path().join("other games")).unwrap();
        fs::write(moved_root.join("relocated.nes"), bytes).unwrap();
        fs::rename(&moved_root, &root).unwrap();
        let relink = library
            .relink_cartridge(&copy.id, &copy.sha256, selected.clone())
            .await
            .unwrap();
        assert_eq!(relink.copy_id, copy.id);
        let after = library.snapshot().await.unwrap();
        assert_eq!(after.entries[0].availability, Availability::Present);
        assert_eq!(after.entries[0].sha256, copy.sha256);
        assert_eq!(fs::read(selected).unwrap(), bytes);
    }

    #[tokio::test]
    async fn relink_preserves_copy_ids_across_supported_suffixes() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("cartridges");
        fs::create_dir(&root).unwrap();
        let suffixes = [
            "NES", "GB", "GBC", "GBA", "MD", "GEN", "SFC", "SMC", "Z64", "V64", "N64", "SMS", "GG",
            "32X", "SG", "A26", "A78", "LNX", "JAG", "J64", "NGP", "NGC", "NGPC", "WS", "WSC",
            "VB", "VBOY", "MIN", "NDS", "DSI", "IDS", "PCE", "DUCK", "NEO", "COL", "CV", "VEC",
            "CHF", "SV", "FDS", "D88", "PBP", "BIN", "NPC", "ZIP",
        ];
        for suffix in suffixes {
            fs::write(root.join(format!("Original.{suffix}")), suffix).unwrap();
        }
        let library = Library::open(temp.path().join("library.sqlite"))
            .await
            .unwrap();
        library.scan(&root).await.unwrap();
        let original = library.snapshot().await.unwrap();
        for suffix in suffixes {
            fs::remove_file(root.join(format!("Original.{suffix}"))).unwrap();
        }
        library.scan(&root).await.unwrap();

        for prior in original.entries {
            let suffix = prior.extension.as_deref().unwrap();
            let name = format!("Moved.{}", suffix.to_ascii_uppercase());
            let destination = root.join(&name);
            fs::write(&destination, suffix.to_ascii_uppercase()).unwrap();
            let moved = library
                .relink_cartridge(&prior.id, &prior.sha256, destination)
                .await;
            if matches!(suffix, "bin" | "npc") {
                assert!(matches!(moved, Err(Error::InvalidCopyRelink(_))));
                continue;
            }
            if suffix == "zip" {
                assert!(matches!(moved, Err(Error::InvalidPspHomebrewZip(_))));
                continue;
            }
            let moved = moved.unwrap();
            assert_eq!(moved.copy_id, prior.id);
            assert_eq!(moved.file_name, name);
            let current = library.snapshot().await.unwrap();
            let entry = current
                .entries
                .iter()
                .find(|entry| entry.id == prior.id)
                .unwrap();
            assert_eq!(entry.sha256, prior.sha256);
            assert_eq!(entry.extension, prior.extension);
            assert_eq!(entry.availability, Availability::Present);
        }
    }

    #[tokio::test]
    async fn relink_publishes_one_matching_location_and_keeps_existing_copy_identity() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("games");
        fs::create_dir(&root).unwrap();
        let original = root.join("old.gb");
        let duplicate = root.join("separate.gb");
        let outside = temp.path().join("outside.gb");
        for path in [&original, &duplicate, &outside] {
            fs::write(path, b"same").unwrap();
        }
        let library = Library::open(temp.path().join("library.sqlite"))
            .await
            .unwrap();
        library.scan(&root).await.unwrap();
        let before = library.snapshot().await.unwrap();
        let original_entry = before
            .entries
            .iter()
            .find(|row| row.file_name == "old.gb")
            .unwrap();
        let other = before
            .entries
            .iter()
            .find(|row| row.file_name == "separate.gb")
            .unwrap();
        fs::remove_file(&original).unwrap();
        let missing_scan = library.scan(&root).await.unwrap();

        let portable_source = temp.path().join("portable-games");
        fs::create_dir(&portable_source).unwrap();
        fs::write(portable_source.join("reserved.gb"), b"same").unwrap();
        let portable_library = Library::open(temp.path().join("portable.sqlite"))
            .await
            .unwrap();
        let portable_root = portable_library.scan(&portable_source).await.unwrap();
        let archive = temp.path().join("portable-library.sqlite");
        crate::transfer::export(portable_library.database_path(), &archive)
            .await
            .unwrap();
        let nested = root.join("nested");
        fs::create_dir(&nested).unwrap();
        library
            .bind_portable_root(&archive, &portable_root.root_id, &nested, None)
            .await
            .unwrap();
        let reserved = nested.join("reserved.gb");
        fs::write(&reserved, b"same").unwrap();

        let page = LibraryPageRequest {
            root_id: Some(missing_scan.root_id.clone()),
            availability: None,
            query: None,
            page_size: 1,
            cursor: None,
        };
        let missing = library.library_page(page.clone()).await.unwrap();
        let proposed = root.join("new.GB");
        fs::write(&proposed, b"diff").unwrap();
        assert!(matches!(
            library.relink_cartridge(&original_entry.id, &original_entry.sha256, proposed.clone()).await,
            Err(Error::InvalidCopyRelink(message)) if message.contains("saved bytes")
        ));
        assert!(matches!(
            library.relink_cartridge(&original_entry.id, &original_entry.sha256, outside.clone()).await,
            Err(Error::InvalidCopyRelink(message)) if message.contains("registered Library folder")
        ));
        assert!(matches!(
            library.relink_cartridge(&original_entry.id, &original_entry.sha256, duplicate.clone()).await,
            Err(Error::InvalidCopyRelink(message)) if message.contains("already tracks")
        ));
        assert!(matches!(
            library.relink_cartridge(&original_entry.id, &original_entry.sha256, reserved.clone()).await,
            Err(Error::InvalidCopyRelink(message)) if message.contains("already tracks")
        ));
        assert_eq!(
            library.library_page(page.clone()).await.unwrap().revision,
            missing.revision
        );

        fs::write(&proposed, b"same").unwrap();
        fs::write(&original, b"same").unwrap();
        assert!(matches!(
            library.relink_cartridge(&original_entry.id, &original_entry.sha256, proposed.clone()).await,
            Err(Error::InvalidCopyRelink(message)) if message.contains("saved location")
        ));
        assert!(matches!(
            library.relink_cartridge(&original_entry.id, &original_entry.sha256, original.clone()).await,
            Err(Error::InvalidCopyRelink(message)) if message.contains("saved location")
        ));
        fs::remove_file(&original).unwrap();
        // A second directory entry can share an inode without becoming an alias.
        fs::remove_file(&proposed).unwrap();
        fs::hard_link(&duplicate, &proposed).unwrap();
        let relink = library
            .relink_cartridge(&original_entry.id, &original_entry.sha256, proposed.clone())
            .await
            .unwrap();
        assert_eq!(relink.copy_id, original_entry.id);
        assert!(matches!(
            library
                .library_page(LibraryPageRequest {
                    cursor: missing.next_cursor,
                    ..page
                })
                .await,
            Err(Error::LibraryChanged)
        ));
        let published = library.snapshot().await.unwrap();
        assert_eq!(published.last_scan.unwrap().job_id, missing_scan.job_id);
        let relocated = published
            .entries
            .iter()
            .find(|entry| entry.id == original_entry.id)
            .unwrap();
        assert_eq!(relocated.file_name, "new.GB");
        assert_eq!(relocated.availability, Availability::Present);
        assert_eq!(relocated.root_id, original_entry.root_id);
        assert_eq!(relocated.first_seen_at, original_entry.first_seen_at);
        assert_eq!(relocated.sha256, original_entry.sha256);
        assert_eq!(published.entries.len(), 2);

        assert_eq!(fs::read(&reserved).unwrap(), b"same");
        fs::remove_file(reserved).unwrap();
        library.scan(&root).await.unwrap();
        let rescanned = library.snapshot().await.unwrap();
        assert_eq!(rescanned.entries.len(), 2);
        assert!(
            rescanned
                .entries
                .iter()
                .any(|entry| entry.id == other.id && entry.path == other.path)
        );
        assert!(
            rescanned
                .entries
                .iter()
                .any(|entry| entry.id == original_entry.id && entry.path == relink.path)
        );
        for path in [&proposed, &duplicate, &outside] {
            assert_eq!(fs::read(path).unwrap(), b"same");
        }
        assert!(!original.exists());
    }
}

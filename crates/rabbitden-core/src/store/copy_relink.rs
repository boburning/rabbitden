use crate::{
    Error, Library, Result,
    backup::file_error,
    inventory, jobs,
    paths::{try_claim_scan, workspace_files},
    scanner::{CopyObservation, observe_verified_copy},
};
use serde::Serialize;
use sqlx::{AssertSqlSafe, SqliteConnection};
use std::{
    fs, io,
    path::{Path, PathBuf},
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
    locator: String,
    relative_path: String,
    sha256: String,
    size_bytes: i64,
}

impl Library {
    /// Update only the location of a missing raw cartridge after verifying its saved bytes.
    pub async fn relink_cartridge(
        &self,
        copy_id: &str,
        expected_sha256: &str,
        selected: PathBuf,
    ) -> Result<CopyRelink> {
        let database = self.database_path.clone();
        let _lock = tokio::task::spawn_blocking(move || try_claim_scan(&database))
            .await??
            .ok_or(Error::ScanInProgress)?;
        let missing = sqlx::query_as!(
            MissingCopy,
            "SELECT root.locator, entry.relative_path, entry.sha256, entry.size_bytes
             FROM library_entries AS entry JOIN library_roots AS root ON root.id = entry.root_id
             WHERE entry.id = ? AND entry.sha256 = ? AND entry.availability = 'missing'
               AND root.storage_kind = 'desktop_directory'",
            copy_id,
            expected_sha256,
        )
        .fetch_optional(&self.pool)
        .await?
        .ok_or(Error::InvalidCopyRelink(
            "Select a missing cartridge from the current Library.",
        ))?;
        let database = self.database_path.clone();
        let verified =
            tokio::task::spawn_blocking(move || verify_location(&missing, &selected, &database))
                .await??;
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        if location_is_occupied(&mut write, Path::new(&verified.path), copy_id).await? {
            return Err(Error::InvalidCopyRelink(
                "Library already tracks a copy at the selected location.",
            ));
        }
        let checked_at = jobs::now();
        sqlx::query!(
            "UPDATE library_entries
             SET path = ?, relative_path = ?, file_name = ?, extension = ?,
                 availability = 'present', scanned_at = ?
             WHERE id = ?",
            verified.path,
            verified.relative_path,
            verified.file_name,
            verified.extension,
            checked_at,
            copy_id,
        )
        .execute(&mut *write)
        .await?;
        inventory::advance_revision(&mut write).await?;
        let verified = tokio::task::spawn_blocking(move || {
            verified.observation.recheck()?;
            require_absent(&verified.old)?;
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
}

fn verify_location(
    missing: &MissingCopy,
    selected: &Path,
    database: &Path,
) -> Result<VerifiedLocation> {
    let root = Path::new(&missing.locator);
    let requested = fs::canonicalize(selected).map_err(|error| file_error(selected, error))?;
    let relative = requested.strip_prefix(root).map_err(|_| {
        Error::InvalidCopyRelink("Choose a cartridge inside its registered Library folder.")
    })?;
    let previous = Path::new(&missing.relative_path);
    let extension = previous
        .extension()
        .and_then(|extension| extension.to_str())
        .filter(|extension| {
            extension.eq_ignore_ascii_case("nes") || extension.eq_ignore_ascii_case("gb")
        })
        .ok_or(Error::InvalidCopyRelink(
            "Choose a missing .nes or .gb cartridge.",
        ))?;
    if !requested
        .extension()
        .is_some_and(|selected| selected.eq_ignore_ascii_case(extension))
        || workspace_files(database).contains(&requested)
    {
        return Err(Error::InvalidCopyRelink(
            "Choose a file with the same cartridge extension.",
        ));
    }
    let old = root.join(previous);
    require_absent(&old)?;
    let size = u64::try_from(missing.size_bytes)
        .map_err(|_| Error::InvalidStoredValue("Negative cartridge file size".into()))?;
    let observation = observe_verified_copy(root, relative, size, &missing.sha256)?.ok_or(
        Error::InvalidCopyRelink("The selected file does not match this cartridge's saved bytes."),
    )?;
    let to_text = |path: &Path| {
        path.to_str()
            .map(str::to_owned)
            .ok_or_else(|| Error::UnsupportedPath(requested.clone()))
    };
    let file_name = requested
        .file_name()
        .ok_or(Error::InvalidCopyRelink("Choose a cartridge file."))?;
    Ok(VerifiedLocation {
        old,
        path: to_text(&requested)?,
        relative_path: to_text(relative)?,
        file_name: to_text(Path::new(file_name))?,
        extension: extension.to_ascii_lowercase(),
        observation,
    })
}

#[cfg(windows)]
pub(super) const LOCATION_COLLATION: &str = "rabbitden_windows_location";
#[cfg(not(windows))]
const LOCATION_COLLATION: &str = "BINARY";

async fn location_is_occupied(
    connection: &mut SqliteConnection,
    selected: &Path,
    copy_id: &str,
) -> Result<bool> {
    // The Windows collation is registered on the application connection.
    // Only the target's fixed collation name changes the SQL. All path data is bound.
    let statement = format!(
        "SELECT EXISTS (
            SELECT 1 FROM library_roots AS root
            WHERE root.storage_kind = 'desktop_directory'
              AND root.locator = ? COLLATE {LOCATION_COLLATION}
              AND (EXISTS (
                  SELECT 1 FROM library_entries AS copy
                  WHERE copy.root_id = root.id AND copy.id <> ?
                    AND copy.relative_path = ? COLLATE {LOCATION_COLLATION}
              ) OR EXISTS (
                  SELECT 1 FROM portable_copy_anchors AS anchor
                  WHERE anchor.root_id = root.id
                    AND anchor.relative_path = ? COLLATE {LOCATION_COLLATION}
              ))
        )"
    );
    for folder in selected.ancestors().skip(1) {
        let Some((folder_text, relative_path)) = folder
            .to_str()
            .zip(selected.strip_prefix(folder).ok().and_then(Path::to_str))
        else {
            return Err(Error::UnsupportedPath(selected.to_owned()));
        };
        let anchor = if cfg!(windows) {
            relative_path.replace('\\', "/")
        } else {
            relative_path.to_owned()
        };
        if sqlx::query_scalar::<_, bool>(AssertSqlSafe(statement.as_str()))
            .bind(folder_text)
            .bind(copy_id)
            .bind(relative_path)
            .bind(anchor)
            .fetch_one(&mut *connection)
            .await?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(windows)]
pub(super) fn compare_windows_paths(first: &str, second: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    use windows_sys::Win32::Globalization::{
        CSTR_EQUAL, CSTR_GREATER_THAN, CSTR_LESS_THAN, CompareStringOrdinal,
    };

    if first.is_ascii() && second.is_ascii() {
        return first
            .bytes()
            .map(|byte| byte.to_ascii_uppercase())
            .cmp(second.bytes().map(|byte| byte.to_ascii_uppercase()));
    }
    let first_wide: Vec<u16> = first.encode_utf16().collect();
    let second_wide: Vec<u16> = second.encode_utf16().collect();
    // SQLite's maximum string length fits i32, and UTF-16 uses no more units
    // than the UTF-8 inputs. Both buffers live through the call.
    let result = unsafe {
        CompareStringOrdinal(
            first_wide.as_ptr(),
            first_wide.len() as i32,
            second_wide.as_ptr(),
            second_wide.len() as i32,
            1,
        )
    };
    match result {
        CSTR_LESS_THAN => Ordering::Less,
        CSTR_EQUAL => Ordering::Equal,
        CSTR_GREATER_THAN => Ordering::Greater,
        _ => first.cmp(second),
    }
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

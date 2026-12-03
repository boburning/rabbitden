use crate::ScanIssue;
use same_file::Handle;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read},
    path::{Path, PathBuf},
};
use walkdir::WalkDir;

// A transport representation limit, not a maximum ROM size or scan budget.
const JSON_MAX_EXACT_INTEGER: u64 = (1_u64 << 53) - 1;

pub(crate) struct ScannedFile {
    pub path: String,
    pub relative_path: String,
    pub file_name: String,
    pub extension: Option<String>,
    pub size_bytes: u64,
    pub sha256: String,
}

#[derive(Default)]
pub(crate) struct ScanCollection {
    pub files: Vec<ScannedFile>,
    pub issues: Vec<ScanIssue>,
    pub symlinks_skipped: u64,
}

pub(crate) fn open_root_directory(path: &Path) -> io::Result<Handle> {
    let file = open_no_follow(path)?;
    if !file.metadata()?.is_dir() {
        return Err(io::Error::other("The scan root is no longer a directory"));
    }
    Handle::from_file(file)
}

pub(crate) fn collect(
    root: &Path,
    database: &Path,
    selected_root: Option<&Handle>,
) -> io::Result<ScanCollection> {
    verify_root(root, selected_root)?;
    let collected = collect_entries(root, database);
    verify_root(root, selected_root)?;
    Ok(collected)
}

pub(crate) fn verify_root(path: &Path, selected_root: Option<&Handle>) -> io::Result<()> {
    if let Some(selected) = selected_root {
        let current = open_root_directory(path)?;
        if &current != selected {
            return Err(io::Error::other("The selected scan directory changed"));
        }
    }
    Ok(())
}

fn collect_entries(root: &Path, database: &Path) -> ScanCollection {
    let mut result = ScanCollection::default();
    let excluded = database_files(database);
    for entry in WalkDir::new(root)
        .follow_links(false)
        .follow_root_links(false)
        .sort_by_file_name()
    {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                result.issues.push(ScanIssue {
                    path: error.path().unwrap_or(root).to_string_lossy().into_owned(),
                    code: "entry_unreadable".into(),
                    message: error.to_string(),
                });
                continue;
            }
        };
        if entry.depth() == 0 && !entry.file_type().is_dir() {
            result.issues.push(ScanIssue {
                path: root.to_string_lossy().into_owned(),
                code: "root_not_directory".into(),
                message: "The scan root is no longer a directory".into(),
            });
            break;
        }
        if entry.file_type().is_symlink() {
            result.symlinks_skipped += 1;
            continue;
        }
        if !entry.file_type().is_file() || excluded.iter().any(|p| p == entry.path()) {
            continue;
        }
        match scan_file(root, entry.path()) {
            Ok(file) => result.files.push(file),
            Err((code, error)) => result.issues.push(ScanIssue {
                path: entry.path().to_string_lossy().into_owned(),
                code: code.into(),
                message: error.to_string(),
            }),
        }
    }
    result
}

fn database_files(path: &Path) -> Vec<PathBuf> {
    ["", "-wal", "-shm", "-journal"]
        .into_iter()
        .map(|suffix| {
            let mut name = path.as_os_str().to_os_string();
            name.push(suffix);
            PathBuf::from(name)
        })
        .collect()
}

fn scan_file(root: &Path, path: &Path) -> Result<ScannedFile, (&'static str, io::Error)> {
    let invalid_path = || {
        (
            "unsupported_path",
            io::Error::new(
                io::ErrorKind::InvalidData,
                "Path is not valid UTF-8; no lossy identity was stored",
            ),
        )
    };
    let path_string = path.to_str().ok_or_else(invalid_path)?.to_owned();
    let relative_path = path
        .strip_prefix(root)
        .map_err(|error| {
            (
                "outside_root",
                io::Error::new(io::ErrorKind::InvalidData, error),
            )
        })?
        .to_str()
        .ok_or_else(invalid_path)?
        .to_owned();
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(invalid_path)?
        .to_owned();
    // Re-check after directory enumeration and reject final-component symlinks at open.
    let before = fs::symlink_metadata(path).map_err(|e| ("file_unreadable", e))?;
    if !before.is_file() {
        return Err((
            "file_changed",
            io::Error::other("File type changed while scanning"),
        ));
    }
    let mut file = open_no_follow(path)
        .and_then(Handle::from_file)
        .map_err(|e| ("file_unreadable", e))?;
    let opened = file
        .as_file()
        .metadata()
        .map_err(|e| ("file_unreadable", e))?;
    if !opened.is_file() {
        return Err((
            "file_changed",
            io::Error::other("Opened object is not a regular file"),
        ));
    }
    if opened.len() > JSON_MAX_EXACT_INTEGER {
        return Err((
            "size_not_representable",
            io::Error::other(
                "File size cannot be represented exactly by the current JSON number contract",
            ),
        ));
    }
    let mut digest = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    let mut read_bytes = 0_u64;
    loop {
        let count = file
            .as_file_mut()
            .read(&mut buffer)
            .map_err(|e| ("file_unreadable", e))?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
        read_bytes += count as u64;
    }
    verify_unchanged(path, &file, &opened, read_bytes)?;
    Ok(ScannedFile {
        path: path_string,
        relative_path,
        file_name,
        extension: path
            .extension()
            .and_then(|s| s.to_str())
            .map(str::to_ascii_lowercase),
        size_bytes: read_bytes,
        sha256: hex::encode(digest.finalize()),
    })
}

fn verify_unchanged(
    path: &Path,
    file: &Handle,
    opened: &fs::Metadata,
    read_bytes: u64,
) -> Result<(), (&'static str, io::Error)> {
    let after = file
        .as_file()
        .metadata()
        .map_err(|e| ("file_unreadable", e))?;
    // Keep both handles open for identity checks, including Windows file IDs.
    // Reuse the no-follow opener so a replacement symlink is never traversed.
    let current = open_no_follow(path)
        .and_then(Handle::from_file)
        .map_err(|e| ("file_changed", e))?;
    let current_metadata = current
        .as_file()
        .metadata()
        .map_err(|e| ("file_changed", e))?;
    if !current_metadata.is_file()
        || read_bytes != opened.len()
        || opened.len() != after.len()
        || after.len() != current_metadata.len()
        || opened.modified().ok() != after.modified().ok()
        || after.modified().ok() != current_metadata.modified().ok()
        || file != &current
    {
        return Err((
            "file_changed",
            io::Error::other("File changed while being read; scan it again"),
        ));
    }
    Ok(())
}

fn open_no_follow(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // Open directories too, and obtain the link itself for reparse points.
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        options.custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let file = options.open(path)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if file.metadata()?.file_attributes() & 0x0000_0400 != 0 {
            return Err(io::Error::other("Reparse points are not followed"));
        }
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_replacement_root_must_keep_the_selected_directory_identity() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("replacement");
        fs::create_dir(&root).unwrap();
        let selected = open_root_directory(&root).unwrap();
        let database = temp.path().join("library.sqlite3");
        assert!(collect(&root, &database, Some(&selected)).is_ok());
        fs::rename(&root, temp.path().join("original")).unwrap();
        fs::create_dir(&root).unwrap();
        assert!(collect(&root, &database, Some(&selected)).is_err());
        fs::remove_dir(&root).unwrap();
        fs::write(&root, b"not a directory").unwrap();
        assert!(collect(&root, &database, Some(&selected)).is_err());
        let normal_scan = collect(&root, &database, None).unwrap();
        assert!(normal_scan.files.is_empty());
        assert_eq!(normal_scan.issues[0].code, "root_not_directory");
    }

    #[cfg(unix)]
    #[test]
    fn a_root_symlink_to_the_selected_directory_is_not_followed() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("selected");
        let moved = temp.path().join("moved");
        fs::create_dir(&root).unwrap();
        let selected = open_root_directory(&root).unwrap();
        fs::rename(&root, &moved).unwrap();
        std::os::unix::fs::symlink(&moved, &root).unwrap();
        assert!(verify_root(&root, Some(&selected)).is_err());
    }

    #[test]
    fn replacement_with_matching_size_and_mtime_is_rejected() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("game.bin");
        fs::write(&path, b"abc").unwrap();
        let mut file = Handle::from_file(open_no_follow(&path).unwrap()).unwrap();
        let opened = file.as_file().metadata().unwrap();
        let mut bytes = Vec::new();
        let read_bytes = file.as_file_mut().read_to_end(&mut bytes).unwrap() as u64;
        verify_unchanged(&path, &file, &opened, read_bytes).unwrap();

        let retained = temp.path().join("original.bin");
        fs::rename(&path, &retained).unwrap();
        fs::write(&path, b"xyz").unwrap();
        File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_times(fs::FileTimes::new().set_modified(opened.modified().unwrap()))
            .unwrap();
        let replacement = fs::metadata(&path).unwrap();
        assert_eq!(opened.len(), replacement.len());
        assert_eq!(opened.modified().unwrap(), replacement.modified().unwrap());
        assert_eq!(
            verify_unchanged(&path, &file, &opened, read_bytes)
                .unwrap_err()
                .0,
            "file_changed"
        );
        assert_eq!(bytes, b"abc");
        assert_eq!(fs::read(retained).unwrap(), b"abc");
        assert_eq!(fs::read(path).unwrap(), b"xyz");
    }

    #[cfg(unix)]
    #[test]
    fn replacement_symlink_to_the_open_file_is_not_followed() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("game.bin");
        fs::write(&path, b"abc").unwrap();
        let file = Handle::from_file(open_no_follow(&path).unwrap()).unwrap();
        let opened = file.as_file().metadata().unwrap();
        let retained = temp.path().join("original.bin");
        fs::rename(&path, &retained).unwrap();
        std::os::unix::fs::symlink(&retained, &path).unwrap();
        assert_eq!(
            verify_unchanged(&path, &file, &opened, opened.len())
                .unwrap_err()
                .0,
            "file_changed"
        );
        assert_eq!(fs::read(retained).unwrap(), b"abc");
    }
}

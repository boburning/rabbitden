use crate::ScanIssue;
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

pub(crate) fn collect(root: &Path, database: &Path) -> ScanCollection {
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
    let mut file = open_no_follow(path).map_err(|e| ("file_unreadable", e))?;
    let opened = file.metadata().map_err(|e| ("file_unreadable", e))?;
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
        let count = file.read(&mut buffer).map_err(|e| ("file_unreadable", e))?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
        read_bytes += count as u64;
    }
    let after = file.metadata().map_err(|e| ("file_unreadable", e))?;
    let current = fs::symlink_metadata(path).map_err(|e| ("file_changed", e))?;
    if !current.is_file()
        || read_bytes != opened.len()
        || opened.len() != after.len()
        || after.len() != current.len()
        || opened.modified().ok() != after.modified().ok()
        || after.modified().ok() != current.modified().ok()
        || !same_file(&opened, &current)
    {
        return Err((
            "file_changed",
            io::Error::other("File changed while being read; scan it again"),
        ));
    }
    Ok(ScannedFile {
        path: path_string,
        relative_path,
        file_name,
        extension: path
            .extension()
            .and_then(|s| s.to_str())
            .map(str::to_ascii_lowercase),
        size_bytes: read_bytes,
        sha256: format!("{:x}", digest.finalize()),
    })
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
        // OPEN_REPARSE_POINT makes an encountered symlink a handle to the link.
        options.custom_flags(0x0020_0000);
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

#[cfg(unix)]
fn same_file(left: &fs::Metadata, right: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    left.dev() == right.dev() && left.ino() == right.ino()
}

#[cfg(not(unix))]
fn same_file(_left: &fs::Metadata, _right: &fs::Metadata) -> bool {
    // Windows compares length and modification time above. Native file IDs are
    // a later hardening step; a SHA-256 inventory is never RA verification.
    true
}

pub(crate) fn identity(value: &str) -> String {
    format!("{:x}", Sha256::digest(value.as_bytes()))
}

use crate::{
    ScanIssue, ScanIssueCode,
    paths::{open_no_follow, workspace_files},
};
use same_file::Handle;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read},
    path::Path,
    sync::atomic::{AtomicBool, AtomicI64, Ordering::Relaxed},
};
use walkdir::WalkDir;

// A transport representation limit, not a maximum ROM size or scan budget.
const JSON_MAX_EXACT_INTEGER: u64 = (1_u64 << 53) - 1;

#[derive(Serialize)]
pub(crate) struct ScannedFile {
    pub path: String,
    pub relative_path: String,
    pub file_name: String,
    pub extension: Option<String>,
    pub size_bytes: u64,
    pub sha256: String,
}

#[derive(Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub(crate) enum ScanObservation {
    File(ScannedFile),
    Issue(ScanIssue),
}

#[derive(Default)]
pub(crate) struct ScanDiagnostics {
    pub symlinks_skipped: u64,
}

#[derive(Default)]
pub(crate) struct ScanProgress {
    cancelled: AtomicBool,
    files_examined: AtomicI64,
}

impl ScanProgress {
    pub(crate) fn cancel(&self) {
        self.cancelled.store(true, Relaxed);
    }

    pub(crate) fn examined(&self) -> i64 {
        self.files_examined.load(Relaxed)
    }

    fn check(&self) -> io::Result<()> {
        if self.cancelled.load(Relaxed) {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "Scan cancelled"));
        }
        Ok(())
    }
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
    progress: &ScanProgress,
    stage: impl FnMut(ScanObservation) -> io::Result<()>,
) -> io::Result<ScanDiagnostics> {
    verify_root(root, selected_root)?;
    let collected = collect_entries(root, database, progress, stage)?;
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

fn collect_entries(
    root: &Path,
    database: &Path,
    progress: &ScanProgress,
    mut stage: impl FnMut(ScanObservation) -> io::Result<()>,
) -> io::Result<ScanDiagnostics> {
    let mut result = ScanDiagnostics::default();
    let excluded = workspace_files(database);
    for entry in WalkDir::new(root)
        .follow_links(false)
        .follow_root_links(false)
    {
        progress.check()?;
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                stage(ScanObservation::Issue(ScanIssue {
                    path: error.path().unwrap_or(root).to_string_lossy().into_owned(),
                    code: ScanIssueCode::EntryUnreadable,
                    message: error.to_string(),
                }))?;
                continue;
            }
        };
        if entry.depth() == 0 && !entry.file_type().is_dir() {
            stage(ScanObservation::Issue(ScanIssue {
                path: root.to_string_lossy().into_owned(),
                code: ScanIssueCode::RootNotDirectory,
                message: "The scan root is no longer a directory".into(),
            }))?;
            break;
        }
        if entry.file_type().is_symlink() {
            result.symlinks_skipped += 1;
            continue;
        }
        if !entry.file_type().is_file() || excluded.iter().any(|p| p == entry.path()) {
            continue;
        }
        let observation = match scan_file(root, entry.path(), progress) {
            Ok(file) => ScanObservation::File(file),
            Err((ScanIssueCode::ScanCancelled, error)) => return Err(error),
            Err((code, error)) => ScanObservation::Issue(ScanIssue {
                path: entry.path().to_string_lossy().into_owned(),
                code,
                message: error.to_string(),
            }),
        };
        // Keep a completed observation if cancellation arrived during the read.
        // The owner drains the queue; a partially read, cancelled file emits none.
        progress.files_examined.fetch_add(1, Relaxed);
        stage(observation)?;
    }
    Ok(result)
}

fn scan_file(
    root: &Path,
    path: &Path,
    progress: &ScanProgress,
) -> Result<ScannedFile, (ScanIssueCode, io::Error)> {
    let invalid_path = || {
        (
            ScanIssueCode::UnsupportedPath,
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
                ScanIssueCode::OutsideRoot,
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
    let before = fs::symlink_metadata(path).map_err(|e| (ScanIssueCode::FileUnreadable, e))?;
    if !before.is_file() {
        return Err((
            ScanIssueCode::FileChanged,
            io::Error::other("File type changed while scanning"),
        ));
    }
    let mut file = open_no_follow(path)
        .and_then(Handle::from_file)
        .map_err(|e| (ScanIssueCode::FileUnreadable, e))?;
    let opened = file
        .as_file()
        .metadata()
        .map_err(|e| (ScanIssueCode::FileUnreadable, e))?;
    if !opened.is_file() {
        return Err((
            ScanIssueCode::FileChanged,
            io::Error::other("Opened object is not a regular file"),
        ));
    }
    if opened.len() > JSON_MAX_EXACT_INTEGER {
        return Err((
            ScanIssueCode::SizeNotRepresentable,
            io::Error::other(
                "File size cannot be represented exactly by the current JSON number contract",
            ),
        ));
    }
    let mut digest = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    let mut read_bytes = 0_u64;
    loop {
        progress
            .check()
            .map_err(|error| (ScanIssueCode::ScanCancelled, error))?;
        let count = file
            .as_file_mut()
            .read(&mut buffer)
            .map_err(|e| (ScanIssueCode::FileUnreadable, e))?;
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
) -> Result<(), (ScanIssueCode, io::Error)> {
    let after = file
        .as_file()
        .metadata()
        .map_err(|e| (ScanIssueCode::FileUnreadable, e))?;
    // Keep both handles open for identity checks, including Windows file IDs.
    // Reuse the no-follow opener so a replacement symlink is never traversed.
    let current = open_no_follow(path)
        .and_then(Handle::from_file)
        .map_err(|e| (ScanIssueCode::FileChanged, e))?;
    let current_metadata = current
        .as_file()
        .metadata()
        .map_err(|e| (ScanIssueCode::FileChanged, e))?;
    if !current_metadata.is_file()
        || read_bytes != opened.len()
        || opened.len() != after.len()
        || after.len() != current_metadata.len()
        || opened.modified().ok() != after.modified().ok()
        || after.modified().ok() != current_metadata.modified().ok()
        || file != &current
    {
        return Err((
            ScanIssueCode::FileChanged,
            io::Error::other("File changed while being read; scan it again"),
        ));
    }
    Ok(())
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
        let progress = ScanProgress::default();
        let no_files = |_| panic!("the test directory has no files");
        assert!(collect(&root, &database, Some(&selected), &progress, no_files).is_ok());
        fs::rename(&root, temp.path().join("original")).unwrap();
        fs::create_dir(&root).unwrap();
        assert!(collect(&root, &database, Some(&selected), &progress, no_files).is_err());
        fs::remove_dir(&root).unwrap();
        fs::write(&root, b"not a directory").unwrap();
        assert!(collect(&root, &database, Some(&selected), &progress, no_files).is_err());
        let mut root_issue = None;
        collect(&root, &database, None, &progress, |observation| {
            if let ScanObservation::Issue(issue) = observation {
                root_issue = Some(issue);
            }
            Ok(())
        })
        .unwrap();
        assert_eq!(root_issue.unwrap().code, ScanIssueCode::RootNotDirectory);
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
        fs::File::options()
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
            ScanIssueCode::FileChanged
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
            ScanIssueCode::FileChanged
        );
        assert_eq!(fs::read(retained).unwrap(), b"abc");
    }
}

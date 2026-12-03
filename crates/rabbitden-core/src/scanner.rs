use crate::{
    ScanIssue, ScanIssueCode,
    fingerprint::{FingerprintError, fingerprint_reader},
    paths::{open_no_follow, open_scan_directory, workspace_files},
};
use cap_fs_ext::{FollowSymlinks, OpenOptionsFollowExt};
use cap_std::fs::{Dir, OpenOptions};
use same_file::Handle;
use serde::Serialize;
use std::{
    ffi::OsStr,
    fs, io,
    path::Path,
    sync::atomic::{AtomicBool, AtomicI64, Ordering::Relaxed},
};
mod walk;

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

pub(crate) struct ScanRoot {
    directory: Dir,
    identity: Handle,
}

pub(crate) fn open_root_directory(path: &Path) -> io::Result<ScanRoot> {
    let file = open_scan_directory(path)?;
    Ok(ScanRoot {
        identity: Handle::from_file(file.try_clone()?)?,
        directory: Dir::from_std_file(file),
    })
}

pub(crate) fn collect(
    root: &Path,
    database: &Path,
    selected_root: Option<&ScanRoot>,
    progress: &ScanProgress,
    mut stage: impl FnMut(ScanObservation) -> io::Result<()>,
) -> io::Result<ScanDiagnostics> {
    let opened;
    let selected = match selected_root {
        Some(root) => root,
        None => {
            opened = match open_root_directory(root) {
                Ok(directory) => directory,
                Err(error) => {
                    let code = if error.kind() == io::ErrorKind::NotADirectory {
                        ScanIssueCode::RootNotDirectory
                    } else {
                        ScanIssueCode::EntryUnreadable
                    };
                    stage(ScanObservation::Issue(ScanIssue {
                        path: root.to_string_lossy().into_owned(),
                        code,
                        message: error.to_string(),
                    }))?;
                    return Ok(ScanDiagnostics::default());
                }
            };
            &opened
        }
    };
    verify_root(root, Some(selected))?;
    let collected = collect_entries(root, database, &selected.directory, progress, stage)?;
    verify_root(root, Some(selected))?;
    Ok(collected)
}

pub(crate) fn verify_root(path: &Path, selected_root: Option<&ScanRoot>) -> io::Result<()> {
    if let Some(selected) = selected_root {
        let current = open_no_follow(path).and_then(Handle::from_file)?;
        if current != selected.identity {
            return Err(io::Error::other("The selected scan directory changed"));
        }
    }
    Ok(())
}

fn collect_entries(
    root: &Path,
    database: &Path,
    directory: &Dir,
    progress: &ScanProgress,
    mut stage: impl FnMut(ScanObservation) -> io::Result<()>,
) -> io::Result<ScanDiagnostics> {
    let mut result = ScanDiagnostics::default();
    let excluded = workspace_files(database);
    walk::walk(directory, progress, |entry| {
        let (directory, name, relative) = match entry {
            walk::Entry::Symlink => {
                result.symlinks_skipped += 1;
                return Ok(());
            }
            walk::Entry::Unreadable { relative, error } => {
                return stage(ScanObservation::Issue(ScanIssue {
                    path: root.join(relative).to_string_lossy().into_owned(),
                    code: ScanIssueCode::EntryUnreadable,
                    message: error.to_string(),
                }));
            }
            walk::Entry::File {
                directory,
                name,
                relative,
            } => (directory, name, relative),
        };
        let path = root.join(relative);
        if excluded.iter().any(|excluded_path| excluded_path == &path) {
            return Ok(());
        }
        let observation = match scan_file(&path, relative, directory, name, progress) {
            Ok(file) => ScanObservation::File(file),
            Err((ScanIssueCode::ScanCancelled, error)) => return Err(error),
            Err((code, error)) => ScanObservation::Issue(ScanIssue {
                path: path.to_string_lossy().into_owned(),
                code,
                message: error.to_string(),
            }),
        };
        // A cancelled read emits no observation for a partially read file.
        progress.files_examined.fetch_add(1, Relaxed);
        stage(observation)
    })?;
    Ok(result)
}

fn scan_file(
    path: &Path,
    relative: &Path,
    directory: &Dir,
    name: &OsStr,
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
    let relative_path = relative.to_str().ok_or_else(invalid_path)?.to_owned();
    let file_name = name.to_str().ok_or_else(invalid_path)?.to_owned();
    let mut file = open_read_at(directory, name).map_err(|e| (ScanIssueCode::FileUnreadable, e))?;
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
    let fingerprint = fingerprint_reader(file.as_file_mut(), || progress.check()).map_err(
        |error| match error {
            FingerprintError::Cancelled(error) => (ScanIssueCode::ScanCancelled, error),
            FingerprintError::Io(error) => (ScanIssueCode::FileUnreadable, error),
        },
    )?;
    verify_unchanged(directory, name, &file, &opened, fingerprint.size_bytes)?;
    Ok(ScannedFile {
        path: path_string,
        relative_path,
        file_name,
        extension: path
            .extension()
            .and_then(|s| s.to_str())
            .map(str::to_ascii_lowercase),
        size_bytes: fingerprint.size_bytes,
        sha256: fingerprint.sha256,
    })
}

fn open_read_at(directory: &Dir, name: &OsStr) -> io::Result<Handle> {
    let mut options = OpenOptions::new();
    options.read(true).follow(FollowSymlinks::No);
    #[cfg(unix)]
    {
        use cap_std::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK);
    }
    let file = directory.open_with(name, &options)?.into_std();
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if file.metadata()?.file_attributes() & 0x0000_0400 != 0 {
            return Err(io::Error::other("Reparse points are not followed"));
        }
    }
    Handle::from_file(file)
}

fn verify_unchanged(
    directory: &Dir,
    name: &OsStr,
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
    let current = open_read_at(directory, name).map_err(|e| (ScanIssueCode::FileChanged, e))?;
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
    use std::io::Read;

    #[cfg(unix)]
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
    fn opened_root_keeps_enumeration_and_bytes_after_an_ancestor_moves() {
        let temp = tempfile::tempdir().unwrap();
        let parent = temp.path().join("selected");
        let root = parent.join("library");
        let moved = temp.path().join("moved");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("original.bin"), b"original").unwrap();
        let selected = open_root_directory(&root).unwrap();
        fs::rename(&parent, &moved).unwrap();
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("original.bin"), b"other content").unwrap();
        fs::write(root.join("unrelated.bin"), b"unrelated").unwrap();

        let mut files = Vec::new();
        collect_entries(
            &root,
            &temp.path().join("library.sqlite3"),
            &selected.directory,
            &ScanProgress::default(),
            |observation| {
                let ScanObservation::File(file) = observation else {
                    panic!("an opened directory must remain readable");
                };
                files.push(file);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].relative_path, "original.bin");
        let expected = fingerprint_reader(b"original".as_slice(), || Ok(())).unwrap();
        assert_eq!(files[0].sha256, expected.sha256);
        assert_eq!(
            fs::read(moved.join("library/original.bin")).unwrap(),
            b"original"
        );
    }

    #[cfg(windows)]
    #[test]
    fn opened_root_uses_windows_directory_sharing() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("selected");
        let moved = temp.path().join("moved");
        fs::create_dir(&root).unwrap();
        let selected = open_root_directory(&root).unwrap();
        assert!(fs::rename(&root, &moved).is_err());
        assert!(verify_root(&root, Some(&selected)).is_ok());
        drop(selected);
        fs::rename(&root, &moved).unwrap();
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
        let directory = open_root_directory(temp.path()).unwrap().directory;
        let name = OsStr::new("game.bin");
        let mut file = open_read_at(&directory, name).unwrap();
        let opened = file.as_file().metadata().unwrap();
        let mut bytes = Vec::new();
        let read_bytes = file.as_file_mut().read_to_end(&mut bytes).unwrap() as u64;
        verify_unchanged(&directory, name, &file, &opened, read_bytes).unwrap();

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
            verify_unchanged(&directory, name, &file, &opened, read_bytes)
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
        let directory = open_root_directory(temp.path()).unwrap().directory;
        let name = OsStr::new("game.bin");
        let file = open_read_at(&directory, name).unwrap();
        let opened = file.as_file().metadata().unwrap();
        let retained = temp.path().join("original.bin");
        fs::rename(&path, &retained).unwrap();
        std::os::unix::fs::symlink(&retained, &path).unwrap();
        assert_eq!(
            verify_unchanged(&directory, name, &file, &opened, opened.len())
                .unwrap_err()
                .0,
            ScanIssueCode::FileChanged
        );
        assert_eq!(fs::read(retained).unwrap(), b"abc");
    }
}

use crate::{
    ScanIssue, ScanIssueCode,
    fingerprint::{FingerprintError, fingerprint_reader},
    paths::{open_no_follow, workspace_files},
    storage::StorageEntry,
};
use cap_fs_ext::{FollowSymlinks, OpenOptionsFollowExt};
use cap_std::fs::{Dir, OpenOptions};
pub(crate) use identity::FileIdentity;
use serde::Serialize;
use std::ffi::OsStr;
use std::{
    fs, io,
    path::Path,
    sync::atomic::{AtomicBool, AtomicI64, Ordering::Relaxed},
};
mod identity;
mod read_copy;
mod walk;
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub(crate) use read_copy::observe_launch_copy;
pub(crate) use read_copy::{
    CopyObservation, VerifiedCopyInput, capture_verified_copy, observe_verified_copy,
    observe_verified_prefix, observe_verified_snapshot, open_current_copy_root, read_verified_copy,
    read_verified_prefix, snapshot_verified_copy,
};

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
    identity: FileIdentity,
    #[cfg(windows)]
    ntfs_key: Option<[u8; 24]>,
}

impl ScanRoot {
    pub(crate) fn matches_watch(&self, anchor: &WatchAnchor) -> bool {
        self.identity == anchor.identity
    }

    fn require_ntfs_binding(&self, expected: Option<&[u8]>) -> crate::Result<()> {
        require_ntfs_binding(expected, self.ntfs_key())
    }

    #[cfg(windows)]
    pub(crate) fn ntfs_key(&self) -> Option<&[u8]> {
        self.ntfs_key.as_ref().map(<[u8; 24]>::as_slice)
    }

    #[cfg(not(windows))]
    pub(crate) fn ntfs_key(&self) -> Option<&[u8]> {
        None
    }
}

pub(crate) struct WatchAnchor {
    // Keep the original identity allocated even if its pathname is removed.
    _handle: fs::File,
    identity: FileIdentity,
}

pub(crate) fn open_watch_anchor(
    path: &Path,
    expected_ntfs_key: Option<&[u8]>,
) -> crate::Result<WatchAnchor> {
    let read_error = |source| crate::Error::ScanSource {
        path: path.into(),
        source,
    };
    // Windows' default sharing mode lets the original be renamed or deleted.
    let file = open_no_follow(path).map_err(read_error)?;
    let identity = directory_identity(&file).map_err(read_error)?;
    if expected_ntfs_key.is_some() {
        #[cfg(windows)]
        let key = identity.local_ntfs_key(&file);
        #[cfg(windows)]
        let observed = key.as_ref().map(<[u8; 24]>::as_slice);
        #[cfg(not(windows))]
        let observed = None;
        require_ntfs_binding(expected_ntfs_key, observed)?;
    }
    Ok(WatchAnchor {
        _handle: file,
        identity,
    })
}

fn require_ntfs_binding(expected: Option<&[u8]>, observed: Option<&[u8]>) -> crate::Result<()> {
    if expected.is_some_and(|saved| observed != Some(saved)) {
        return Err(crate::Error::RootBindingChanged);
    }
    Ok(())
}

pub(crate) fn open_root_directory(path: &Path) -> io::Result<ScanRoot> {
    #[cfg(unix)]
    let file = open_no_follow(path)?;
    #[cfg(windows)]
    let file = crate::paths::open_scan_directory(path)?;
    let identity = directory_identity(&file)?;
    Ok(ScanRoot {
        #[cfg(windows)]
        ntfs_key: identity.local_ntfs_key(&file),
        directory: Dir::from_std_file(file),
        identity,
    })
}

fn directory_identity(file: &fs::File) -> io::Result<FileIdentity> {
    if !file.metadata()?.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotADirectory,
            "The scan root is no longer a directory",
        ));
    }
    FileIdentity::read(file)
}

pub(crate) struct CollectedScan {
    pub diagnostics: ScanDiagnostics,
    pub opened_root: Option<ScanRoot>,
}

#[derive(Debug)]
pub(crate) enum CollectionFailure {
    Source(io::Error),
    Traverse(io::Error),
}

pub(crate) fn collect(
    root: &Path,
    database: &Path,
    selected_root: Option<&io::Result<ScanRoot>>,
    progress: &ScanProgress,
    mut stage: impl FnMut(ScanObservation) -> io::Result<()>,
) -> Result<CollectedScan, CollectionFailure> {
    let mut opened = None;
    let opened_result = selected_root.unwrap_or_else(|| opened.insert(open_root_directory(root)));
    let selected = match opened_result {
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
            }))
            .map_err(CollectionFailure::Traverse)?;
            return Ok(CollectedScan {
                diagnostics: ScanDiagnostics::default(),
                opened_root: None,
            });
        }
    };
    verify_root(root, Some(selected)).map_err(CollectionFailure::Source)?;
    let diagnostics = collect_entries(root, database, &selected.directory, progress, stage)
        .map_err(CollectionFailure::Traverse)?;
    verify_root(root, Some(selected)).map_err(CollectionFailure::Source)?;
    Ok(CollectedScan {
        diagnostics,
        opened_root: opened.and_then(Result::ok),
    })
}

pub(crate) fn verify_root(path: &Path, selected_root: Option<&ScanRoot>) -> io::Result<()> {
    if let Some(selected) = selected_root {
        let current = FileIdentity::read(&open_no_follow(path)?)?;
        if current != selected.identity {
            return Err(io::Error::other("The selected scan directory changed"));
        }
    }
    Ok(())
}

fn collect_entries(
    root: &Path,
    database: &Path,
    root_directory: &Dir,
    progress: &ScanProgress,
    mut stage: impl FnMut(ScanObservation) -> io::Result<()>,
) -> io::Result<ScanDiagnostics> {
    let mut result = ScanDiagnostics::default();
    let excluded = workspace_files(database);
    let workspace = database
        .parent()
        .ok_or_else(|| io::Error::other("The database has no parent directory"))?;
    walk::walk(root_directory, root, workspace, progress, |entry| {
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
        let observation =
            match scan_file(&path, relative, root_directory, directory, name, progress) {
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
    root_directory: &Dir,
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
    let mut file =
        open_read_at(directory, name).map_err(|error| (ScanIssueCode::FileUnreadable, error))?;
    let opened = file
        .metadata()
        .map_err(|e| (ScanIssueCode::FileUnreadable, e))?;
    let StorageEntry::ByteFile {
        declared_size: Some(declared_size),
    } = StorageEntry::from(&opened)
    else {
        return Err((
            ScanIssueCode::FileChanged,
            io::Error::other("Opened object is not a regular file"),
        ));
    };
    if declared_size > JSON_MAX_EXACT_INTEGER {
        return Err((
            ScanIssueCode::SizeNotRepresentable,
            io::Error::other(
                "File size cannot be represented exactly by the current JSON number contract",
            ),
        ));
    }
    let fingerprint = fingerprint_reader(&mut file, Some(declared_size), || progress.check())
        .map_err(|error| match error {
            FingerprintError::Cancelled(error) => (ScanIssueCode::ScanCancelled, error),
            FingerprintError::Io(error) => (ScanIssueCode::FileUnreadable, error),
            error @ FingerprintError::LengthChanged { .. } => (
                ScanIssueCode::FileChanged,
                io::Error::new(io::ErrorKind::InvalidData, error),
            ),
        })?;
    verify_unchanged(
        || open_at_current_path(root_directory, relative),
        &file,
        &opened,
    )?;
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

fn open_read_at(directory: &Dir, name: &OsStr) -> io::Result<fs::File> {
    open_read_at_with(
        directory,
        name,
        #[cfg(windows)]
        true,
    )
}

fn open_read_at_with(
    directory: &Dir,
    name: &OsStr,
    #[cfg(windows)] share_writes: bool,
) -> io::Result<fs::File> {
    let mut options = OpenOptions::new();
    options.read(true).follow(FollowSymlinks::No);
    #[cfg(unix)]
    {
        use cap_std::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK);
    }
    #[cfg(windows)]
    {
        use cap_std::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};
        options.share_mode(FILE_SHARE_READ | if share_writes { FILE_SHARE_WRITE } else { 0 });
    }
    let file = directory.open_with(name, &options)?.into_std();
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        if file.metadata()?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(io::Error::other("Reparse points are not followed"));
        }
    }
    Ok(file)
}

pub(crate) fn verify_unchanged(
    reopen: impl FnOnce() -> io::Result<fs::File>,
    file: &fs::File,
    opened: &fs::Metadata,
) -> Result<(), (ScanIssueCode, io::Error)> {
    let after = file
        .metadata()
        .map_err(|e| (ScanIssueCode::FileUnreadable, e))?;
    let current = reopen().map_err(|e| (ScanIssueCode::FileChanged, e))?;
    let current_metadata = current
        .metadata()
        .map_err(|e| (ScanIssueCode::FileChanged, e))?;
    if !current_metadata.is_file()
        || opened.len() != after.len()
        || after.len() != current_metadata.len()
        || opened.modified().ok() != after.modified().ok()
        || after.modified().ok() != current_metadata.modified().ok()
        || FileIdentity::read(file).map_err(|e| (ScanIssueCode::FileUnreadable, e))?
            != FileIdentity::read(&current).map_err(|e| (ScanIssueCode::FileChanged, e))?
    {
        return Err((
            ScanIssueCode::FileChanged,
            io::Error::other("File changed while being read; scan it again"),
        ));
    }
    Ok(())
}

// The original parent may still permit reads after it moves away from this path.
fn open_at_current_path(root: &Dir, relative: &Path) -> io::Result<fs::File> {
    open_at_current_path_with(root, relative, open_read_at)
}

#[cfg(all(windows, target_arch = "x86_64"))]
fn hold_at_current_path(root: &Dir, relative: &Path) -> io::Result<fs::File> {
    open_at_current_path_with(root, relative, |directory, name| {
        open_read_at_with(directory, name, false)
    })
}

fn open_at_current_path_with(
    root: &Dir,
    relative: &Path,
    open: impl FnOnce(&Dir, &OsStr) -> io::Result<fs::File>,
) -> io::Result<fs::File> {
    let (Some(parent), Some(name)) = (relative.parent(), relative.file_name()) else {
        return Err(io::Error::other("A scan file must have a relative name"));
    };
    if parent.as_os_str().is_empty() {
        open(root, name)
    } else {
        open(&walk::reopen(root, parent)?, name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::io::Read;

    #[cfg(windows)]
    #[test]
    fn windows_scan_pins_the_root_until_its_handle_closes() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("selected");
        let moved = temp.path().join("moved");
        fs::create_dir(&root).unwrap();
        let selected = open_root_directory(&root).unwrap();
        let source = root.join("fixture.bin");
        let renamed = root.join("renamed.bin");
        fs::write(&source, b"fixture").unwrap();
        let reader = open_read_at(&selected.directory, OsStr::new("fixture.bin")).unwrap();
        assert!(fs::rename(&source, &renamed).is_err());
        drop(reader);
        fs::rename(&source, &renamed).unwrap();
        assert!(fs::rename(&root, &moved).is_err());
        verify_root(&root, Some(&selected)).unwrap();
        drop(selected);
        fs::rename(&root, &moved).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_replacement_root_must_keep_the_selected_directory_identity() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("replacement");
        fs::create_dir(&root).unwrap();
        let selected = Ok(open_root_directory(&root).unwrap());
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
        let expected = fingerprint_reader(b"original".as_slice(), None, || Ok(())).unwrap();
        assert_eq!(files[0].sha256, expected.sha256);
        assert_eq!(
            fs::read(moved.join("library/original.bin")).unwrap(),
            b"original"
        );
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

    #[cfg(unix)]
    #[test]
    fn replacement_with_matching_size_and_mtime_is_rejected() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("game.bin");
        fs::write(&path, b"abc").unwrap();
        let root = open_root_directory(temp.path()).unwrap();
        let reopen = || open_at_current_path(&root.directory, Path::new("game.bin"));
        let mut file = reopen().unwrap();
        let opened = file.metadata().unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        verify_unchanged(reopen, &file, &opened).unwrap();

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
            verify_unchanged(reopen, &file, &opened).unwrap_err().0,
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
        let opened = file.metadata().unwrap();
        let retained = temp.path().join("original.bin");
        fs::rename(&path, &retained).unwrap();
        std::os::unix::fs::symlink(&retained, &path).unwrap();
        assert_eq!(
            verify_unchanged(
                || open_at_current_path(&directory, Path::new(name)),
                &file,
                &opened,
            )
            .unwrap_err()
            .0,
            ScanIssueCode::FileChanged
        );
        assert_eq!(fs::read(retained).unwrap(), b"abc");
    }

    #[cfg(unix)]
    #[test]
    fn a_file_from_a_moved_parent_is_rejected_at_its_original_path() {
        let temp = tempfile::tempdir().unwrap();
        let root_path = temp.path().join("root");
        let parent_path = root_path.join("nested");
        let relative = Path::new("nested/game.bin");
        let name = OsStr::new("game.bin");
        fs::create_dir_all(&parent_path).unwrap();
        fs::write(root_path.join(relative), b"abc").unwrap();
        let root = open_root_directory(&root_path).unwrap();
        let parent = walk::reopen(&root.directory, Path::new("nested")).unwrap();
        let file = open_read_at(&parent, name).unwrap();
        let opened = file.metadata().unwrap();
        let moved = temp.path().join("moved");
        fs::rename(&parent_path, &moved).unwrap();
        fs::create_dir(&parent_path).unwrap();
        fs::write(root_path.join(relative), b"xyz").unwrap();
        assert_eq!(
            FileIdentity::read(&open_read_at(&parent, name).unwrap()).unwrap(),
            FileIdentity::read(&file).unwrap(),
        );
        assert_eq!(
            verify_unchanged(
                || open_at_current_path(&root.directory, relative),
                &file,
                &opened,
            )
            .unwrap_err()
            .0,
            ScanIssueCode::FileChanged
        );
    }
}

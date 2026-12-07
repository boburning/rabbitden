use super::{ScanRoot, open_at_current_path, open_root_directory, verify_root, verify_unchanged};
use crate::{
    Error, Result,
    fingerprint::{FingerprintError, fingerprint_copy, fingerprint_reader},
    paths::verify_saved_root_path,
};
use std::{
    fs::{File, Metadata},
    io::{self, Read, Seek, Write},
    path::{Component, Path, PathBuf},
};

/// Read a single registered copy with a bounded buffer and the scanner's
/// handle-relative access checks. Validate the bytes against its scan evidence.
pub(crate) fn read_verified_copy(
    root: &Path,
    relative: &Path,
    expected_bytes: u64,
    expected_sha256: &str,
    limit: usize,
    expected_ntfs_key: Option<&[u8]>,
) -> Result<Option<Vec<u8>>> {
    let bytes = observe_copy(root, relative, expected_bytes, expected_ntfs_key, |file| {
        read_copy_bytes(file, expected_bytes, limit)
    })?;
    let Some(bytes) = bytes else {
        return Ok(None);
    };
    let fingerprint = fingerprint_reader(bytes.as_slice(), Some(expected_bytes), || Ok(()))
        .map_err(|source| Error::ScanSource {
            path: root.join(relative),
            source: io::Error::other(source),
        })?;
    Ok((fingerprint.sha256 == expected_sha256).then_some(bytes))
}

pub(crate) enum VerifiedCopyInput {
    Buffered(Vec<u8>),
    Seekable(File),
}

/// Snapshot the complete fingerprinted file while it is open under the saved root.
pub(crate) fn snapshot_verified_copy(
    root: &Path,
    relative: &Path,
    expected_bytes: u64,
    expected_sha256: &str,
    expected_ntfs_key: Option<&[u8]>,
) -> Result<Option<File>> {
    Ok(observe_verified_snapshot(
        root,
        relative,
        expected_bytes,
        expected_sha256,
        expected_ntfs_key,
    )?
    .map(|(snapshot, _)| snapshot))
}

/// Keep the registered source open alongside its exact, seekable snapshot.
pub(crate) fn observe_verified_snapshot(
    root: &Path,
    relative: &Path,
    expected_bytes: u64,
    expected_sha256: &str,
    expected_ntfs_key: Option<&[u8]>,
) -> Result<Option<(File, CopyObservation)>> {
    observe_open_copy(
        root,
        relative,
        expected_bytes,
        expected_ntfs_key,
        open_at_current_path,
        |file| snapshot_open_copy(file, expected_bytes, expected_sha256),
    )
    .map_err(classify_scratch_error)
}

/// Capture only bytes that produce the saved fingerprint. The caller can
/// select scratch storage for formats whose readers seek within the source.
pub(crate) fn capture_verified_copy(
    root: &Path,
    relative: &Path,
    expected_bytes: u64,
    expected_sha256: &str,
    buffer_limit: usize,
    expected_ntfs_key: Option<&[u8]>,
    should_spool: impl FnOnce(&mut File, u64) -> io::Result<bool>,
) -> Result<Option<VerifiedCopyInput>> {
    observe_copy(root, relative, expected_bytes, expected_ntfs_key, |file| {
        let spool = match should_spool(file, expected_bytes) {
            Ok(spool) => spool,
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(error) => return Err(error),
        };
        file.rewind()?;
        if !spool {
            let Some(bytes) = read_copy_bytes(file, expected_bytes, buffer_limit)? else {
                return Ok(None);
            };
            let fingerprint = fingerprint_reader(bytes.as_slice(), Some(expected_bytes), || Ok(()))
                .map_err(io::Error::other)?;
            return Ok((fingerprint.sha256 == expected_sha256)
                .then_some(VerifiedCopyInput::Buffered(bytes)));
        }
        Ok(snapshot_open_copy(file, expected_bytes, expected_sha256)?
            .map(VerifiedCopyInput::Seekable))
    })
    .map_err(classify_scratch_error)
}

fn snapshot_open_copy(
    file: &mut File,
    expected_bytes: u64,
    expected_sha256: &str,
) -> io::Result<Option<File>> {
    let scratch_directory = std::env::temp_dir();
    let mut snapshot = tempfile::tempfile_in(&scratch_directory)
        .map_err(|error| scratch_error(&scratch_directory, "create", error))?;
    let output = ScratchWriter {
        file: &mut snapshot,
        directory: &scratch_directory,
    };
    match fingerprint_copy(file, output, expected_bytes, || Ok(())) {
        Ok(fingerprint) => Ok((fingerprint.sha256 == expected_sha256).then_some(snapshot)),
        Err(FingerprintError::LengthChanged { .. }) => Ok(None),
        Err(FingerprintError::Io(error) | FingerprintError::Cancelled(error)) => Err(error),
    }
}

struct ScratchWriter<'a> {
    file: &'a mut File,
    directory: &'a Path,
}

impl Write for ScratchWriter<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.file
            .write(bytes)
            .map_err(|error| scratch_error(self.directory, "write", error))
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file
            .flush()
            .map_err(|error| scratch_error(self.directory, "flush", error))
    }
}

#[derive(Debug, thiserror::Error)]
#[error("Could not {action} a temporary cartridge snapshot in {directory:?} ({source})")]
struct ScratchAccessError {
    directory: PathBuf,
    action: &'static str,
    source: io::Error,
}

fn scratch_error(directory: &Path, action: &'static str, error: io::Error) -> io::Error {
    io::Error::new(
        error.kind(),
        ScratchAccessError {
            directory: directory.into(),
            action,
            source: error,
        },
    )
}

fn classify_scratch_error(error: Error) -> Error {
    let Error::ScanSource { path, source } = error else {
        return error;
    };
    match source
        .get_ref()
        .and_then(|cause| cause.downcast_ref::<ScratchAccessError>())
    {
        Some(cause) => Error::Io {
            path: cause.directory.clone(),
            source,
        },
        None => Error::ScanSource { path, source },
    }
}

fn read_copy_bytes(
    file: &mut File,
    expected_bytes: u64,
    limit: usize,
) -> io::Result<Option<Vec<u8>>> {
    if expected_bytes > limit as u64 {
        return Ok(None);
    }
    let mut bytes = Vec::with_capacity(expected_bytes as usize);
    file.take((limit as u64).saturating_add(1))
        .read_to_end(&mut bytes)?;
    Ok((bytes.len() as u64 == expected_bytes).then_some(bytes))
}

/// Keep only the prefix while fingerprinting the entire open registered file.
pub(crate) fn read_verified_prefix<const N: usize>(
    root: &Path,
    relative: &Path,
    expected_bytes: u64,
    expected_sha256: &str,
    expected_ntfs_key: Option<&[u8]>,
) -> Result<Option<Vec<u8>>> {
    Ok(observe_verified_prefix::<N>(
        root,
        relative,
        expected_bytes,
        expected_sha256,
        expected_ntfs_key,
    )?
    .map(|(prefix, _)| prefix))
}

/// Hold the registered source identity for a final check after verifying its bytes.
pub(crate) fn observe_verified_copy(
    root: &Path,
    relative: &Path,
    expected_bytes: u64,
    expected_sha256: &str,
    expected_ntfs_key: Option<&[u8]>,
) -> Result<Option<CopyObservation>> {
    Ok(observe_verified_prefix::<0>(
        root,
        relative,
        expected_bytes,
        expected_sha256,
        expected_ntfs_key,
    )?
    .map(|(_, observation)| observation))
}

/// Verify the registered source without allowing a Windows writer to edit
/// it until the native handoff has started.
#[cfg(any(windows, all(target_os = "linux", target_arch = "x86_64")))]
pub(crate) fn observe_launch_copy(
    root: &Path,
    relative: &Path,
    expected_bytes: u64,
    expected_sha256: &str,
    expected_ntfs_key: Option<&[u8]>,
) -> Result<Option<CopyObservation>> {
    #[cfg(windows)]
    let open = super::hold_at_current_path;
    #[cfg(target_os = "linux")]
    let open = open_at_current_path;
    Ok(observe_open_copy(
        root,
        relative,
        expected_bytes,
        expected_ntfs_key,
        open,
        |file| match fingerprint_reader(file, Some(expected_bytes), || Ok(())) {
            Ok(value) => Ok((value.sha256 == expected_sha256).then_some(())),
            Err(FingerprintError::LengthChanged { .. }) => Ok(None),
            Err(FingerprintError::Io(error) | FingerprintError::Cancelled(error)) => Err(error),
        },
    )?
    .map(|(_, observation)| observation))
}

/// Capture a prefix and retain the open source for a final path and metadata check.
pub(crate) fn observe_verified_prefix<const N: usize>(
    root: &Path,
    relative: &Path,
    expected_bytes: u64,
    expected_sha256: &str,
    expected_ntfs_key: Option<&[u8]>,
) -> Result<Option<(Vec<u8>, CopyObservation)>> {
    let observed = observe_open_copy(
        root,
        relative,
        expected_bytes,
        expected_ntfs_key,
        open_at_current_path,
        |file| {
            let mut prefix = vec![0; expected_bytes.min(N as u64) as usize];
            match file.read_exact(&mut prefix) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
                Err(error) => return Err(error),
            }
            match fingerprint_reader(prefix.as_slice().chain(file), Some(expected_bytes), || {
                Ok(())
            }) {
                // Recheck the open file and its path after a complete read, even if its hash differs.
                Ok(fingerprint) => Ok(Some(
                    (fingerprint.sha256 == expected_sha256).then_some(prefix),
                )),
                Err(FingerprintError::LengthChanged { .. }) => Ok(None),
                Err(FingerprintError::Io(error) | FingerprintError::Cancelled(error)) => Err(error),
            }
        },
    )?;
    Ok(observed.and_then(|(prefix, observation)| prefix.map(|prefix| (prefix, observation))))
}

fn observe_copy<T>(
    root: &Path,
    relative: &Path,
    expected_bytes: u64,
    expected_ntfs_key: Option<&[u8]>,
    read: impl FnOnce(&mut File) -> io::Result<Option<T>>,
) -> Result<Option<T>> {
    Ok(observe_open_copy(
        root,
        relative,
        expected_bytes,
        expected_ntfs_key,
        open_at_current_path,
        read,
    )?
    .map(|(result, _)| result))
}

pub(crate) struct CopyObservation {
    root: PathBuf,
    relative: PathBuf,
    source: ScanRoot,
    file: File,
    opened: Metadata,
}

impl CopyObservation {
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    pub(crate) fn file_name(&self) -> Option<&str> {
        self.relative.file_name()?.to_str()
    }

    pub(crate) fn file_identity(&self) -> Result<super::FileIdentity> {
        super::FileIdentity::read(&self.file).map_err(|source| Error::ScanSource {
            path: self.root.join(&self.relative),
            source,
        })
    }

    pub(crate) fn recheck(&self) -> Result<()> {
        let access_error = |source| Error::ScanSource {
            path: self.root.join(&self.relative),
            source,
        };
        verify_unchanged(
            || open_at_current_path(&self.source.directory, &self.relative),
            &self.file,
            &self.opened,
        )
        .map_err(|(_, error)| access_error(error))?;
        verify_root(&self.root, Some(&self.source)).map_err(access_error)?;
        verify_saved_root_path(&self.root)
    }

    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    pub(crate) fn recheck_for_launch(&self) -> Result<()> {
        self.recheck_before_handoff()
            .map_err(|_| Error::LibraryChanged)
    }

    pub(crate) fn recheck_before_handoff(&self) -> Result<()> {
        self.recheck()?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt as _;

            // Resetting the modification time after an edit still advances ctime.
            let current = self.file.metadata().map_err(|source| Error::ScanSource {
                path: self.root.join(&self.relative),
                source,
            })?;
            if self.opened.ctime() != current.ctime()
                || self.opened.ctime_nsec() != current.ctime_nsec()
            {
                return Err(Error::LibraryChanged);
            }
        }
        Ok(())
    }
}

pub(crate) fn open_current_copy_root(
    root: &Path,
    expected_ntfs_key: Option<&[u8]>,
    access_path: &Path,
) -> Result<ScanRoot> {
    let access_error = |source| Error::ScanSource {
        path: access_path.to_owned(),
        source,
    };
    verify_saved_root_path(root)?;
    let source = open_root_directory(root).map_err(access_error)?;
    source.require_ntfs_binding(expected_ntfs_key)?;
    verify_root(root, Some(&source)).map_err(access_error)?;
    verify_saved_root_path(root)?;
    Ok(source)
}

fn observe_open_copy<T>(
    root: &Path,
    relative: &Path,
    expected_bytes: u64,
    expected_ntfs_key: Option<&[u8]>,
    open: impl FnOnce(&cap_std::fs::Dir, &Path) -> io::Result<File>,
    read: impl FnOnce(&mut File) -> io::Result<Option<T>>,
) -> Result<Option<(T, CopyObservation)>> {
    if relative.as_os_str().is_empty()
        || !relative
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
    {
        return Err(Error::InvalidStoredValue(
            "Invalid relative copy path".into(),
        ));
    }
    let path = root.join(relative);
    let access_error = |source| Error::ScanSource {
        path: path.clone(),
        source,
    };
    let source = open_current_copy_root(root, expected_ntfs_key, &path)?;
    let mut file = open(&source.directory, relative).map_err(access_error)?;
    let opened = file.metadata().map_err(access_error)?;
    if !opened.is_file() || opened.len() != expected_bytes {
        return Ok(None);
    }
    let Some(result) = read(&mut file).map_err(access_error)? else {
        return Ok(None);
    };
    let observation = CopyObservation {
        root: root.to_owned(),
        relative: relative.to_owned(),
        source,
        file,
        opened,
    };
    observation.recheck()?;
    Ok(Some((result, observation)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[cfg(any(windows, all(target_os = "linux", target_arch = "x86_64")))]
    #[test]
    fn launch_observation_checks_for_an_edit_through_handoff() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().canonicalize().unwrap();
        let relative = Path::new("game.pbp");
        let path = root.join(relative);
        let original = b"original";
        let replacement = b"modified";
        fs::write(&path, original).unwrap();
        let fingerprint = fingerprint_reader(original.as_slice(), None, || Ok(())).unwrap();
        let observation = observe_launch_copy(
            &root,
            relative,
            fingerprint.size_bytes,
            &fingerprint.sha256,
            None,
        )
        .unwrap()
        .unwrap();
        observation.recheck_before_handoff().unwrap();

        #[cfg(windows)]
        {
            assert_eq!(
                fs::write(&path, replacement).unwrap_err().raw_os_error(),
                Some(32)
            );
            assert_eq!(fs::read(&path).unwrap(), original);
            drop(observation);
            fs::write(path, replacement).unwrap();
        }
        #[cfg(target_os = "linux")]
        {
            let file = fs::OpenOptions::new().write(true).open(&path).unwrap();
            let prior = file.metadata().unwrap().modified().unwrap();
            fs::write(&path, replacement).unwrap();
            file.set_times(fs::FileTimes::new().set_modified(prior))
                .unwrap();
            observation.recheck().unwrap();
            assert!(matches!(
                observation.recheck_for_launch(),
                Err(Error::LibraryChanged)
            ));
        }
    }

    #[test]
    fn observed_length_mismatch_is_returned_before_the_post_read_check() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let relative = Path::new("disc.chd");
        let path = root.join(relative);
        fs::write(&path, b"original").unwrap();

        let result = observe_copy(&root, relative, 8, None, |file| {
            fs::write(&path, b"short")?;
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes)?;
            assert_eq!(bytes, b"short");
            Ok(None::<()>)
        })
        .unwrap();

        assert_eq!(result, None);
    }

    #[test]
    fn verified_scratch_input_keeps_the_exact_observed_bytes() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let relative = Path::new("cartridge.zip");
        let path = root.join(relative);
        let original = b"verified archive content";
        let length = original.len() as u64;
        let sha = fingerprint_reader(original.as_slice(), Some(length), || Ok(()))
            .unwrap()
            .sha256;
        fs::write(&path, original).unwrap();

        let Some(VerifiedCopyInput::Seekable(mut snapshot)) =
            capture_verified_copy(&root, relative, length, &sha, 0, None, |file, _| {
                let mut prefix = [0; 3];
                file.read_exact(&mut prefix)?;
                Ok(&prefix == b"ver")
            })
            .unwrap()
        else {
            panic!("expected a private scratch input");
        };
        let mut changed = *original;
        changed[0] = b'!';
        fs::write(&path, changed).unwrap();
        snapshot.rewind().unwrap();
        let mut verified = Vec::new();
        snapshot.read_to_end(&mut verified).unwrap();
        assert_eq!(verified, original);
        assert!(
            capture_verified_copy(&root, relative, length, &sha, 0, None, |_, _| Ok(true))
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn verified_capture_treats_a_short_prefix_as_changed() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let relative = Path::new("cartridge.zip");
        let path = root.join(relative);
        fs::write(&path, b"original").unwrap();

        let capture = capture_verified_copy(&root, relative, 8, "", 8, None, |file, _| {
            fs::write(&path, b"a")?;
            file.read_exact(&mut [0; 6])?;
            Ok(true)
        })
        .unwrap();

        assert!(capture.is_none());
    }
}

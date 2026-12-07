mod display;

pub use display::display_path;

use crate::{Error, Result};
use std::{
    fs::{File, OpenOptions, TryLockError},
    io,
    path::{Path, PathBuf},
};

const SCAN_LOCK_SUFFIX: &str = "-scan-lock";
const SCHEMA_LOCK_SUFFIX: &str = "-schema-lock";
const RA_ACCOUNT_LOCK_SUFFIX: &str = "-ra-account-lock";
pub(crate) const SCAN_SCRATCH_PREFIX: &str = ".rabbitden-scan-";
const WORKSPACE_SIDECARS: [&str; 6] = [
    "-wal",
    "-shm",
    "-journal",
    SCAN_LOCK_SUFFIX,
    SCHEMA_LOCK_SUFFIX,
    RA_ACCOUNT_LOCK_SUFFIX,
];
pub(crate) type WorkspaceFiles = [PathBuf; WORKSPACE_SIDECARS.len() + 1];

pub(crate) fn verify_saved_root_path(path: &Path) -> Result<()> {
    let current = std::fs::canonicalize(path).map_err(|source| Error::ScanSource {
        path: path.into(),
        source,
    })?;
    if current == path {
        Ok(())
    } else {
        Err(Error::RootBindingChanged)
    }
}

pub(crate) fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

pub(crate) fn workspace_files(database: &Path) -> WorkspaceFiles {
    std::array::from_fn(|index| {
        if index == 0 {
            database.to_path_buf()
        } else {
            with_suffix(database, WORKSPACE_SIDECARS[index - 1])
        }
    })
}

#[cfg(unix)]
pub(crate) fn require_private_save_workspace(database: &Path) -> Result<()> {
    use std::os::unix::fs::MetadataExt;

    let private_directory = database.ancestors().skip(1).any(|directory| {
        std::fs::metadata(directory).is_ok_and(|metadata| metadata.mode() & 0o077 == 0)
    });
    // The database, WAL, shared memory, and rollback journal can hold workspace data.
    for path in &workspace_files(database)[..4] {
        let metadata = match std::fs::symlink_metadata(path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound && path != database => continue,
            Err(source) => {
                return Err(Error::Io {
                    path: path.clone(),
                    source,
                });
            }
        };
        if !metadata.is_file()
            || !(metadata.mode() & 0o077 == 0 || private_directory && metadata.nlink() == 1)
        {
            return Err(Error::InvalidSaveSnapshot(
                "Use an owner-only workspace to store save snapshots",
            ));
        }
    }
    Ok(())
}

#[cfg(not(unix))]
pub(crate) fn require_private_save_workspace(_: &Path) -> Result<()> {
    Ok(())
}

pub(crate) fn has_workspace_sidecar_suffix(path: &Path) -> bool {
    let Some(name) = path.file_name() else {
        return false;
    };
    let name = name.as_encoded_bytes();
    // Filesystem case rules can differ from the host, including a Windows
    // volume accessed from Linux and the default macOS volume.
    WORKSPACE_SIDECARS.iter().any(|suffix| {
        name.len() >= suffix.len()
            && name[name.len() - suffix.len()..].eq_ignore_ascii_case(suffix.as_bytes())
    })
}

pub(crate) struct WorkspaceLock(File);

impl Drop for WorkspaceLock {
    fn drop(&mut self) {
        // A child between fork and exec may still hold the same open descriptor.
        // Release ownership now rather than relying on the last close.
        let _ = self.0.unlock();
    }
}

pub(crate) fn try_claim_scan(database: &Path) -> Result<Option<WorkspaceLock>> {
    Ok(try_claim_file(&with_suffix(database, SCAN_LOCK_SUFFIX))?.map(WorkspaceLock))
}

pub(crate) fn try_claim_ra_account_selection(database: &Path) -> Result<WorkspaceLock> {
    try_claim_file(&with_suffix(database, RA_ACCOUNT_LOCK_SUFFIX))?
        .map(WorkspaceLock)
        .ok_or(Error::RaAccountSelectionBusy)
}

pub(crate) fn try_claim_file(path: &Path) -> Result<Option<File>> {
    let lock = open_workspace_lock(path).map_err(|source| Error::Io {
        path: path.into(),
        source,
    })?;
    match lock.try_lock() {
        Ok(()) => Ok(Some(lock)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(source)) => Err(Error::Io {
            path: path.into(),
            source,
        }),
    }
}

pub(crate) async fn claim_schema(database: &Path) -> Result<File> {
    // SQLx's SQLite migrator lock is a no-op. Serialize migration discovery and
    // application across processes without acquiring the scanner's long-lived lock.
    let path = with_suffix(database, SCHEMA_LOCK_SUFFIX);
    tokio::task::spawn_blocking(move || {
        let io_error = |source| Error::Io {
            path: path.clone(),
            source,
        };
        let lock = open_workspace_lock(&path).map_err(io_error)?;
        lock.lock().map_err(io_error)?;
        Ok(lock)
    })
    .await?
}

pub(crate) fn open_no_follow(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    open_checked(&mut options, path)
}

#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) fn hold_file_for_read(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;

    let mut options = OpenOptions::new();
    options.read(true).share_mode(FILE_SHARE_READ);
    open_checked(&mut options, path)
}

#[cfg(windows)]
pub(crate) fn open_scan_directory(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};

    let mut options = OpenOptions::new();
    options
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE);
    open_checked(&mut options, path)
}

#[cfg(windows)]
pub(crate) fn hold_existing_directory(path: &Path) -> io::Result<File> {
    let directory = open_scan_directory(path)?;
    if !directory.metadata()?.is_dir() {
        return Err(io::Error::other("Choose a regular directory"));
    }
    Ok(directory)
}

fn open_workspace_lock(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    let file = open_checked(&mut options, path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::other(
            "The workspace lock must be a regular file",
        ));
    }
    Ok(file)
}

fn open_checked(options: &mut OpenOptions, path: &Path) -> io::Result<File> {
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

#[cfg(all(test, unix))]
mod scan_lock_tests {
    use super::*;

    #[test]
    fn releases_scan_lock_even_with_an_inherited_descriptor() -> Result<()> {
        let temp = tempfile::tempdir().map_err(|source| Error::Io {
            path: std::env::temp_dir(),
            source,
        })?;
        let database = temp.path().join("library.sqlite3");
        let claim = try_claim_scan(&database)?.ok_or(Error::ScanInProgress)?;
        // Model the descriptor a child may retain between fork and exec.
        let inherited = claim.0.try_clone().map_err(|source| Error::Io {
            path: database.clone(),
            source,
        })?;
        assert!(try_claim_scan(&database)?.is_none());
        drop(claim);
        assert!(try_claim_scan(&database)?.is_some());
        drop(inherited);
        Ok(())
    }
}

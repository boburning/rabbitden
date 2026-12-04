use crate::{
    channel::WindowsChannelDirectory,
    paths::{hold_existing_directory, open_no_follow},
};
use rabbitden_windows_process::{
    STAGE_GUARD_FILE, create_stage_directory, hold_stage_for_cleanup, hold_stage_guard,
};
use std::{
    ffi::OsStr,
    fs::{self, File, TryLockError},
    io::{self, Read as _, Write as _},
    os::windows::fs::FileTypeExt as _,
    path::{Path, PathBuf},
};
use windows_namespace_request_sys::file_id::QueryFileIdInfo;

const ROOT: &str = "retroarch-sessions";
const PREFIX: &str = "session-";
const LEASE_EXTENSION: &str = "lease";
const STAGE_EXTENSION: &str = "stage";
const NONCE_LENGTH: usize = 16;
const RECOVERY_BUDGET: usize = 64;
const LEASE_HEADER: &[u8] = b"RAbbitDen RetroArch scratch lease v1\n";
type LeaseRecord = [u8; LEASE_HEADER.len() + 24];

pub(in crate::emulators::retroarch) struct SessionWorkspace {
    stage: PathBuf,
    stage_guard: Option<(File, File)>,
    lease: Option<SessionLease>,
    _root: File,
    _cache: WindowsChannelDirectory,
}

struct SessionLease {
    path: PathBuf,
    owner: File,
}

impl SessionWorkspace {
    pub(in crate::emulators::retroarch) fn new(cache: WindowsChannelDirectory) -> io::Result<Self> {
        let directory = cache.path.join(ROOT);
        fs::create_dir_all(&directory)?;
        let root = hold_existing_directory(&directory)?;
        reclaim(&directory, &root);

        // FILE_CREATE returns the handle for the same object it allocates. A
        // collision makes tempfile choose another name without touching it.
        let stage = tempfile::Builder::new()
            .prefix(PREFIX)
            .suffix(".stage")
            .rand_bytes(NONCE_LENGTH)
            .disable_cleanup(true)
            .make_in(&directory, |path| {
                create_stage_directory(&root, component(path)?)
            })?;
        let path = stage.path().to_owned();
        let (directory_guard, sentinel_guard) = stage.into_file();
        let identity = lease_record(&directory_guard);
        let mut workspace = Self {
            stage: path,
            stage_guard: Some((directory_guard, sentinel_guard)),
            lease: None,
            _root: root,
            _cache: cache,
        };
        if let Some(record) = identity? {
            workspace.lease = Some(SessionLease::publish(
                &directory,
                &workspace.stage,
                &record,
            )?);
        }
        Ok(workspace)
    }

    pub(in crate::emulators::retroarch) fn path(&self) -> &Path {
        &self.stage
    }

    pub(in crate::emulators::retroarch) fn close(mut self) -> io::Result<()> {
        self.clean()
    }

    fn clean(&mut self) -> io::Result<()> {
        if let Some((directory, sentinel)) = self.stage_guard.take() {
            // A failed removal retains the marker for the next recovery.
            remove_stage(&self.stage, directory, sentinel)?;
            if let Some(lease) = self.lease.take() {
                drop(lease.owner);
                remove_lease(&lease.path)?;
            }
        }
        Ok(())
    }
}

impl Drop for SessionWorkspace {
    fn drop(&mut self) {
        let _ = self.clean();
    }
}

impl SessionLease {
    fn publish(directory: &Path, stage: &Path, record: &LeaseRecord) -> io::Result<Self> {
        let mut candidate = tempfile::Builder::new()
            .prefix(".pending-")
            .tempfile_in(directory)?;
        candidate.as_file().try_lock().map_err(io::Error::from)?;
        candidate.as_file_mut().write_all(record)?;
        let path = stage.with_extension(LEASE_EXTENSION);
        let owner = candidate.persist_noclobber(&path)?;
        Ok(Self { path, owner })
    }
}

fn reclaim(directory: &Path, root: &File) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.take(RECOVERY_BUDGET).flatten() {
        let path = entry.path();
        if is_lease(&path) {
            let _ = reclaim_one(&path, root);
        }
    }
}

fn reclaim_one(path: &Path, root: &File) -> io::Result<()> {
    let mut owner = open_no_follow(path)?;
    let metadata = owner.metadata()?;
    let mut record = [0; LEASE_HEADER.len() + 24];
    if !metadata.is_file() || metadata.len() != record.len() as u64 {
        return Ok(());
    }
    match owner.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => return Ok(()),
        Err(TryLockError::Error(error)) => return Err(error),
    }
    owner.read_exact(&mut record)?;
    if !record.starts_with(LEASE_HEADER) || record[LEASE_HEADER.len() + 8..] == [0; 16] {
        return Ok(());
    }

    let stage = path.with_extension(STAGE_EXTENSION);
    match hold_stage_for_cleanup(root, component(&stage)?) {
        Ok(handle) => {
            if lease_record(&handle)?.as_ref() != Some(&record) {
                return Ok(());
            }
            match hold_stage_guard(&handle) {
                Ok(sentinel) => remove_stage(&stage, handle, sentinel)?,
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    remove_empty_stage(&stage, handle)?;
                }
                Err(error) => return Err(error),
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    drop(owner);
    remove_lease(path)
}

fn lease_record(directory: &File) -> io::Result<Option<LeaseRecord>> {
    let request = QueryFileIdInfo::new(directory.try_clone()?);
    let Ok(id) = request.perform() else {
        // Without a usable identity, the stage can be cleaned on normal
        // close, but a later process must not guess which directory to delete.
        return Ok(None);
    };
    let file_id = id.file_id();
    if file_id == [0; 16] {
        return Ok(None);
    }

    let mut record = [0; LEASE_HEADER.len() + 24];
    let (header, identity) = record.split_at_mut(LEASE_HEADER.len());
    header.copy_from_slice(LEASE_HEADER);
    identity[..8].copy_from_slice(&id.volume_serial_number().to_le_bytes());
    identity[8..].copy_from_slice(&file_id);
    Ok(Some(record))
}

fn is_lease(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == LEASE_EXTENSION)
        && path
            .file_stem()
            .and_then(|name| name.to_str())
            .and_then(|name| name.strip_prefix(PREFIX))
            .is_some_and(|nonce| {
                nonce.len() == NONCE_LENGTH
                    && nonce.bytes().all(|byte| byte.is_ascii_alphanumeric())
            })
}

fn remove_stage(path: &Path, directory: File, sentinel: File) -> io::Result<()> {
    // Keep the identified stage pinned while removing its contents. Once the
    // handle is closed, only remove an empty directory at its former path.
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        if entry.file_name() == STAGE_GUARD_FILE {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_dir() || kind.is_symlink_dir() {
            fs::remove_dir_all(entry.path())?;
        } else {
            fs::remove_file(entry.path())?;
        }
    }
    // Keep the stage nonempty until the last removal; Windows requires an
    // empty directory before replacing it with a reparse point.
    drop(sentinel);
    fs::remove_file(path.join(STAGE_GUARD_FILE))?;
    remove_empty_stage(path, directory)
}

fn remove_empty_stage(path: &Path, directory: File) -> io::Result<()> {
    drop(directory);
    match fs::remove_dir(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

fn component(path: &Path) -> io::Result<&OsStr> {
    path.file_name()
        .ok_or_else(|| io::Error::other("The Windows session path has no filename"))
}

fn remove_lease(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

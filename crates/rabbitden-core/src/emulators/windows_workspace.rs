#[cfg(target_arch = "x86_64")]
use crate::Channel;
use crate::{
    channel::WindowsChannelDirectory,
    paths::{hold_existing_directory, open_no_follow},
};
#[cfg(target_arch = "x86_64")]
use rabbitden_windows_process::{AppContainer, create_isolated_stage_directory};
use rabbitden_windows_process::{
    STAGE_GUARD_FILE, create_stage_directory, hold_stage_for_cleanup, hold_stage_guard,
};
#[cfg(target_arch = "x86_64")]
use sha2::{Digest as _, Sha256};
use std::{
    ffi::{OsStr, OsString},
    fs::{self, File, TryLockError},
    io::{self, Read as _, Write as _},
    os::windows::fs::FileTypeExt as _,
    path::{Path, PathBuf},
};
use windows_namespace_request_sys::file_id::QueryFileIdInfo;
#[cfg(target_arch = "x86_64")]
use windows_namespace_request_sys::final_path::QueryFinalPath;

const PREFIX: &str = "session-";
const LEASE_EXTENSION: &str = "lease";
const STAGE_EXTENSION: &str = "stage";
const NONCE_LENGTH: usize = 16;
const RECOVERY_BUDGET: usize = 64;
const LEASE_HEADER: &[u8] = b"RAbbitDen RetroArch scratch lease v1\n";
#[cfg(target_arch = "x86_64")]
const PPSSPP_LEASE_HEADER: &[u8; LEASE_HEADER.len()] = b"RAbbitDen PPSSPPWin scratch lease v1\n";
const PROFILE_CREATED: u8 = b'P';
type LeaseRecord = [u8; LEASE_HEADER.len() + 24];

#[derive(Clone, Copy)]
pub(super) enum WorkspaceKind {
    RetroArch,
    #[cfg(target_arch = "x86_64")]
    Ppsspp(Option<Channel>),
}

impl WorkspaceKind {
    fn root(self) -> &'static str {
        match self {
            Self::RetroArch => "retroarch-sessions",
            #[cfg(target_arch = "x86_64")]
            Self::Ppsspp(_) => "ppsspp-sessions",
        }
    }

    fn header(self) -> &'static [u8] {
        match self {
            Self::RetroArch => LEASE_HEADER,
            #[cfg(target_arch = "x86_64")]
            Self::Ppsspp(_) => PPSSPP_LEASE_HEADER,
        }
    }

    fn create_stage(self, parent: &File, name: &OsStr) -> io::Result<(File, File)> {
        match self {
            Self::RetroArch => create_stage_directory(parent, name),
            #[cfg(target_arch = "x86_64")]
            Self::Ppsspp(_) => create_isolated_stage_directory(parent, name),
        }
    }

    fn has_profile(self) -> bool {
        match self {
            Self::RetroArch => false,
            #[cfg(target_arch = "x86_64")]
            Self::Ppsspp(_) => true,
        }
    }

    fn profile_name(
        self,
        #[cfg_attr(not(target_arch = "x86_64"), allow(unused_variables))] stage: &Path,
        #[cfg_attr(not(target_arch = "x86_64"), allow(unused_variables))] record: &LeaseRecord,
    ) -> io::Result<Option<OsString>> {
        match self {
            Self::RetroArch => Ok(None),
            #[cfg(target_arch = "x86_64")]
            Self::Ppsspp(channel) => ppsspp_profile_name(channel, stage, record).map(Some),
        }
    }
}

pub(super) struct SessionWorkspace {
    stage: PathBuf,
    stage_guard: Option<(File, File)>,
    lease: Option<SessionLease>,
    recovery_warning: Option<io::Error>,
    _root: File,
    _cache: WindowsChannelDirectory,
}

struct SessionLease {
    path: PathBuf,
    owner: File,
    profile: Option<OsString>,
    profile_created: bool,
}

impl SessionWorkspace {
    /// Whether a crash or kill leaves this stage recoverable by the next
    /// session. Without a lease, an abandoned stage is never reclaimed.
    pub(super) fn has_recovery_lease(&self) -> bool {
        self.lease.is_some()
    }

    pub(super) fn new(cache: WindowsChannelDirectory, kind: WorkspaceKind) -> io::Result<Self> {
        let directory = cache.path.join(kind.root());
        fs::create_dir_all(&directory)?;
        let root = hold_existing_directory(&directory)?;
        let recovery_warning = reclaim(&directory, &root, kind);

        // FILE_CREATE returns the handle for the same object it allocates. A
        // collision makes tempfile choose another name without touching it.
        let stage = tempfile::Builder::new()
            .prefix(PREFIX)
            .suffix(".stage")
            .rand_bytes(NONCE_LENGTH)
            .disable_cleanup(true)
            .make_in(&directory, |path| {
                kind.create_stage(&root, component(path)?)
            })?;
        let path = stage.path().to_owned();
        let (directory_guard, sentinel_guard) = stage.into_file();
        let identity = lease_record(&directory_guard, kind);
        let mut workspace = Self {
            stage: path,
            stage_guard: Some((directory_guard, sentinel_guard)),
            lease: None,
            recovery_warning,
            _root: root,
            _cache: cache,
        };
        if let Some(record) = identity? {
            workspace.lease = Some(SessionLease::publish(
                &directory,
                &workspace.stage,
                &record,
                kind,
            )?);
        }
        if kind.has_profile() && workspace.lease.is_none() {
            return Err(io::Error::other(
                "Windows could not identify the private PPSSPP directory",
            ));
        }
        Ok(workspace)
    }

    pub(super) fn path(&self) -> &Path {
        &self.stage
    }

    pub(super) fn close(mut self) -> io::Result<()> {
        self.clean()?;
        self.recovery_warning.take().map_or(Ok(()), Err)
    }

    #[cfg(target_arch = "x86_64")]
    pub(super) fn retain_retroarch_file(mut self, retained: File) -> io::Result<Option<io::Error>> {
        let (directory, sentinel) = self
            .stage_guard
            .take()
            .ok_or_else(|| io::Error::other("The private session is no longer open"))?;
        // Windows can resolve the requested name with a different stored casing.
        let stored_path = PathBuf::from(
            QueryFinalPath::new(retained.try_clone()?)
                .perform()
                .map_err(io::Error::other)?
                .to_os_string(),
        );

        let lease_warning = if let Some(lease) = self.lease.take() {
            // Invalidate the record while it is locked. Reclaim ignores the
            // empty lease even if a reader prevents us from removing it.
            lease.owner.set_len(0)?;
            lease.owner.sync_all()?;
            drop(lease.owner);
            remove_lease(&lease.path).err()
        } else {
            None
        };

        let contents_warning =
            remove_stage_contents(&self.stage, Some(component(&stored_path)?)).err();
        drop(sentinel);
        let sentinel_warning = fs::remove_file(self.stage.join(STAGE_GUARD_FILE)).err();
        drop((retained, directory));
        Ok(lease_warning.or(contents_warning).or(sentinel_warning))
    }

    #[cfg(target_arch = "x86_64")]
    pub(super) fn initialize_ppsspp_profile(&mut self) -> io::Result<()> {
        let (directory, _) = self
            .stage_guard
            .as_ref()
            .ok_or_else(|| io::Error::other("The PPSSPP stage is no longer open"))?;
        let lease = self
            .lease
            .as_mut()
            .ok_or_else(|| io::Error::other("The PPSSPP stage needs a recovery lease"))?;
        let name = lease.profile.as_deref().ok_or_else(missing_profile)?;
        let profile = AppContainer::create(name)?;
        // A recovery process needs positive evidence that Windows registered the
        // profile for this session. A name or a setup intent cannot prove that.
        lease.profile_created = true;
        lease.owner.write_all(&[PROFILE_CREATED])?;
        lease.owner.sync_all()?;
        profile.allow_private_stage(directory)
    }

    #[cfg(target_arch = "x86_64")]
    pub(super) fn ppsspp_profile(&self) -> io::Result<AppContainer> {
        let name = self
            .lease
            .as_ref()
            .and_then(|lease| lease.profile.as_deref())
            .ok_or_else(missing_profile)?;
        AppContainer::open(name)
    }

    fn clean(&mut self) -> io::Result<()> {
        if let Some((directory, sentinel)) = self.stage_guard.take() {
            // Removing the profile first leaves the pinned stage available to
            // verify ownership again if cleanup fails or gets interrupted.
            if let Some(lease) = &self.lease {
                settle_profile(lease.profile.as_deref(), lease.profile_created)?;
            }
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
    fn publish(
        directory: &Path,
        stage: &Path,
        record: &LeaseRecord,
        kind: WorkspaceKind,
    ) -> io::Result<Self> {
        let profile = kind.profile_name(stage, record)?;
        let mut candidate = tempfile::Builder::new()
            .prefix(".pending-")
            .tempfile_in(directory)?;
        candidate.as_file().try_lock().map_err(io::Error::from)?;
        candidate.as_file_mut().write_all(record)?;
        if profile.is_some() {
            candidate.as_file().sync_all()?;
        }
        let path = stage.with_extension(LEASE_EXTENSION);
        let owner = candidate.persist_noclobber(&path)?;
        Ok(Self {
            path,
            owner,
            profile,
            profile_created: false,
        })
    }
}

fn reclaim(directory: &Path, root: &File, kind: WorkspaceKind) -> Option<io::Error> {
    let entries = fs::read_dir(directory).ok()?;
    let mut warning = None;
    for entry in entries.take(RECOVERY_BUDGET).flatten() {
        let path = entry.path();
        if is_lease(&path)
            && let Err(error) = reclaim_one(&path, root, kind)
            && kind.has_profile()
            && warning.is_none()
        {
            warning = Some(error);
        }
    }
    warning
}

fn reclaim_one(path: &Path, root: &File, kind: WorkspaceKind) -> io::Result<()> {
    let mut owner = open_no_follow(path)?;
    match owner.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => return Ok(()),
        Err(TryLockError::Error(error)) => return Err(error),
    }
    let metadata = owner.metadata()?;
    let mut record = [0; LEASE_HEADER.len() + 24];
    let length = metadata.len();
    let profile_created = kind.has_profile() && length == record.len() as u64 + 1;
    if !metadata.is_file() || (!profile_created && length != record.len() as u64) {
        return Ok(());
    }
    owner.read_exact(&mut record)?;
    if !record.starts_with(kind.header()) || record[LEASE_HEADER.len() + 8..] == [0; 16] {
        return Ok(());
    }

    if profile_created {
        let mut marker = [0];
        owner.read_exact(&mut marker)?;
        if marker != [PROFILE_CREATED] {
            return Ok(());
        }
    }

    let stage = path.with_extension(STAGE_EXTENSION);
    match hold_stage_for_cleanup(root, component(&stage)?) {
        Ok(handle) => {
            if lease_record(&handle, kind)?.as_ref() != Some(&record) {
                return Ok(());
            }
            let profile = kind.profile_name(&stage, &record)?;
            settle_profile(profile.as_deref(), profile_created)?;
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

fn lease_record(directory: &File, kind: WorkspaceKind) -> io::Result<Option<LeaseRecord>> {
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
    header.copy_from_slice(kind.header());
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
    remove_stage_contents(path, None)?;
    // Keep the stage nonempty until the last removal; Windows requires an
    // empty directory before replacing it with a reparse point.
    drop(sentinel);
    fs::remove_file(path.join(STAGE_GUARD_FILE))?;
    remove_empty_stage(path, directory)
}

fn remove_stage_contents(path: &Path, retained: Option<&OsStr>) -> io::Result<()> {
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let name = entry.file_name();
        if name == STAGE_GUARD_FILE || retained.is_some_and(|retained| name == retained) {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_dir() || kind.is_symlink_dir() {
            fs::remove_dir_all(entry.path())?;
        } else {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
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

#[cfg(target_arch = "x86_64")]
fn ppsspp_profile_name(
    channel: Option<Channel>,
    stage: &Path,
    record: &LeaseRecord,
) -> io::Result<OsString> {
    let nonce = stage
        .file_stem()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_prefix(PREFIX))
        .filter(|nonce| {
            nonce.len() == NONCE_LENGTH && nonce.bytes().all(|byte| byte.is_ascii_alphanumeric())
        })
        .ok_or_else(missing_profile)?;
    let mut fingerprint = Sha256::new();
    fingerprint.update(record);
    fingerprint.update(nonce.as_bytes());
    let suffix = hex::encode(&fingerprint.finalize()[..20]);
    let scope = channel.map_or("explicit", Channel::name);
    Ok(format!("raden.ppsspp.{scope}.{suffix}").into())
}

#[cfg(target_arch = "x86_64")]
fn missing_profile() -> io::Error {
    io::Error::other("The PPSSPP stage has no reserved Windows profile")
}

fn settle_profile(profile: Option<&OsStr>, profile_created: bool) -> io::Result<()> {
    #[cfg(target_arch = "x86_64")]
    if let Some(name) = profile {
        if profile_created {
            return AppContainer::remove(name);
        }
        if AppContainer::profile_exists(name)? {
            return Err(io::Error::other(
                "Windows still has a PPSSPP profile whose owner could not be confirmed",
            ));
        }
    }
    #[cfg(not(target_arch = "x86_64"))]
    let _ = (profile, profile_created);
    Ok(())
}

fn remove_lease(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

#[cfg(all(test, target_arch = "x86_64"))]
mod tests {
    use super::*;
    use std::{fs::OpenOptions, os::windows::fs::OpenOptionsExt as _};
    use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};

    #[test]
    fn retained_retroarch_file_survives_the_next_session_cleanup() {
        let workspace = tempfile::tempdir().unwrap();
        let database = fs::canonicalize(workspace.path())
            .unwrap()
            .join("library.sqlite3");
        let cache = || crate::channel::hold_retroarch_cache(None, &database).unwrap();
        let stage_cache = cache();
        let cache_path = stage_cache.path.clone();
        let previous = SessionWorkspace::new(stage_cache, WorkspaceKind::RetroArch).unwrap();
        let stage = previous.path().to_owned();
        let stored_name = "Cartridge.state.auto";
        let file = stage.join(stored_name);
        fs::write(&file, b"verified checkpoint").unwrap();
        fs::write(stage.join("retroarch.cfg"), b"private configuration").unwrap();

        let retained =
            crate::paths::hold_file_for_read(&stage.join("cartridge.state.auto")).unwrap();
        assert!(fs::write(&file, b"replacement content").is_err());
        assert!(fs::rename(&file, stage.join("replacement.state.auto")).is_err());

        let lease = &previous.lease.as_ref().unwrap().path;
        let blocking_reader = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .open(lease)
            .unwrap();
        assert!(blocking_reader.metadata().unwrap().len() > 0);
        assert!(previous.retain_retroarch_file(retained).unwrap().is_some());
        assert_eq!(blocking_reader.metadata().unwrap().len(), 0);
        drop(blocking_reader);

        let next = SessionWorkspace::new(cache(), WorkspaceKind::RetroArch).unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"verified checkpoint");
        assert_eq!(
            fs::read_dir(&stage)
                .unwrap()
                .map(|entry| entry.unwrap().file_name())
                .collect::<Vec<_>>(),
            [OsString::from(stored_name)]
        );
        next.close().unwrap();
        fs::remove_dir_all(cache_path).unwrap();
    }

    #[test]
    fn recovers_only_a_proven_profile_and_its_owned_stage() {
        let cache = tempfile::tempdir().unwrap();
        let copied_cache = tempfile::tempdir().unwrap();
        let root = hold_existing_directory(cache.path()).unwrap();
        let copied_root = hold_existing_directory(copied_cache.path()).unwrap();
        let kind = WorkspaceKind::Ppsspp(Some(Channel::Preview));
        let staged = tempfile::Builder::new()
            .prefix(PREFIX)
            .suffix(".stage")
            .rand_bytes(NONCE_LENGTH)
            .disable_cleanup(true)
            .make_in(cache.path(), |path| {
                kind.create_stage(&root, component(path)?)
            })
            .unwrap();
        let stage = staged.path().to_owned();
        let (owned_directory, guard) = staged.into_file();
        let record = lease_record(&owned_directory, kind).unwrap().unwrap();
        let lease = SessionLease::publish(cache.path(), &stage, &record, kind).unwrap();
        let name = lease.profile.clone().unwrap();
        drop(AppContainer::create(&name).unwrap());
        let profile = TestProfile(name);
        drop((lease.owner, owned_directory, guard));

        // Recovery cannot distinguish an unrecorded registration from a
        // preexisting profile. Keep both the profile and the lease in that case.
        assert!(reclaim_one(&lease.path, &root, kind).is_err());
        assert!(AppContainer::profile_exists(&profile.0).unwrap());
        assert!(stage.is_dir());
        OpenOptions::new()
            .append(true)
            .open(&lease.path)
            .unwrap()
            .write_all(&[PROFILE_CREATED])
            .unwrap();

        let copied_lease = copied_cache.path().join(lease.path.file_name().unwrap());
        fs::copy(&lease.path, &copied_lease).unwrap();
        reclaim_one(&copied_lease, &copied_root, kind).unwrap();
        assert!(AppContainer::profile_exists(&profile.0).unwrap());
        assert!(stage.is_dir());

        reclaim_one(&lease.path, &root, kind).unwrap();
        assert!(!stage.exists());
        assert!(!lease.path.exists());
        assert!(!AppContainer::profile_exists(&profile.0).unwrap());
    }

    struct TestProfile(OsString);

    impl Drop for TestProfile {
        fn drop(&mut self) {
            let _ = AppContainer::remove(&self.0);
        }
    }
}

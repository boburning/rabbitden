use crate::{Channel, Result};
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RetroArchRecoveryKind {
    CartridgeSave,
    Checkpoint,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RetroArchRecoveryFile {
    pub path: String,
    pub saved_sha256: String,
    pub size_bytes: u32,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RetroArchRecoveryFiles {
    pub files: Vec<RetroArchRecoveryFile>,
    pub truncated: bool,
    pub changed: u32,
    pub unreadable: u32,
}

/// Read retained recovery files for one exact library copy and source fingerprint.
pub async fn read_retroarch_recovery_files(
    channel: Channel,
    copy_id: String,
    source_sha256: String,
    kind: RetroArchRecoveryKind,
) -> Result<RetroArchRecoveryFiles> {
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    {
        tokio::task::spawn_blocking(move || native::read(channel, &copy_id, &source_sha256, kind))
            .await?
    }
    #[cfg(not(all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    {
        let _ = (channel, copy_id, source_sha256, kind);
        Ok(RetroArchRecoveryFiles::default())
    }
}

/// Verify and export a retained save or checkpoint without removing it from recovery.
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub async fn export_retroarch_recovery_file(
    channel: Channel,
    copy_id: String,
    source_sha256: String,
    kind: RetroArchRecoveryKind,
    selected: std::path::PathBuf,
    destination: std::path::PathBuf,
) -> Result<crate::SaveFileExport> {
    tokio::task::spawn_blocking(move || {
        native::export(
            channel,
            &copy_id,
            &source_sha256,
            kind,
            &selected,
            &destination,
        )
    })
    .await?
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
use linux as native;
#[cfg(all(windows, target_arch = "x86_64"))]
use windows as native;

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
mod reader;

#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) use windows::retain;

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod linux;
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub(crate) use linux::retain;

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
fn recovery_scope(copy_id: &str, source_sha256: &str, kind: RetroArchRecoveryKind) -> String {
    use sha2::{Digest, Sha256};

    let mut digest = Sha256::new();
    digest.update(copy_id.as_bytes());
    digest.update([0]);
    digest.update(source_sha256.as_bytes());
    let prefix = match kind {
        RetroArchRecoveryKind::Checkpoint => "retroarch-checkpoint-recovery",
        RetroArchRecoveryKind::CartridgeSave => "retroarch-recovery",
    };
    format!("{prefix}-{}", hex::encode(digest.finalize()))
}

#[cfg(all(windows, target_arch = "x86_64"))]
mod windows {
    use super::*;
    use crate::{
        Error,
        backup::file_error,
        channel::WindowsChannelDirectory,
        fingerprint::{LocalFingerprint, fingerprint_copy, fingerprint_reader},
        paths::workspace_files,
        store::{SaveFileExport, export_verified_recovery_save},
    };
    use rabbitden_windows_process::hold_recovery_directory;
    use std::{
        ffi::OsStr,
        fs::File,
        io,
        path::{Path, PathBuf},
    };

    const NONCE_LENGTH: usize = 8;
    const FILE_PREFIX: &str = "retroarch-save-";

    impl RetroArchRecoveryKind {
        fn suffix(self) -> &'static str {
            match self {
                Self::CartridgeSave => ".srm",
                Self::Checkpoint => ".state.auto",
            }
        }
    }

    struct RecoveryFolder {
        path: PathBuf,
        _guard: (File, File),
    }

    pub(super) fn read(
        channel: Channel,
        copy_id: &str,
        source_sha256: &str,
        kind: RetroArchRecoveryKind,
    ) -> Result<RetroArchRecoveryFiles> {
        let Some(cache) = channel.open_local_cache()? else {
            return Ok(RetroArchRecoveryFiles::default());
        };
        let Some(folder) = recovery_folder(&cache, copy_id, source_sha256, kind, false)? else {
            return Ok(RetroArchRecoveryFiles::default());
        };
        reader::read(&folder.path, &folder.path, |name| {
            recovery_checksum(name, kind)
        })
    }

    pub(super) fn export(
        channel: Channel,
        copy_id: &str,
        source_sha256: &str,
        kind: RetroArchRecoveryKind,
        selected: &Path,
        destination: &Path,
    ) -> Result<SaveFileExport> {
        let invalid_selection = || {
            Error::InvalidSaveSnapshot(match kind {
                RetroArchRecoveryKind::CartridgeSave => {
                    "Choose a retained cartridge save for this copy"
                }
                RetroArchRecoveryKind::Checkpoint => "Choose a retained checkpoint for this copy",
            })
        };
        let name = selected
            .file_name()
            .and_then(OsStr::to_str)
            .ok_or_else(invalid_selection)?;
        let checksum = recovery_checksum(name, kind).ok_or_else(invalid_selection)?;
        let cache = channel.open_local_cache()?.ok_or_else(invalid_selection)?;
        let folder = recovery_folder(&cache, copy_id, source_sha256, kind, false)?
            .ok_or_else(invalid_selection)?;
        let source = folder.path.join(name);
        if source != selected {
            return Err(invalid_selection());
        }
        let reserved = workspace_files(&channel.checked_database_path()?);
        export_verified_recovery_save(&source, &reserved, checksum, destination)
    }

    pub(crate) async fn retain(
        channel: Option<Channel>,
        database: &Path,
        copy_id: String,
        source_sha256: String,
        content: Vec<u8>,
        fingerprint: LocalFingerprint,
        kind: RetroArchRecoveryKind,
    ) -> Result<String> {
        let database = database.to_owned();
        tokio::task::spawn_blocking(move || {
            let cache = crate::channel::hold_retroarch_cache(channel, &database)?;
            let folder = recovery_folder(&cache, &copy_id, &source_sha256, kind, true)?
                .ok_or(Error::DataDirectoryUnavailable)?;
            let mut output = tempfile::Builder::new()
                .prefix(".recovery-")
                .rand_bytes(NONCE_LENGTH)
                .tempfile_in(&folder.path)
                .map_err(|error| file_error(&folder.path, error))?;
            let pending = output.path().to_owned();
            let nonce = pending
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| name.strip_prefix(".recovery-"))
                .ok_or_else(|| Error::UnsupportedPath(pending.clone()))?;
            let destination = folder.path.join(format!(
                "{FILE_PREFIX}{}-{nonce}{}",
                fingerprint.sha256,
                kind.suffix()
            ));
            let name = destination
                .to_str()
                .ok_or_else(|| Error::UnsupportedPath(destination.clone()))?
                .to_owned();
            fingerprint_copy(
                content.as_slice(),
                output.as_file_mut(),
                fingerprint.size_bytes,
                || Ok(()),
            )
            .map_err(|error| file_error(&pending, io::Error::other(error)))?;
            output
                .as_file()
                .sync_all()
                .map_err(|error| file_error(&pending, error))?;
            let verified = fingerprint_reader(
                output
                    .reopen()
                    .map_err(|error| file_error(&pending, error))?,
                Some(fingerprint.size_bytes),
                || Ok(()),
            )
            .map_err(|error| file_error(&pending, io::Error::other(error)))?;
            if verified.sha256 != fingerprint.sha256 {
                return Err(Error::InvalidSaveSnapshot(
                    "The recovery copy does not match the observed save",
                ));
            }
            output
                .persist_noclobber(&destination)
                .map_err(|error| file_error(&destination, error.error))?;
            Ok(name)
        })
        .await?
    }

    fn recovery_folder(
        cache: &WindowsChannelDirectory,
        copy_id: &str,
        source_sha256: &str,
        kind: RetroArchRecoveryKind,
        create: bool,
    ) -> Result<Option<RecoveryFolder>> {
        let name = recovery_scope(copy_id, source_sha256, kind);
        let path = cache.path.join(&name);
        let guard = hold_recovery_directory(cache.directory(), OsStr::new(&name), create)
            .map_err(|error| file_error(&path, error))?;
        Ok(guard.map(|guard| RecoveryFolder {
            path,
            _guard: guard,
        }))
    }

    fn recovery_checksum(name: &str, kind: RetroArchRecoveryKind) -> Option<&str> {
        let (checksum, nonce) = name
            .strip_prefix(FILE_PREFIX)?
            .strip_suffix(kind.suffix())?
            .split_once('-')?;
        (checksum.len() == 64
            && checksum.bytes().all(|byte| byte.is_ascii_hexdigit())
            && nonce.len() == NONCE_LENGTH
            && nonce.bytes().all(|byte| byte.is_ascii_alphanumeric()))
        .then_some(checksum)
    }
}

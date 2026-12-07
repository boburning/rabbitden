use crate::{LibraryLocation, Result};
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checkpoint_record_sha256: Option<String>,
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
    location: LibraryLocation,
    copy_id: String,
    source_sha256: String,
    kind: RetroArchRecoveryKind,
) -> Result<RetroArchRecoveryFiles> {
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    {
        tokio::task::spawn_blocking(move || {
            native::read(&resolve_location(location)?, &copy_id, &source_sha256, kind)
        })
        .await?
    }
    #[cfg(not(all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    {
        let _ = (location, copy_id, source_sha256, kind);
        Ok(RetroArchRecoveryFiles::default())
    }
}

/// Verify and export a retained save or checkpoint without removing it from recovery.
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub async fn export_retroarch_recovery_file(
    location: LibraryLocation,
    copy_id: String,
    source_sha256: String,
    kind: RetroArchRecoveryKind,
    selected: std::path::PathBuf,
    destination: std::path::PathBuf,
) -> Result<crate::SaveFileExport> {
    tokio::task::spawn_blocking(move || {
        native::export(
            &resolve_location(location)?,
            &copy_id,
            &source_sha256,
            kind,
            &selected,
            &destination,
        )
    })
    .await?
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub(crate) async fn read_reviewed_checkpoint(
    location: LibraryLocation,
    copy_id: String,
    source_sha256: String,
    selected: std::path::PathBuf,
    record_sha256: String,
) -> Result<(CheckpointRecoveryRecord, crate::store::SaveBytes)> {
    tokio::task::spawn_blocking(move || {
        native::restore(
            &resolve_location(location)?,
            &copy_id,
            &source_sha256,
            &selected,
            &record_sha256,
        )
    })
    .await?
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
fn resolve_location(location: LibraryLocation) -> Result<LibraryLocation> {
    match location {
        LibraryLocation::Explicit(path) => std::fs::canonicalize(&path)
            .map(LibraryLocation::Explicit)
            .map_err(|error| crate::backup::file_error(&path, error)),
        LibraryLocation::Channel(_) => Ok(location),
    }
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
fn workspace_files(location: &LibraryLocation) -> Result<[std::path::PathBuf; 6]> {
    Ok(match location {
        LibraryLocation::Channel(channel) => {
            crate::paths::workspace_files(&channel.checked_database_path()?)
        }
        LibraryLocation::Explicit(database) => crate::paths::workspace_files(database),
    })
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
use linux as native;
#[cfg(all(windows, target_arch = "x86_64"))]
use windows as native;

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
mod reader;

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
mod checkpoint;

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub(crate) use checkpoint::{CheckpointRecoveryRecord, CheckpointWorkspace, workspace_binding};

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
fn current_workspace_binding(location: &LibraryLocation) -> Result<String> {
    let (database, channel) = match location {
        LibraryLocation::Channel(channel) => (channel.checked_database_path()?, Some(*channel)),
        LibraryLocation::Explicit(database) => (database.clone(), None),
    };
    let canonical = std::fs::canonicalize(&database)
        .map_err(|error| crate::backup::file_error(&database, error))?;
    Ok(workspace_binding(&canonical, channel))
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
fn add_checkpoint_records(
    files: &mut RetroArchRecoveryFiles,
    directory: &std::path::Path,
    location: &LibraryLocation,
    copy_id: &str,
    source_sha256: &str,
) {
    let Ok(binding) = current_workspace_binding(location) else {
        return;
    };
    for file in &mut files.files {
        if let Some(name) = std::path::Path::new(&file.path).file_name() {
            file.checkpoint_record_sha256 = checkpoint::read(
                &directory.join(name),
                CheckpointWorkspace {
                    binding: &binding,
                    copy_id,
                    source_sha256,
                },
                &file.saved_sha256,
                u64::from(file.size_bytes),
            )
            .ok()
            .map(|(_, record_sha256)| record_sha256);
        }
    }
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
fn read_checkpoint_and_payload(
    source: &std::path::Path,
    location: &LibraryLocation,
    copy_id: &str,
    source_sha256: &str,
    saved_sha256: &str,
    record_sha256: &str,
) -> Result<(CheckpointRecoveryRecord, crate::store::SaveBytes)> {
    use crate::store::capture_verified_recovery_file;

    let (save, _) =
        capture_verified_recovery_file(source, &workspace_files(location)?, saved_sha256, || {
            reader::open_file(source)
        })?;
    let (record, observed_sha256) = checkpoint::read(
        source,
        CheckpointWorkspace {
            binding: &current_workspace_binding(location)?,
            copy_id,
            source_sha256,
        },
        saved_sha256,
        save.fingerprint.size_bytes,
    )?;
    if observed_sha256 != record_sha256 {
        return Err(checkpoint::record_error());
    }
    Ok((record, save))
}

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
        Channel, Error,
        backup::file_error,
        channel::{WindowsChannelDirectory, open_retroarch_cache},
        fingerprint::{LocalFingerprint, fingerprint_copy, fingerprint_reader},
        store::{SaveBytes, SaveFileExport, export_verified_recovery_save},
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
        location: &LibraryLocation,
        copy_id: &str,
        source_sha256: &str,
        kind: RetroArchRecoveryKind,
    ) -> Result<RetroArchRecoveryFiles> {
        let Some(cache) = open_retroarch_cache(location)? else {
            return Ok(RetroArchRecoveryFiles::default());
        };
        let Some(folder) = recovery_folder(&cache, copy_id, source_sha256, kind, false)? else {
            return Ok(RetroArchRecoveryFiles::default());
        };
        let mut files = reader::read(&folder.path, &folder.path, |name| {
            recovery_checksum(name, kind)
        })?;
        if matches!(kind, RetroArchRecoveryKind::Checkpoint) {
            add_checkpoint_records(&mut files, &folder.path, location, copy_id, source_sha256);
        }
        Ok(files)
    }

    fn read_selection(
        location: &LibraryLocation,
        copy_id: &str,
        source_sha256: &str,
        kind: RetroArchRecoveryKind,
        selected: &Path,
    ) -> Result<(WindowsChannelDirectory, RecoveryFolder, PathBuf, String)> {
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
        let cache = open_retroarch_cache(location)?.ok_or_else(invalid_selection)?;
        let folder = recovery_folder(&cache, copy_id, source_sha256, kind, false)?
            .ok_or_else(invalid_selection)?;
        let source = folder.path.join(name);
        let plain = source.to_str().map(crate::display_path);
        if source != selected && !plain.is_some_and(|path| Path::new(&*path) == selected) {
            return Err(invalid_selection());
        }
        Ok((cache, folder, source, checksum.into()))
    }

    pub(super) fn export(
        location: &LibraryLocation,
        copy_id: &str,
        source_sha256: &str,
        kind: RetroArchRecoveryKind,
        selected: &Path,
        destination: &Path,
    ) -> Result<SaveFileExport> {
        let (_cache, _folder, source, checksum) =
            read_selection(location, copy_id, source_sha256, kind, selected)?;
        export_verified_recovery_save(&source, &workspace_files(location)?, &checksum, destination)
    }

    pub(super) fn restore(
        location: &LibraryLocation,
        copy_id: &str,
        source_sha256: &str,
        selected: &Path,
        record_sha256: &str,
    ) -> Result<(CheckpointRecoveryRecord, SaveBytes)> {
        let (_cache, _folder, source, checksum) = read_selection(
            location,
            copy_id,
            source_sha256,
            RetroArchRecoveryKind::Checkpoint,
            selected,
        )?;
        read_checkpoint_and_payload(
            &source,
            location,
            copy_id,
            source_sha256,
            &checksum,
            record_sha256,
        )
    }

    pub(crate) async fn retain(
        channel: Option<Channel>,
        database: &Path,
        copy_id: String,
        source_sha256: String,
        content: Vec<u8>,
        fingerprint: LocalFingerprint,
        record: Option<CheckpointRecoveryRecord>,
    ) -> Result<String> {
        let database = database.to_owned();
        tokio::task::spawn_blocking(move || {
            let kind = if record.is_some() {
                RetroArchRecoveryKind::Checkpoint
            } else {
                RetroArchRecoveryKind::CartridgeSave
            };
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
            let record = record
                .as_ref()
                .and_then(|record| checkpoint::encode(record).ok());
            let identity = record
                .as_ref()
                .map_or(nonce, |record| record.sha256.as_str());
            let destination = folder.path.join(format!(
                "{FILE_PREFIX}{}-{identity}{}",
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
            if let Some(record) = record {
                // Preserve the independent export path if the context cannot be kept.
                let _ = checkpoint::publish(&destination, &record, || Ok(()));
            }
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
        let (checksum, identity) = name
            .strip_prefix(FILE_PREFIX)?
            .strip_suffix(kind.suffix())?
            .split_once('-')?;
        let nonce = identity.len() == NONCE_LENGTH
            && identity.bytes().all(|byte| byte.is_ascii_alphanumeric());
        let checkpoint = matches!(kind, RetroArchRecoveryKind::Checkpoint)
            && checkpoint::is_record_sha256(identity);
        (checksum.len() == 64
            && checksum.bytes().all(|byte| byte.is_ascii_hexdigit())
            && (nonce || checkpoint))
            .then_some(checksum)
    }
}

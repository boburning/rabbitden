use crate::{Channel, Result};
use serde::Serialize;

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
}

/// Read retained recovery files for one exact library copy and source fingerprint.
pub async fn read_retroarch_recovery_files(
    channel: Channel,
    copy_id: String,
    source_sha256: String,
) -> Result<RetroArchRecoveryFiles> {
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        tokio::task::spawn_blocking(move || windows::read(channel, &copy_id, &source_sha256))
            .await?
    }
    #[cfg(not(all(windows, target_arch = "x86_64")))]
    {
        let _ = (channel, copy_id, source_sha256);
        Ok(RetroArchRecoveryFiles::default())
    }
}

#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) use windows::retain;

#[cfg(all(windows, target_arch = "x86_64"))]
mod windows {
    use super::*;
    use crate::{
        Error,
        backup::file_error,
        fingerprint::{LocalFingerprint, fingerprint_copy, fingerprint_reader},
        paths::open_no_follow,
    };
    use sha2::{Digest, Sha256};
    use std::{fs, io, time::SystemTime};

    const SCAN_LIMIT: usize = 512;
    const RESULT_LIMIT: usize = 16;
    const NONCE_LENGTH: usize = 8;

    pub(super) fn read(
        channel: Channel,
        copy_id: &str,
        source_sha256: &str,
    ) -> Result<RetroArchRecoveryFiles> {
        let Some(cache) = channel.open_local_cache()? else {
            return Ok(RetroArchRecoveryFiles::default());
        };
        let prefix = recovery_prefix(copy_id, source_sha256);
        let mut entries =
            fs::read_dir(&cache.path).map_err(|error| file_error(&cache.path, error))?;
        let mut files: Vec<(Option<SystemTime>, RetroArchRecoveryFile)> = Vec::new();
        for entry in entries.by_ref().take(SCAN_LIMIT) {
            let entry = entry.map_err(|error| file_error(&cache.path, error))?;
            let name = entry.file_name();
            let Some(checksum) = name
                .to_str()
                .and_then(|name| recovery_checksum(name, &prefix))
            else {
                continue;
            };
            let path = entry.path();
            if !entry
                .file_type()
                .map_err(|error| file_error(&path, error))?
                .is_file()
            {
                continue;
            }
            let file = match open_no_follow(&path) {
                Ok(file) => file,
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => return Err(file_error(&path, error)),
            };
            let metadata = file.metadata().map_err(|error| file_error(&path, error))?;
            if !metadata.is_file() || metadata.len() == 0 {
                continue;
            }
            let Ok(size_bytes) = u32::try_from(metadata.len()) else {
                continue;
            };
            let Some(path) = path.to_str() else { continue };
            files.push((
                metadata.modified().ok(),
                RetroArchRecoveryFile {
                    path: path.into(),
                    saved_sha256: checksum.into(),
                    size_bytes,
                },
            ));
        }
        let truncated = entries.next().is_some() || files.len() > RESULT_LIMIT;
        files.sort_unstable_by(|(first_at, first), (second_at, second)| {
            second_at
                .cmp(first_at)
                .then_with(|| first.path.cmp(&second.path))
        });
        Ok(RetroArchRecoveryFiles {
            files: files
                .into_iter()
                .take(RESULT_LIMIT)
                .map(|(_, file)| file)
                .collect(),
            truncated,
        })
    }

    pub(crate) async fn retain(
        channel: Channel,
        copy_id: String,
        source_sha256: String,
        content: Vec<u8>,
        fingerprint: LocalFingerprint,
    ) -> Result<String> {
        tokio::task::spawn_blocking(move || {
            let cache = channel.hold_local_cache()?;
            let mut output = tempfile::Builder::new()
                .prefix(".retroarch-save-")
                .rand_bytes(NONCE_LENGTH)
                .tempfile_in(&cache.path)
                .map_err(|error| file_error(&cache.path, error))?;
            let pending = output.path().to_owned();
            let nonce = pending
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| name.strip_prefix(".retroarch-save-"))
                .ok_or_else(|| Error::UnsupportedPath(pending.clone()))?;
            let prefix = recovery_prefix(&copy_id, &source_sha256);
            let destination = cache
                .path
                .join(format!("{prefix}{}-{nonce}.srm", fingerprint.sha256));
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

    fn recovery_prefix(copy_id: &str, source_sha256: &str) -> String {
        let mut digest = Sha256::new();
        digest.update(copy_id.as_bytes());
        digest.update([0]);
        digest.update(source_sha256.as_bytes());
        format!("retroarch-save-{}-", hex::encode(digest.finalize()))
    }

    fn recovery_checksum<'a>(name: &'a str, prefix: &str) -> Option<&'a str> {
        let (checksum, nonce) = name
            .strip_prefix(prefix)?
            .strip_suffix(".srm")?
            .split_once('-')?;
        (checksum.len() == 64
            && checksum.bytes().all(|byte| byte.is_ascii_hexdigit())
            && nonce.len() == NONCE_LENGTH
            && nonce.bytes().all(|byte| byte.is_ascii_alphanumeric()))
        .then_some(checksum)
    }
}

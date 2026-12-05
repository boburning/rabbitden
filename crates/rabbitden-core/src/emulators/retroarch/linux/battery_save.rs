use super::super::file_error;
use crate::{
    Channel, Error, Library, Result, RetroArchSaveCapture, RetroArchSaveContext,
    emulators::retroarch_session::{
        LINUX_GAME_BOY_SAVE_SIZE, RetroArchBinaryFingerprints, RetroArchSessionReceipt,
    },
    fingerprint::fingerprint_copy,
    paths::open_no_follow,
};
use std::{
    fs::{self, OpenOptions},
    io,
    os::unix::fs::OpenOptionsExt as _,
    path::{Path, PathBuf},
};

pub(in crate::emulators::retroarch) const VERSION: &str = "1.20.0";
pub(in crate::emulators::retroarch) const FILE_NAME: &str = "cartridge.srm";

// Debian amd64 packages retroarch 1.20.0+dfsg-2+b1 and
// libretro-gambatte 0.5.0+git20160522+dfsg1-3.
const EXECUTABLE_SHA256: &str = "dd5c711d9cbd4b3cbe5495d1d902d3b3bda2d91490a9f195c7be9000a5f6d8f9";
const CORE_SHA256: &str = "8ac3c44125fc1fe44ec47a5521013af2a06532ae735bb57715981870102a6d26";

pub(in crate::emulators::retroarch) fn fingerprints() -> RetroArchBinaryFingerprints {
    RetroArchBinaryFingerprints {
        executable_sha256: EXECUTABLE_SHA256.into(),
        core_sha256: CORE_SHA256.into(),
    }
}

pub(in crate::emulators::retroarch) struct StagedInstallation {
    pub(in crate::emulators::retroarch) executable: PathBuf,
    pub(in crate::emulators::retroarch) core: PathBuf,
}

pub(in crate::emulators::retroarch) async fn stage(
    directory: &Path,
    executable: &str,
    core: &str,
) -> Result<StagedInstallation> {
    let executable = PathBuf::from(executable);
    let core = PathBuf::from(core);
    let staged = StagedInstallation {
        executable: directory.join("retroarch"),
        core: directory.join("gambatte_libretro.so"),
    };
    tokio::task::spawn_blocking(move || {
        stage_binary(
            &executable,
            &staged.executable,
            21_956_304,
            EXECUTABLE_SHA256,
            0o700,
        )?;
        stage_binary(&core, &staged.core, 342_448, CORE_SHA256, 0o600)?;
        Ok(staged)
    })
    .await?
}

fn stage_binary(source: &Path, staged: &Path, size: u64, sha256: &str, mode: u32) -> Result<()> {
    let refused = || {
        Error::InvalidEmulatorInstallation(
            "Keeping a Linux Game Boy save requires the verified Debian RetroArch and Gambatte builds",
        )
    };
    let input = open_no_follow(source).map_err(|error| file_error(source, error))?;
    let metadata = input
        .metadata()
        .map_err(|error| file_error(source, error))?;
    if !metadata.is_file() || metadata.len() != size {
        return Err(refused());
    }
    let output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(staged)
        .map_err(|error| file_error(staged, error))?;
    let fingerprint = fingerprint_copy(input, output, size, || Ok(()))
        .map_err(|error| file_error(staged, io::Error::other(error)))?;
    if fingerprint.sha256 != sha256 {
        return Err(refused());
    }
    Ok(())
}

pub(in crate::emulators::retroarch) async fn check_length(path: &Path) -> Result<()> {
    let metadata = tokio::fs::symlink_metadata(path)
        .await
        .map_err(|error| file_error(path, error))?;
    if !metadata.is_file() || metadata.len() != LINUX_GAME_BOY_SAVE_SIZE {
        return Err(Error::InvalidSaveSnapshot(
            "Expected an 8 KiB Game Boy cartridge save",
        ));
    }
    Ok(())
}

pub(in crate::emulators::retroarch) async fn capture(
    library: &Library,
    channel: Channel,
    receipt: &RetroArchSessionReceipt,
    log: &[u8],
    context: RetroArchSaveContext,
    path: &Path,
    order: i64,
) -> RetroArchSaveCapture {
    if !receipt.completed() {
        return RetroArchSaveCapture::IncompleteSession;
    }
    if !save_reported(log) {
        return RetroArchSaveCapture::NoSaveReported;
    }
    let saved = library
        .snapshot_retroarch_save(
            channel,
            &receipt.copy_id,
            &receipt.source_sha256,
            path,
            context,
            Some(order),
        )
        .await;
    saved.unwrap_or_else(|error| RetroArchSaveCapture::Failed {
        code: error.code(),
        message: error.to_string(),
        retained_file: None,
    })
}

fn save_reported(log: &[u8]) -> bool {
    log.split(|byte| *byte == b'\n').any(|line| {
        line.strip_suffix(b"\r").unwrap_or(line)
            == br#"[INFO] [SRAM]: Saved successfully to "./cartridge.srm"."#
    })
}

pub(in crate::emulators::retroarch) fn retain_session_save(
    workspace: tempfile::TempDir,
) -> io::Result<()> {
    // Keep the already verified save in place. A full filesystem or a
    // read-only temporary parent can prevent creating a second copy.
    let directory = workspace.keep();
    for item in fs::read_dir(directory)? {
        let item = item?;
        if item.file_name() != FILE_NAME {
            if item.file_type()?.is_dir() {
                fs::remove_dir_all(item.path())?;
            } else {
                fs::remove_file(item.path())?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::save_reported;

    #[test]
    fn requires_a_completed_write_to_the_session_save() {
        assert!(save_reported(
            b"[INFO] [SRAM]: Saved successfully to \"./cartridge.srm\".\n"
        ));
        assert!(!save_reported(
            b"[INFO] [SRAM]: Saving RAM type #0 to \"./cartridge.srm\".\n\
[INFO] [SRAM]: Saved successfully to \"./different.srm\".\n"
        ));
    }
}

use super::{
    super::file_error,
    installation::{EXECUTABLE_SHA256, GAME_BOY_CORE_SHA256, VERSION},
};
use crate::{
    Channel, Error, Library, Result, RetroArchSaveCapture, RetroArchSaveContext, RetroArchSystem,
    emulators::retroarch_session::{CHECKPOINT_FORMAT, RetroArchSaveFile, RetroArchSessionReceipt},
};
use std::path::Path;

pub(in crate::emulators::retroarch) const FILE_NAME: &str = "cartridge.srm";

pub(crate) fn known_checkpoint_context(
    context: &RetroArchSaveContext,
    page_game_id: u32,
    ra_hash: &str,
    system: RetroArchSystem,
) -> bool {
    matches!(system, RetroArchSystem::GameBoy)
        && known_session_context(context, page_game_id, ra_hash)
        && context.format == CHECKPOINT_FORMAT
}

pub(crate) fn known_save_context(
    context: &RetroArchSaveContext,
    page_game_id: u32,
    ra_hash: &str,
) -> bool {
    known_session_context(context, page_game_id, ra_hash) && context.format == "srm"
}

fn known_session_context(context: &RetroArchSaveContext, page_game_id: u32, ra_hash: &str) -> bool {
    context.system_id == super::super::GAME_BOY_SYSTEM_ID
        && context.page_game_id == page_game_id
        && context.ra_hash == ra_hash
        && context.retroarch_version == VERSION
        && context.executable_sha256 == EXECUTABLE_SHA256
        && context.core_sha256 == GAME_BOY_CORE_SHA256
        && context.account_observed.is_none()
        && context.mode_observed.is_none()
}

pub(in crate::emulators::retroarch) async fn check_length(
    path: &Path,
    expected_bytes: u64,
) -> Result<()> {
    let metadata = tokio::fs::symlink_metadata(path)
        .await
        .map_err(|error| file_error(path, error))?;
    if !metadata.is_file() || metadata.len() != expected_bytes {
        return Err(Error::InvalidSaveSnapshot(
            "The save size does not match this Game Boy cartridge",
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
    file: RetroArchSaveFile<'_>,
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
            file,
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

#[cfg(test)]
mod tests {
    use super::{check_length, save_reported};

    #[tokio::test]
    async fn staged_save_must_match_the_cartridge_ram_size() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("cartridge.srm");
        tokio::fs::write(&path, vec![0_u8; 8192]).await.unwrap();
        assert!(check_length(&path, 8192).await.is_ok());
        assert!(check_length(&path, 32768).await.is_err());
        tokio::fs::write(&path, vec![0_u8; 32768]).await.unwrap();
        assert!(check_length(&path, 32768).await.is_ok());
        assert!(check_length(&path, 8192).await.is_err());
    }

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

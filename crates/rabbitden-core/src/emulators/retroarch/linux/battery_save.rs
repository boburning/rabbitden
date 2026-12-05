use super::installation::{EXECUTABLE_SHA256, GAME_BOY_CORE_SHA256, VERSION};
use crate::{
    Channel, Error, Library, Result, RetroArchSaveCapture, RetroArchSaveContext, RetroArchSystem,
    emulators::retroarch_session::{CHECKPOINT_FORMAT, RetroArchSaveFile, RetroArchSessionReceipt},
};

pub(in crate::emulators::retroarch) const FILE_NAME: &str = "cartridge.srm";

pub(in crate::emulators::retroarch) async fn nes_save_size(
    cartridge: &std::path::Path,
) -> Result<u64> {
    use tokio::io::AsyncReadExt;

    let mut header = [0; 16];
    let read = async {
        let mut file = tokio::fs::File::open(cartridge).await?;
        file.read_exact(&mut header).await?;
        Ok::<_, std::io::Error>(())
    };
    read.await
        .map_err(|error| super::super::file_error(cartridge, error))?;
    // Only classic iNES mapper 0 with an 8 KiB battery-backed PRG RAM.
    // A zero RAM count is the original iNES default of one 8 KiB bank.
    match header {
        [
            b'N',
            b'E',
            b'S',
            0x1a,
            1 | 2,
            0 | 1,
            2 | 3,
            0,
            0 | 1,
            0 | 1,
            0,
            0,
            0,
            0,
            0,
            0,
        ] => Ok(8192),
        _ => Err(Error::InvalidSaveSnapshot(
            "This Linux setup keeps saves from iNES mapper 0 cartridges with an 8 KiB battery save. Use temporary play for this cartridge.",
        )),
    }
}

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
    use super::{nes_save_size, save_reported};
    use crate::Error;

    #[tokio::test]
    async fn limits_nes_saves_to_the_qualified_battery_profile() {
        let directory = tempfile::tempdir().unwrap();
        let cartridge = directory.path().join("cartridge.nes");
        let header = *b"NES\x1a\x01\x01\x02\x00\x01\x00\x00\x00\x00\x00\x00\x00";
        tokio::fs::write(&cartridge, header).await.unwrap();
        assert_eq!(nes_save_size(&cartridge).await.unwrap(), 8192);
        for (field, value) in [
            (0, 0),    // signature
            (6, 0),    // no battery
            (6, 0x06), // trainer
            (6, 0x12), // mapper 1
            (7, 0x08), // NES 2.0
            (8, 2),    // 16 KiB
        ] {
            let mut unsupported = header;
            unsupported[field] = value;
            tokio::fs::write(&cartridge, unsupported).await.unwrap();
            assert!(matches!(
                nes_save_size(&cartridge).await,
                Err(Error::InvalidSaveSnapshot(_))
            ));
        }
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

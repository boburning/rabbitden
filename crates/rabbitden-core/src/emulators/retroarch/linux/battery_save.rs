use super::installation::{EXECUTABLE_SHA256, GAME_BOY_CORE_SHA256, NES_CORE_SHA256, VERSION};
use crate::emulators::{GAME_BOY_SYSTEM_ID, NES_FAMICOM_SYSTEM_ID};
use crate::{
    Channel, Error, Library, Result, RetroArchSaveCapture, RetroArchSaveContext, RetroArchSystem,
    emulators::retroarch_session::{CHECKPOINT_FORMAT, RetroArchSaveFile, RetroArchSessionReceipt},
    store::GAME_BOY_COLOR_SYSTEM_ID,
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
    let core = match system {
        RetroArchSystem::GameBoy => GAME_BOY_CORE_SHA256,
        RetroArchSystem::NesFamicom => NES_CORE_SHA256,
    };
    context.system_id == system.system_id()
        && context.format == CHECKPOINT_FORMAT
        && known_session_context(context, page_game_id, ra_hash, core)
}

pub(crate) fn known_game_boy_color_checkpoint_context(
    context: &RetroArchSaveContext,
    page_game_id: u32,
    ra_hash: &str,
) -> bool {
    context.system_id == GAME_BOY_COLOR_SYSTEM_ID
        && context.format == CHECKPOINT_FORMAT
        && known_session_context(context, page_game_id, ra_hash, GAME_BOY_CORE_SHA256)
}

pub(crate) fn known_raw_checkpoint_context(
    context: &RetroArchSaveContext,
    page_game_id: u32,
    ra_hash: &str,
    cartridge: super::super::RawCartridge,
) -> bool {
    context.system_id == cartridge.system_id()
        && context.format == CHECKPOINT_FORMAT
        && known_session_context(
            context,
            page_game_id,
            ra_hash,
            &super::installation::fingerprints(cartridge.profile()).core_sha256,
        )
}

pub(crate) fn known_save_context(
    context: &RetroArchSaveContext,
    page_game_id: u32,
    ra_hash: &str,
) -> bool {
    let core = match context.system_id {
        GAME_BOY_SYSTEM_ID | GAME_BOY_COLOR_SYSTEM_ID => GAME_BOY_CORE_SHA256,
        NES_FAMICOM_SYSTEM_ID => NES_CORE_SHA256,
        _ => return false,
    };
    context.format == "srm" && known_session_context(context, page_game_id, ra_hash, core)
}

fn known_session_context(
    context: &RetroArchSaveContext,
    page_game_id: u32,
    ra_hash: &str,
    core: &str,
) -> bool {
    context.page_game_id == page_game_id
        && context.ra_hash == ra_hash
        && context.retroarch_version == VERSION
        && context.executable_sha256 == EXECUTABLE_SHA256
        && context.core_sha256 == core
        && context.account_observed.is_none()
        && context.mode_observed.is_none()
}

pub(in crate::emulators::retroarch) async fn capture(
    library: &Library,
    channel: Option<Channel>,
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
            order,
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
    use super::{
        CHECKPOINT_FORMAT, EXECUTABLE_SHA256, GAME_BOY_COLOR_SYSTEM_ID, GAME_BOY_CORE_SHA256,
        NES_CORE_SHA256, VERSION, known_checkpoint_context,
        known_game_boy_color_checkpoint_context, known_save_context, nes_save_size, save_reported,
    };
    use crate::Error;
    use crate::{RetroArchSaveContext, RetroArchSystem, emulators::NES_FAMICOM_SYSTEM_ID};

    #[test]
    fn distinguishes_pinned_cartridge_sram_and_checkpoints() {
        let mut context = RetroArchSaveContext {
            system_id: NES_FAMICOM_SYSTEM_ID,
            page_game_id: 7,
            owner_game_id: None,
            ra_hash: "game".into(),
            listing_capture_sha256: "listing".into(),
            content_sha256: "cartridge".into(),
            retroarch_version: VERSION.into(),
            executable_sha256: EXECUTABLE_SHA256.into(),
            core_sha256: NES_CORE_SHA256.into(),
            format: "srm".into(),
            account_observed: None,
            mode_observed: None,
            input_snapshot_id: None,
            handoff: None,
        };
        assert!(known_save_context(&context, 7, "game"));
        assert!(!known_checkpoint_context(
            &context,
            7,
            "game",
            RetroArchSystem::NesFamicom
        ));
        assert!(!known_save_context(&context, 8, "game"));
        assert!(!known_save_context(&context, 7, "different"));
        context.format = CHECKPOINT_FORMAT.into();
        assert!(!known_save_context(&context, 7, "game"));
        assert!(known_checkpoint_context(
            &context,
            7,
            "game",
            RetroArchSystem::NesFamicom
        ));
        assert!(!known_checkpoint_context(
            &context,
            7,
            "game",
            RetroArchSystem::GameBoy
        ));
        context.core_sha256 = GAME_BOY_CORE_SHA256.into();
        assert!(!known_checkpoint_context(
            &context,
            7,
            "game",
            RetroArchSystem::NesFamicom
        ));
        context.format = "srm".into();
        assert!(!known_save_context(&context, 7, "game"));
        context.system_id = GAME_BOY_COLOR_SYSTEM_ID;
        assert!(known_save_context(&context, 7, "game"));
        context.format = CHECKPOINT_FORMAT.into();
        assert!(!known_save_context(&context, 7, "game"));
        assert!(!known_checkpoint_context(
            &context,
            7,
            "game",
            RetroArchSystem::GameBoy
        ));
        assert!(known_game_boy_color_checkpoint_context(&context, 7, "game"));
        assert!(!known_game_boy_color_checkpoint_context(
            &context, 8, "game"
        ));
    }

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

use std::path::Path;

use crate::emulators::retroarch_session::CHECKPOINT_FORMAT;
use crate::{
    Channel, Library, RetroArchSaveCapture, RetroArchSaveContext, RetroArchSessionReceipt,
    RetroArchSystem,
};

pub(in crate::emulators::retroarch) const FILE_NAME: &str = "cartridge.state.auto";
pub(crate) fn known_checkpoint_context(
    context: &RetroArchSaveContext,
    page_game_id: u32,
    ra_hash: &str,
    system: RetroArchSystem,
) -> bool {
    super::known_session_context(context, page_game_id, ra_hash, system)
        && context.format == CHECKPOINT_FORMAT
}

pub(in crate::emulators::retroarch) fn load_confirmed(log: &[u8]) -> bool {
    let mut reported = false;
    for line in log.split(|byte| *byte == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        // The pinned frontend logs the read before deserializing. A complete log
        // must contain that read and no subsequent failure from the callback.
        if line.starts_with(br#"[INFO] [State] Loading state ".\cartridge.state.auto", "#) {
            reported = true;
        }
        if line.starts_with(b"[ERROR] [State]") {
            return false;
        }
    }
    reported
}

pub(in crate::emulators::retroarch) async fn capture(
    library: &Library,
    channel: Channel,
    directory: &Path,
    receipt: &RetroArchSessionReceipt,
    log: &[u8],
    context: RetroArchSaveContext,
    launch_order: i64,
) -> RetroArchSaveCapture {
    if !receipt.completed() || receipt.checkpoint_load_confirmed == Some(false) {
        return RetroArchSaveCapture::IncompleteSession;
    }
    let save_reported = log.split(|byte| *byte == b'\n').any(|line| {
        line.strip_suffix(b"\r").unwrap_or(line)
            == br#"[INFO] [State] Auto save state to ".\cartridge.state.auto" succeeded."#
    });
    if !save_reported {
        return RetroArchSaveCapture::NoSaveReported;
    }
    match library
        .snapshot_retroarch_save(
            channel,
            &receipt.copy_id,
            &receipt.source_sha256,
            &directory.join(FILE_NAME),
            context,
            Some(launch_order),
        )
        .await
    {
        Ok(outcome) => outcome,
        Err(error) => RetroArchSaveCapture::Failed {
            code: error.code(),
            message: error.to_string(),
            retained_file: None,
        },
    }
}

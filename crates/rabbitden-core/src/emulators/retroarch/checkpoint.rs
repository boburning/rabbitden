use crate::{
    Channel, Library, RetroArchSaveCapture, RetroArchSaveContext, RetroArchSessionReceipt,
};
use std::path::Path;

pub(super) const FILE_NAME: &str = "cartridge.state.auto";

#[cfg(target_os = "linux")]
const LOAD_PREFIX: &[u8] = br#"[INFO] [State]: Loading state "./cartridge.state.auto", "#;
#[cfg(windows)]
const LOAD_PREFIX: &[u8] = br#"[INFO] [State] Loading state ".\cartridge.state.auto", "#;
#[cfg(target_os = "linux")]
const SAVE_REPORTED: &[u8] = br#"[INFO] Auto save state to "./cartridge.state.auto" succeeded."#;
#[cfg(windows)]
const SAVE_REPORTED: &[u8] =
    br#"[INFO] [State] Auto save state to ".\cartridge.state.auto" succeeded."#;

pub(super) fn load_confirmed(log: &[u8]) -> bool {
    // The emulator reports the file read before deserializing the core state.
    // A complete log must include the exact read and no state error.
    let mut loaded = false;
    for line in log.split(|byte| *byte == b'\n') {
        if line.starts_with(b"[ERROR] [State]") {
            return false;
        }
        loaded |= line.starts_with(LOAD_PREFIX);
    }
    loaded
}

pub(super) async fn capture(
    library: &Library,
    channel: Option<Channel>,
    receipt: &RetroArchSessionReceipt,
    log: &[u8],
    context: RetroArchSaveContext,
    path: &Path,
    order: i64,
) -> RetroArchSaveCapture {
    if !receipt.completed() || receipt.checkpoint_load_confirmed == Some(false) {
        return RetroArchSaveCapture::IncompleteSession;
    }
    if !log
        .split(|byte| *byte == b'\n')
        .any(|line| line.strip_suffix(b"\r").unwrap_or(line) == SAVE_REPORTED)
    {
        return RetroArchSaveCapture::NoSaveReported;
    }
    library
        .snapshot_retroarch_save(
            channel,
            &receipt.copy_id,
            &receipt.source_sha256,
            crate::emulators::retroarch_session::RetroArchSaveFile {
                path,
                expected_bytes: None,
            },
            context,
            Some(order),
        )
        .await
        .unwrap_or_else(|error| RetroArchSaveCapture::Failed {
            code: error.code(),
            message: error.to_string(),
            retained_file: None,
        })
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::load_confirmed;

    #[test]
    fn requires_an_exact_state_read_with_no_deserialization_error() {
        let load: &[u8] =
            br#"[INFO] [State]: Loading state "./cartridge.state.auto", 34864 bytes."#;
        assert!(load_confirmed(load));
        assert!(!load_confirmed(
            br#"[INFO] [State]: Auto-loading save state from "./cartridge.state.auto" succeeded."#
        ));
        assert!(!load_confirmed(
            br#"[INFO] [State]: Loading state "./other.state.auto", 34864 bytes."#
        ));
        assert!(!load_confirmed(
            &[load, b"[ERROR] [State]: Failed to load state."].join(&b'\n')
        ));
    }
}

use serde::Serialize;
use specta::Type;
use tauri::State;

use super::{AppState, CommandError};

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(super) struct PpssppDesktopReceipt {
    completed: bool,
    cleanup_pending: bool,
}

#[tauri::command]
#[specta::specta]
pub(super) async fn play_psp_homebrew(
    state: State<'_, AppState>,
    copy_id: String,
    source_sha256: String,
    portable_zip: String,
) -> Result<Option<PpssppDesktopReceipt>, CommandError> {
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        use rabbitden_core::{LibraryLocation, PpssppSessionResult, play_ppsspp_homebrew};
        use std::path::Path;

        let LibraryLocation::Channel(channel) = state.location else {
            return Ok(None);
        };
        let result = play_ppsspp_homebrew(
            state.library().await?,
            &copy_id,
            Some(&source_sha256),
            Path::new(&portable_zip),
            channel,
            std::future::pending(),
        )
        .await
        .map_err(CommandError::inventory)?;
        let cleanup_pending = matches!(&result, PpssppSessionResult::ProcessExited { receipt }
            if receipt.cleanup_warning.is_some());
        Ok(Some(PpssppDesktopReceipt {
            completed: result.completed(),
            cleanup_pending,
        }))
    }
    #[cfg(not(all(windows, target_arch = "x86_64")))]
    {
        let _ = (state, copy_id, source_sha256, portable_zip);
        Ok(None)
    }
}

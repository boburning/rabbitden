use crate::{AppState, CommandError};
use rabbitden_core::{CartridgeSaveHandoffReview, RetroArchPlayScope, SaveSnapshot};
use tauri::State;

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
use {rabbitden_core::LibraryLocation, std::path::Path};

#[tauri::command]
#[specta::specta]
pub(crate) async fn review_cartridge_save_handoff(
    state: State<'_, AppState>,
    scope: RetroArchPlayScope,
    receipt: String,
    save: String,
) -> Result<Option<CartridgeSaveHandoffReview>, CommandError> {
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    {
        let LibraryLocation::Channel(channel) = state.location else {
            return Ok(None);
        };
        state
            .library()
            .await?
            .review_cartridge_save_handoff(channel, &scope, Path::new(&receipt), Path::new(&save))
            .await
            .map(Some)
            .map_err(CommandError::inventory)
    }
    #[cfg(not(all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    {
        let _ = (state, scope, receipt, save);
        Ok(None)
    }
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn keep_cartridge_save_handoff(
    state: State<'_, AppState>,
    scope: RetroArchPlayScope,
    receipt: String,
    save: String,
    reviewed: CartridgeSaveHandoffReview,
) -> Result<Option<SaveSnapshot>, CommandError> {
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    {
        let LibraryLocation::Channel(channel) = state.location else {
            return Ok(None);
        };
        state
            .library()
            .await?
            .keep_cartridge_save_handoff(
                channel,
                &scope,
                Path::new(&receipt),
                Path::new(&save),
                reviewed,
            )
            .await
            .map(Some)
            .map_err(CommandError::inventory)
    }
    #[cfg(not(all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    {
        let _ = (state, scope, receipt, save, reviewed);
        Ok(None)
    }
}

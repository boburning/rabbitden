use super::{AppState, CommandError};
use rabbitden_core::{ErrorCode, LaunchModePreference, Library, PlayMode, capabilities};
use std::num::NonZeroU32;
use tauri::State;

async fn desktop_library(state: &AppState) -> Result<&Library, CommandError> {
    if !capabilities().local_inventory {
        return Err(CommandError::Application {
            code: ErrorCode::FilesystemError,
            message: "Launch mode preferences are available in the desktop app.".into(),
            recording_code: None,
        });
    }
    state.library().await
}

#[tauri::command]
#[specta::specta]
pub(super) async fn get_launch_mode_preference(
    game_id: Option<NonZeroU32>,
    state: State<'_, AppState>,
) -> Result<LaunchModePreference, CommandError> {
    desktop_library(&state)
        .await?
        .launch_mode_preference(game_id)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn save_launch_mode_preference(
    game_id: Option<NonZeroU32>,
    mode: Option<PlayMode>,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    desktop_library(&state)
        .await?
        .save_launch_mode(game_id, mode)
        .await
        .map_err(CommandError::inventory)
}

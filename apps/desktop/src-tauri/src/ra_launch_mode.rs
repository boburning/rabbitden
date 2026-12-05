use super::{AppState, CommandError};
use rabbitden_core::{ErrorCode, Library, PlayMode, capabilities};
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
pub(super) async fn get_default_launch_mode(
    state: State<'_, AppState>,
) -> Result<Option<PlayMode>, CommandError> {
    desktop_library(&state)
        .await?
        .launch_mode_preference(None)
        .await
        .map(|preference| preference.workspace_default)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn save_default_launch_mode(
    mode: Option<PlayMode>,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    desktop_library(&state)
        .await?
        .save_launch_mode(None, mode)
        .await
        .map_err(CommandError::inventory)
}

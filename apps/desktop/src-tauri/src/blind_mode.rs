use super::{AppState, CommandError};
use rabbitden_core::BlindMode;
use tauri::State;

/// Read the workspace's Blind choice.
#[tauri::command]
#[specta::specta]
pub(super) async fn get_blind_mode(state: State<'_, AppState>) -> Result<BlindMode, CommandError> {
    state.library().await?;
    state
        .location
        .blind_mode()
        .await
        .map_err(CommandError::inventory)
}

/// Turn Blind on or off. Consumers close open spoiler reveals when it turns on.
#[tauri::command]
#[specta::specta]
pub(super) async fn set_blind_mode(
    enabled: bool,
    state: State<'_, AppState>,
) -> Result<BlindMode, CommandError> {
    state.library().await?;
    state
        .location
        .set_blind_mode(enabled)
        .await
        .map_err(CommandError::inventory)
}

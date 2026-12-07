use super::{AppState, CommandError};
use rabbitden_core::{
    ErrorCode, Library, RaWorkingOnAdd, RaWorkingOnMove, RaWorkingOnMoveDirection,
    RaWorkingOnNoteSave, RaWorkingOnPage, capabilities,
};
use std::num::NonZeroU32;
use tauri::State;

async fn desktop_library(state: &AppState) -> Result<&Library, CommandError> {
    if !capabilities().local_inventory {
        return Err(CommandError::Application {
            code: ErrorCode::FilesystemError,
            message: "Open the desktop app to manage Working on.".into(),
            recording_code: None,
        });
    }
    state.library().await
}

#[tauri::command]
#[specta::specta]
pub(super) async fn get_ra_working_on_page(
    game_id: NonZeroU32,
    set_id: NonZeroU32,
    account_ulid: String,
    page_size: u16,
    cursor: Option<String>,
    state: State<'_, AppState>,
) -> Result<RaWorkingOnPage, CommandError> {
    desktop_library(&state).await?;
    state
        .location
        .ra_selected_working_on_page(&account_ulid, game_id, set_id, page_size, cursor.as_deref())
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn add_ra_working_on(
    game_id: NonZeroU32,
    set_id: NonZeroU32,
    account_ulid: String,
    achievement_id: NonZeroU32,
    state: State<'_, AppState>,
) -> Result<RaWorkingOnAdd, CommandError> {
    desktop_library(&state)
        .await?
        .add_selected_ra_working_on(&account_ulid, game_id, set_id, achievement_id)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn remove_ra_working_on(
    game_id: NonZeroU32,
    set_id: NonZeroU32,
    account_ulid: String,
    achievement_id: NonZeroU32,
    state: State<'_, AppState>,
) -> Result<bool, CommandError> {
    desktop_library(&state)
        .await?
        .remove_selected_ra_working_on(&account_ulid, game_id, set_id, achievement_id)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn move_ra_working_on(
    game_id: NonZeroU32,
    set_id: NonZeroU32,
    account_ulid: String,
    achievement_id: NonZeroU32,
    direction: RaWorkingOnMoveDirection,
    state: State<'_, AppState>,
) -> Result<RaWorkingOnMove, CommandError> {
    desktop_library(&state)
        .await?
        .move_selected_ra_working_on(&account_ulid, game_id, set_id, achievement_id, direction)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn get_ra_working_on_note(
    game_id: NonZeroU32,
    set_id: NonZeroU32,
    account_ulid: String,
    achievement_id: NonZeroU32,
    state: State<'_, AppState>,
) -> Result<Option<String>, CommandError> {
    desktop_library(&state).await?;
    state
        .location
        .ra_selected_working_on_note(&account_ulid, game_id, set_id, achievement_id)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn save_ra_working_on_note(
    game_id: NonZeroU32,
    set_id: NonZeroU32,
    account_ulid: String,
    achievement_id: NonZeroU32,
    expected_notes: Option<String>,
    notes: String,
    state: State<'_, AppState>,
) -> Result<RaWorkingOnNoteSave, CommandError> {
    desktop_library(&state)
        .await?
        .save_selected_ra_working_on_note(
            &account_ulid,
            game_id,
            set_id,
            achievement_id,
            expected_notes.as_deref(),
            &notes,
        )
        .await
        .map_err(CommandError::inventory)
}

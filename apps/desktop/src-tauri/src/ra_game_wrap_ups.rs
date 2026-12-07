use super::{AppState, CommandError};
use rabbitden_core::{Error, RaGameWrapUp, RaGameWrapUpPage, RaGameWrapUpReceipt, capabilities};
use std::num::NonZeroU32;
use tauri::State;

fn require_desktop() -> Result<(), CommandError> {
    if !capabilities().local_inventory {
        return Err(CommandError::inventory(Error::InvalidRaGameWrapUp(
            "Open the desktop app to manage wrap-ups",
        )));
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub(super) async fn get_ra_game_wrap_ups(
    game_id: NonZeroU32,
    account_ulid: String,
    after: Option<String>,
    state: State<'_, AppState>,
) -> Result<RaGameWrapUpPage, CommandError> {
    require_desktop()?;
    state
        .location
        .ra_selected_game_wrap_ups(&account_ulid, game_id, 10, after.as_deref())
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn get_ra_game_wrap_up(
    game_id: NonZeroU32,
    account_ulid: String,
    entry_id: String,
    state: State<'_, AppState>,
) -> Result<Option<RaGameWrapUp>, CommandError> {
    require_desktop()?;
    state
        .location
        .ra_selected_game_wrap_up(&account_ulid, game_id, &entry_id)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn save_ra_game_wrap_up(
    game_id: NonZeroU32,
    account_ulid: String,
    entry_id: String,
    left_off: String,
    next_step: String,
    state: State<'_, AppState>,
) -> Result<RaGameWrapUpReceipt, CommandError> {
    require_desktop()?;
    state
        .location
        .save_selected_ra_game_wrap_up(&account_ulid, game_id, &entry_id, &left_off, &next_step)
        .await
        .map_err(CommandError::inventory)
}

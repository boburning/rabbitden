use super::{AppState, CommandError};
use rabbitden_core::{ErrorCode, RaWorkingOnPage, capabilities};
use std::num::NonZeroU32;
use tauri::State;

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
    if !capabilities().local_inventory {
        return Err(CommandError::Application {
            code: ErrorCode::FilesystemError,
            message: "Open the desktop app to read Working on.".into(),
            recording_code: None,
        });
    }
    state.library().await?;
    state
        .location
        .ra_selected_working_on_page(&account_ulid, game_id, set_id, page_size, cursor.as_deref())
        .await
        .map_err(CommandError::inventory)
}

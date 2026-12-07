use super::ra_library_shelves::require_desktop;
use crate::{AppState, CommandError};
use rabbitden_core::{RaSmartLibraryShelfMatches, RaSmartLibraryShelfPage};
use tauri::State;

const PAGE_SIZE: u16 = 30;

#[tauri::command]
#[specta::specta]
pub(crate) async fn get_smart_shelves(
    after: Option<String>,
    state: State<'_, AppState>,
) -> Result<RaSmartLibraryShelfPage, CommandError> {
    require_desktop()?;
    state
        .location
        .ra_smart_library_shelves(after.as_deref(), PAGE_SIZE)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn get_smart_shelf_matches(
    shelf_id: String,
    cursor: Option<String>,
    state: State<'_, AppState>,
) -> Result<RaSmartLibraryShelfMatches, CommandError> {
    require_desktop()?;
    state
        .location
        .ra_smart_library_shelf_matches(&shelf_id, cursor.as_deref(), PAGE_SIZE)
        .await
        .map_err(CommandError::inventory)
}

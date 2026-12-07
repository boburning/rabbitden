use super::ra_library_shelves::require_desktop;
use crate::{AppState, CommandError};
use rabbitden_core::{
    Error, RaLibraryGamePage, RaSmartLibraryShelf, RaSmartLibraryShelfEdit,
    RaSmartLibraryShelfMatches, RaSmartLibraryShelfPage,
};
use serde::Deserialize;
use specta::Type;
use std::num::NonZeroU32;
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

#[derive(Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SmartShelfRuleDraft {
    name: String,
    system_id: Option<u32>,
    query: Option<String>,
}

fn optional_system_id(system_id: Option<u32>) -> Result<Option<NonZeroU32>, CommandError> {
    system_id
        .map(NonZeroU32::try_from)
        .transpose()
        .map_err(|_| {
            CommandError::inventory(Error::InvalidRaLibraryShelf(
                "Use a positive RetroAchievements system ID",
            ))
        })
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn create_smart_shelf(
    draft: SmartShelfRuleDraft,
    state: State<'_, AppState>,
) -> Result<RaSmartLibraryShelf, CommandError> {
    require_desktop()?;
    state
        .location
        .create_ra_smart_library_shelf(
            &draft.name,
            optional_system_id(draft.system_id)?,
            draft.query.as_deref(),
        )
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn edit_smart_shelf(
    shelf_id: String,
    expected_revision: String,
    draft: SmartShelfRuleDraft,
    state: State<'_, AppState>,
) -> Result<RaSmartLibraryShelfEdit, CommandError> {
    require_desktop()?;
    state
        .location
        .edit_ra_smart_library_shelf(
            &shelf_id,
            &expected_revision,
            &draft.name,
            optional_system_id(draft.system_id)?,
            draft.query.as_deref(),
        )
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn preview_smart_shelf_rule(
    system_id: Option<u32>,
    query: Option<String>,
    after_game_id: Option<u32>,
    state: State<'_, AppState>,
) -> Result<RaLibraryGamePage, CommandError> {
    require_desktop()?;
    state
        .location
        .preview_ra_smart_shelf_rule(
            optional_system_id(system_id)?,
            query.as_deref(),
            after_game_id,
            PAGE_SIZE,
        )
        .await
        .map_err(CommandError::inventory)
}

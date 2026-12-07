use super::{AppState, CommandError};
use rabbitden_core::{
    Error, RaLibraryShelf, RaLibraryShelfGameMove, RaLibraryShelfGamePage,
    RaLibraryShelfMoveDirection, RaLibraryShelfNoteSave, RaLibraryShelfPage, RaLibraryShelfRename,
    capabilities,
};
use serde::Serialize;
use specta::Type;
use std::num::NonZeroU32;
use tauri::State;

const PAGE_SIZE: u16 = 20;

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(super) struct ManualShelfGame {
    game_id: u32,
    title: String,
    in_library: bool,
}

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(super) struct ManualShelfGamePage {
    shelf: RaLibraryShelf,
    games: Vec<ManualShelfGame>,
    // SQLite positions are i64. Carry the cursor as text across the JS boundary.
    next_after_position: Option<String>,
}

impl From<RaLibraryShelfGamePage> for ManualShelfGamePage {
    fn from(page: RaLibraryShelfGamePage) -> Self {
        Self {
            shelf: page.shelf,
            games: page
                .games
                .into_iter()
                .map(|game| ManualShelfGame {
                    game_id: game.game_id,
                    title: game.title,
                    in_library: game.in_library,
                })
                .collect(),
            next_after_position: page
                .next_after_position
                .map(|position| position.to_string()),
        }
    }
}

pub(super) fn require_desktop() -> Result<(), CommandError> {
    if !capabilities().local_inventory {
        return Err(CommandError::inventory(Error::InvalidRaLibraryShelf(
            "Open the desktop app to browse saved shelves.",
        )));
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub(super) async fn get_manual_shelves(
    after: Option<String>,
    archived: bool,
    state: State<'_, AppState>,
) -> Result<RaLibraryShelfPage, CommandError> {
    require_desktop()?;
    state
        .location
        .ra_library_shelf_page(PAGE_SIZE, after.as_deref(), archived)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn create_manual_shelf(
    name: String,
    state: State<'_, AppState>,
) -> Result<RaLibraryShelf, CommandError> {
    require_desktop()?;
    state
        .library()
        .await?
        .create_ra_library_shelf(&name)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn restore_manual_shelf(
    shelf_id: String,
    state: State<'_, AppState>,
) -> Result<bool, CommandError> {
    set_manual_shelf_archived(&state, &shelf_id, false).await
}

#[tauri::command]
#[specta::specta]
pub(super) async fn archive_manual_shelf(
    shelf_id: String,
    state: State<'_, AppState>,
) -> Result<bool, CommandError> {
    set_manual_shelf_archived(&state, &shelf_id, true).await
}

async fn set_manual_shelf_archived(
    state: &AppState,
    shelf_id: &str,
    archived: bool,
) -> Result<bool, CommandError> {
    require_desktop()?;
    state
        .library()
        .await?
        .set_ra_library_shelf_archived(shelf_id, archived)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn add_manual_shelf_game(
    shelf_id: String,
    game_id: NonZeroU32,
    state: State<'_, AppState>,
) -> Result<bool, CommandError> {
    require_desktop()?;
    state
        .library()
        .await?
        .add_ra_library_game_to_active_shelf(&shelf_id, game_id)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn rename_manual_shelf(
    shelf_id: String,
    expected_name: String,
    name: String,
    state: State<'_, AppState>,
) -> Result<RaLibraryShelfRename, CommandError> {
    require_desktop()?;
    state
        .library()
        .await?
        .rename_active_ra_library_shelf(&shelf_id, &expected_name, &name)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn remove_manual_shelf_game(
    shelf_id: String,
    game_id: NonZeroU32,
    state: State<'_, AppState>,
) -> Result<Option<String>, CommandError> {
    require_desktop()?;
    state
        .library()
        .await?
        .remove_ra_library_game_from_active_shelf(&shelf_id, game_id)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn get_manual_shelf_notes(
    shelf_id: String,
    state: State<'_, AppState>,
) -> Result<String, CommandError> {
    require_desktop()?;
    state
        .library()
        .await?
        .active_ra_library_shelf_notes(&shelf_id)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn save_manual_shelf_notes(
    shelf_id: String,
    expected_notes: String,
    notes: String,
    state: State<'_, AppState>,
) -> Result<RaLibraryShelfNoteSave, CommandError> {
    require_desktop()?;
    state
        .library()
        .await?
        .save_active_ra_library_shelf_notes(&shelf_id, &expected_notes, &notes)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn undo_manual_shelf_game_removal(
    shelf_id: String,
    game_id: NonZeroU32,
    removal_id: String,
    state: State<'_, AppState>,
) -> Result<bool, CommandError> {
    require_desktop()?;
    state
        .library()
        .await?
        .undo_ra_library_game_removal_from_active_shelf(&shelf_id, game_id, &removal_id)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn move_manual_shelf_game(
    shelf_id: String,
    game_id: NonZeroU32,
    direction: RaLibraryShelfMoveDirection,
    state: State<'_, AppState>,
) -> Result<RaLibraryShelfGameMove, CommandError> {
    require_desktop()?;
    state
        .library()
        .await?
        .move_active_ra_library_shelf_game(&shelf_id, game_id, direction)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn get_manual_shelf_games(
    shelf_id: String,
    after: Option<String>,
    state: State<'_, AppState>,
) -> Result<ManualShelfGamePage, CommandError> {
    require_desktop()?;
    let after = after
        .map(|cursor| {
            cursor.parse::<i64>().map_err(|_| {
                CommandError::inventory(Error::InvalidLibraryPage("Choose a saved shelf page."))
            })
        })
        .transpose()?;
    state
        .location
        .active_ra_library_shelf_games(&shelf_id, PAGE_SIZE, after)
        .await
        .map(ManualShelfGamePage::from)
        .map_err(CommandError::inventory)
}

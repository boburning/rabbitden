use crate::{AppState, CommandError};
use rabbitden_core::{
    Error, ErrorCode, Library, RaLibraryGameMembership, RaLibraryGamePage, RaLibraryGameUndo,
    RaPublicGameCredits, capabilities, inspect_ra_public_game_credits,
};
use std::{num::NonZeroU32, path::PathBuf};
use tauri::State;

async fn desktop_library(state: &AppState) -> Result<&Library, CommandError> {
    if !capabilities().local_inventory {
        return Err(CommandError::Application {
            code: ErrorCode::FilesystemError,
            message: "Open the desktop app to manage saved Library games.".into(),
            recording_code: None,
        });
    }
    state.library().await
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn get_ra_home_game_choice(
    state: State<'_, AppState>,
) -> Result<Option<RaLibraryGameMembership>, CommandError> {
    desktop_library(&state)
        .await?
        .ra_home_game_choice()
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn set_ra_home_game_choice(
    game_id: Option<u32>,
    state: State<'_, AppState>,
) -> Result<Option<RaLibraryGameMembership>, CommandError> {
    desktop_library(&state)
        .await?
        .set_ra_home_game_choice(game_id)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn get_saved_library_games(
    after: Option<u32>,
    query: Option<String>,
    state: State<'_, AppState>,
) -> Result<RaLibraryGamePage, CommandError> {
    desktop_library(&state)
        .await?
        .ra_library_games(25, after, query.as_deref())
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn import_saved_library_game(
    file: String,
    captured_at: String,
    state: State<'_, AppState>,
) -> Result<RaLibraryGameMembership, CommandError> {
    desktop_library(&state)
        .await?
        .save_ra_library_game_from_public_page(file, &captured_at)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn inspect_saved_game_credits(
    game_id: NonZeroU32,
    file: PathBuf,
) -> Result<RaPublicGameCredits, CommandError> {
    if !capabilities().local_inventory {
        return Err(CommandError::inventory(Error::InvalidRaCapture(
            "Open the desktop app to read a saved game page",
        )));
    }
    inspect_ra_public_game_credits(file, game_id)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn get_saved_library_game_membership(
    game_id: u32,
    state: State<'_, AppState>,
) -> Result<Option<RaLibraryGameMembership>, CommandError> {
    desktop_library(&state)
        .await?
        .ra_library_game_membership(game_id)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn import_reviewed_saved_library_game(
    game_id: u32,
    file: String,
    captured_at: String,
    state: State<'_, AppState>,
) -> Result<RaLibraryGameMembership, CommandError> {
    desktop_library(&state)
        .await?
        .save_ra_library_game(game_id, file, &captured_at)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn remove_saved_library_game(
    game_id: u32,
    saved_at: String,
    state: State<'_, AppState>,
) -> Result<Option<RaLibraryGameMembership>, CommandError> {
    desktop_library(&state)
        .await?
        .remove_reviewed_ra_library_game(game_id, &saved_at)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn undo_saved_library_game_removal(
    game_id: u32,
    removal_id: String,
    state: State<'_, AppState>,
) -> Result<RaLibraryGameUndo, CommandError> {
    desktop_library(&state)
        .await?
        .undo_ra_library_game_removal(game_id, &removal_id)
        .await
        .map_err(CommandError::inventory)
}

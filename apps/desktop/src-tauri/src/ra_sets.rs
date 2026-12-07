use rabbitden_core::{
    RaGameSets, RaPublicGameAdvisory, RaSavedArtworkAdvisory, RaSavedGameSetProgress,
};
use serde::Serialize;
use specta::Type;
use std::num::NonZeroU32;
use tauri::State;

use super::{AppState, CommandError};

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SavedSetAdvisories {
    backing_game_id: Option<u32>,
    captured_at: String,
    page_sha256: String,
    advisories: Option<Vec<RaPublicGameAdvisory>>,
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn get_ra_saved_set_advisories(
    game_id: NonZeroU32,
    set_id: NonZeroU32,
    state: State<'_, AppState>,
) -> Result<Option<SavedSetAdvisories>, CommandError> {
    state
        .location
        .ra_saved_public_set_advisories(game_id, set_id)
        .await
        .map(|saved| {
            saved.map(|saved| SavedSetAdvisories {
                backing_game_id: saved
                    .route
                    .has_observed_backing_game()
                    .then_some(saved.route.backing_game_id),
                captured_at: saved.route.captured_at,
                page_sha256: saved.route.page_sha256,
                advisories: saved.advisories,
            })
        })
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn get_ra_saved_artwork_advisories(
    game_id: NonZeroU32,
    state: State<'_, AppState>,
) -> Result<Vec<RaSavedArtworkAdvisory>, CommandError> {
    state
        .location
        .ra_saved_public_artwork_advisories(game_id)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn get_ra_game_sets(
    game_id: u32,
    state: State<'_, AppState>,
) -> Result<Option<RaGameSets>, CommandError> {
    state
        .library()
        .await?
        .ra_game_sets(game_id)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn get_ra_saved_game_set_progress(
    game_id: NonZeroU32,
    account_ulid: String,
    state: State<'_, AppState>,
) -> Result<RaSavedGameSetProgress, CommandError> {
    state
        .location
        .ra_selected_game_set_progress(&account_ulid, game_id)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn refresh_ra_game_sets(
    game_id: u32,
    state: State<'_, AppState>,
) -> Result<RaGameSets, CommandError> {
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    {
        state
            .location
            .refresh_ra_game_sets(&state.ra_web_api, game_id)
            .await
            .map_err(CommandError::inventory)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = (game_id, state);
        Err(CommandError::inventory(
            rabbitden_core::Error::CredentialStoreUnavailable,
        ))
    }
}

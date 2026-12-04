use rabbitden_core::RaGameSets;
use tauri::State;

use super::{AppState, CommandError};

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

use super::{AppState, CommandError};
use rabbitden_core::{
    Error, ErrorCode, Library, PlayMode, RaPlayerGoal, RaPlayerGoalKind, RaPlayerGoalSave,
    capabilities,
};
use std::num::NonZeroU32;
use tauri::State;

async fn goal_library<'a>(
    state: &'a AppState,
    account_ulid: &str,
) -> Result<&'a Library, CommandError> {
    if !capabilities().local_inventory {
        return Err(CommandError::Application {
            code: ErrorCode::FilesystemError,
            message: "Open the desktop app to manage a finish goal.".into(),
            recording_code: None,
        });
    }
    let library = state.library().await?;
    let profile = library
        .selected_ra_account()
        .await
        .map_err(CommandError::inventory)?;
    if !profile.is_some_and(|profile| profile.account_ulid == account_ulid) {
        return Err(CommandError::inventory(Error::InvalidRaAccountIdentifier(
            "The selected RetroAchievements profile changed. Reopen the goal.",
        )));
    }
    Ok(library)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn get_ra_player_goal(
    game_id: NonZeroU32,
    account_ulid: String,
    state: State<'_, AppState>,
) -> Result<Option<RaPlayerGoal>, CommandError> {
    goal_library(&state, &account_ulid)
        .await?
        .ra_player_goal(&account_ulid, game_id)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn save_ra_player_goal(
    game_id: NonZeroU32,
    account_ulid: String,
    set_id: NonZeroU32,
    kind: RaPlayerGoalKind,
    mode: PlayMode,
    state: State<'_, AppState>,
) -> Result<RaPlayerGoalSave, CommandError> {
    goal_library(&state, &account_ulid)
        .await?
        .save_ra_player_goal(&account_ulid, game_id, set_id, kind, mode)
        .await
        .map_err(CommandError::inventory)
}

use super::{AppState, CommandError};
use rabbitden_core::{
    ErrorCode, Library, PlayMode, RaPlayerGoal, RaPlayerGoalAssessment, RaPlayerGoalClear,
    RaPlayerGoalKind, RaPlayerGoalPage, RaPlayerGoalSave, capabilities,
};
use std::num::NonZeroU32;
use tauri::State;

fn require_desktop() -> Result<(), CommandError> {
    if !capabilities().local_inventory {
        return Err(CommandError::Application {
            code: ErrorCode::FilesystemError,
            message: "Open the desktop app to manage a finish goal.".into(),
            recording_code: None,
        });
    }
    Ok(())
}

async fn desktop_library(state: &AppState) -> Result<&Library, CommandError> {
    require_desktop()?;
    state.library().await
}

#[tauri::command]
#[specta::specta]
pub(super) async fn get_ra_player_goal_page(
    account_ulid: String,
    after_game_id: Option<NonZeroU32>,
    page_size: u16,
    query: Option<String>,
    state: State<'_, AppState>,
) -> Result<RaPlayerGoalPage, CommandError> {
    require_desktop()?;
    state
        .location
        .ra_selected_player_goal_page(&account_ulid, after_game_id, page_size, query.as_deref())
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn get_ra_player_goal(
    game_id: NonZeroU32,
    account_ulid: String,
    state: State<'_, AppState>,
) -> Result<Option<RaPlayerGoal>, CommandError> {
    desktop_library(&state)
        .await?
        .ra_selected_player_goal(&account_ulid, game_id)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn get_ra_player_goal_assessment(
    game_id: NonZeroU32,
    account_ulid: String,
    state: State<'_, AppState>,
) -> Result<RaPlayerGoalAssessment, CommandError> {
    desktop_library(&state).await?;
    state
        .location
        .ra_selected_player_goal_assessment(&account_ulid, game_id)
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
    desktop_library(&state)
        .await?
        .save_selected_ra_player_goal(&account_ulid, game_id, set_id, kind, mode)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn clear_ra_player_goal(
    game_id: NonZeroU32,
    account_ulid: String,
    set_id: NonZeroU32,
    kind: RaPlayerGoalKind,
    mode: PlayMode,
    state: State<'_, AppState>,
) -> Result<RaPlayerGoalClear, CommandError> {
    desktop_library(&state)
        .await?
        .clear_selected_ra_player_goal(&account_ulid, game_id, set_id, kind, mode)
        .await
        .map_err(CommandError::inventory)
}

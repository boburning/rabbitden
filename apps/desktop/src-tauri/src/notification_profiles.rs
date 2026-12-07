use super::{AppState, CommandError};
use rabbitden_core::{
    Error, NotificationChoices, NotificationPresetChoices, NotificationProfilePage,
    NotificationProfileSave, NotificationProfileView, NotificationScope, capabilities,
    notification_presets,
};
use std::num::NonZeroU32;
use tauri::State;

const PAGE_SIZE: u16 = 10;

/// Open the desktop workspace first, as other library commands do, so a read or
/// write never meets a workspace this app has not yet updated.
async fn require_desktop(state: &AppState) -> Result<(), CommandError> {
    if !capabilities().local_inventory {
        return Err(CommandError::inventory(Error::InvalidNotificationProfile(
            "Open the desktop app to manage notification profiles",
        )));
    }
    state.library().await.map(|_| ())
}

#[tauri::command]
#[specta::specta]
pub(super) async fn get_notification_profile_view(
    game_id: Option<NonZeroU32>,
    device: Option<String>,
    state: State<'_, AppState>,
) -> Result<NotificationProfileView, CommandError> {
    require_desktop(&state).await?;
    state
        .location
        .notification_profile_view(game_id, device.as_deref())
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn get_notification_profiles(
    after: Option<String>,
    state: State<'_, AppState>,
) -> Result<NotificationProfilePage, CommandError> {
    require_desktop(&state).await?;
    state
        .location
        .notification_profiles(PAGE_SIZE, after.as_deref())
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn get_notification_presets(
    state: State<'_, AppState>,
) -> Result<Vec<NotificationPresetChoices>, CommandError> {
    require_desktop(&state).await?;
    Ok(notification_presets())
}

/// Replace one scope's choices from an edited draft. Empty choices remove the profile.
#[tauri::command]
#[specta::specta]
pub(super) async fn replace_notification_profile(
    game_id: Option<NonZeroU32>,
    device: Option<String>,
    choices: NotificationChoices,
    expected_updated_at: Option<String>,
    state: State<'_, AppState>,
) -> Result<NotificationProfileSave, CommandError> {
    require_desktop(&state).await?;
    let scope =
        NotificationScope::new(game_id, device.as_deref()).map_err(CommandError::inventory)?;
    state
        .location
        .replace_notification_profile(&scope, choices, expected_updated_at.as_deref())
        .await
        .map_err(CommandError::inventory)
}

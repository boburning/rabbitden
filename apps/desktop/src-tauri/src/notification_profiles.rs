use super::{AppState, CommandError};
use rabbitden_core::{
    Error, NotificationChoices, NotificationPresetChoices, NotificationProfilePage,
    NotificationProfileSave, NotificationProfileView, NotificationScope, capabilities,
    notification_presets,
};
use std::num::NonZeroU32;
use tauri::State;

const PAGE_SIZE: u16 = 10;

fn require_desktop() -> Result<(), CommandError> {
    if !capabilities().local_inventory {
        return Err(CommandError::inventory(Error::InvalidNotificationProfile(
            "Open the desktop app to manage notification profiles",
        )));
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub(super) async fn get_notification_profile_view(
    game_id: Option<NonZeroU32>,
    device: Option<String>,
    state: State<'_, AppState>,
) -> Result<NotificationProfileView, CommandError> {
    require_desktop()?;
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
    require_desktop()?;
    state
        .location
        .notification_profiles(PAGE_SIZE, after.as_deref())
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) fn get_notification_presets() -> Result<Vec<NotificationPresetChoices>, CommandError> {
    require_desktop()?;
    Ok(notification_presets())
}

/// Replace one scope's choices from an edited draft. Empty choices remove the profile.
#[tauri::command]
#[specta::specta]
pub(super) async fn save_notification_profile(
    game_id: Option<NonZeroU32>,
    device: Option<String>,
    choices: NotificationChoices,
    expected_updated_at: Option<String>,
    state: State<'_, AppState>,
) -> Result<NotificationProfileSave, CommandError> {
    require_desktop()?;
    let scope =
        NotificationScope::new(game_id, device.as_deref()).map_err(CommandError::inventory)?;
    state
        .location
        .replace_notification_profile(&scope, choices, expected_updated_at.as_deref())
        .await
        .map_err(CommandError::inventory)
}

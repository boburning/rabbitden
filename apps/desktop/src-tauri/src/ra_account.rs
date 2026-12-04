use rabbitden_core::RaAccountProfile;
use tauri::State;

use super::{AppState, CommandError};

#[tauri::command]
#[specta::specta]
pub(super) async fn get_selected_ra_profile(
    state: State<'_, AppState>,
) -> Result<Option<RaAccountProfile>, CommandError> {
    state
        .library()
        .await?
        .selected_ra_account()
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn find_ra_profile(
    state: State<'_, AppState>,
    identifier: String,
) -> Result<RaAccountProfile, CommandError> {
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    {
        state
            .location
            .find_ra_account_profile(&state.ra_web_api, &identifier)
            .await
            .map_err(CommandError::inventory)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = (state, identifier);
        Err(CommandError::inventory(
            rabbitden_core::Error::CredentialStoreUnavailable,
        ))
    }
}

#[tauri::command]
#[specta::specta]
pub(super) async fn select_ra_profile(
    state: State<'_, AppState>,
    account_ulid: Option<String>,
) -> Result<Option<RaAccountProfile>, CommandError> {
    state
        .library()
        .await?
        .select_ra_account(account_ulid.as_deref())
        .await
        .map_err(CommandError::inventory)
}

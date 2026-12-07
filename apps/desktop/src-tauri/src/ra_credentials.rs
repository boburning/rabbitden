use rabbitden_core::RaCredentialStatus;
use tauri::State;

use super::{AppState, CommandError};

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
use {rabbitden_core::ra_credentials::RaCredentialStore, zeroize::Zeroizing};

#[tauri::command]
#[specta::specta]
pub(super) async fn get_ra_credential_status(
    state: State<'_, AppState>,
) -> Result<RaCredentialStatus, CommandError> {
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    {
        RaCredentialStore::for_workspace(&state.location)
            .map_err(CommandError::inventory)?
            .status()
            .await
            .map_err(CommandError::inventory)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = state;
        Err(CommandError::inventory(
            rabbitden_core::Error::CredentialStoreUnavailable,
        ))
    }
}

#[tauri::command]
#[specta::specta]
pub(super) async fn store_ra_web_api_key(
    state: State<'_, AppState>,
    key: String,
) -> Result<RaCredentialStatus, CommandError> {
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    {
        let key = Zeroizing::new(key.into_bytes());
        RaCredentialStore::for_workspace(&state.location)
            .map_err(CommandError::inventory)?
            .store_web_api_key(key)
            .await
            .map_err(CommandError::inventory)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = (state, key);
        Err(CommandError::inventory(
            rabbitden_core::Error::CredentialStoreUnavailable,
        ))
    }
}

#[tauri::command]
#[specta::specta]
pub(super) async fn remove_ra_web_api_key(
    state: State<'_, AppState>,
) -> Result<RaCredentialStatus, CommandError> {
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    {
        RaCredentialStore::for_workspace(&state.location)
            .map_err(CommandError::inventory)?
            .remove_web_api_key()
            .await
            .map_err(CommandError::inventory)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = state;
        Err(CommandError::inventory(
            rabbitden_core::Error::CredentialStoreUnavailable,
        ))
    }
}

#[tauri::command]
#[specta::specta]
pub(super) async fn get_tracked_retroarch_status(
    state: State<'_, AppState>,
) -> Result<RaCredentialStatus, CommandError> {
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    {
        RaCredentialStore::for_workspace(&state.location)
            .map_err(CommandError::inventory)?
            .tracked_retroarch_status()
            .await
            .map_err(CommandError::inventory)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = state;
        Err(CommandError::inventory(
            rabbitden_core::Error::CredentialStoreUnavailable,
        ))
    }
}

#[tauri::command]
#[specta::specta]
pub(super) async fn set_up_tracked_retroarch(
    state: State<'_, AppState>,
    account_ulid: String,
    username: String,
    password: String,
) -> Result<RaCredentialStatus, CommandError> {
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    {
        let password = Zeroizing::new(password.into_bytes());
        state
            .location
            .set_up_tracked_retroarch(&state.ra_web_api, &account_ulid, &username, password)
            .await
            .map_err(CommandError::inventory)?;
        Ok(RaCredentialStatus::Stored)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = (state, account_ulid, username, password);
        Err(CommandError::inventory(
            rabbitden_core::Error::CredentialStoreUnavailable,
        ))
    }
}

#[tauri::command]
#[specta::specta]
pub(super) async fn remove_tracked_retroarch(
    state: State<'_, AppState>,
) -> Result<RaCredentialStatus, CommandError> {
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    {
        RaCredentialStore::for_workspace(&state.location)
            .map_err(CommandError::inventory)?
            .remove_tracked_retroarch()
            .await
            .map_err(CommandError::inventory)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = state;
        Err(CommandError::inventory(
            rabbitden_core::Error::CredentialStoreUnavailable,
        ))
    }
}

use serde::Serialize;
use specta::Type;
use tauri::State;

use super::{AppState, CommandError};

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(super) struct PpssppDesktopReceipt {
    completed: bool,
    cleanup_pending: bool,
    session: Option<PpssppDesktopSession>,
}

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
struct PpssppDesktopSession {
    version: &'static str,
    package_sha256: &'static str,
    homebrew_sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    archive_sha256: Option<String>,
    exit_code: Option<i32>,
}

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(super) struct PspHomebrewDesktopCheck {
    homebrew_sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    archive_sha256: Option<String>,
}

#[tauri::command]
#[specta::specta]
pub(super) async fn get_ppsspp_package_path(
    state: State<'_, AppState>,
) -> Result<Option<String>, CommandError> {
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    {
        let rabbitden_core::LibraryLocation::Channel(channel) = state.location else {
            return Ok(None);
        };
        #[cfg(windows)]
        let path = rabbitden_core::read_ppsspp_archive(channel).await;
        #[cfg(target_os = "linux")]
        let path = rabbitden_core::read_ppsspp_appimage(channel).await;
        path.map_err(CommandError::inventory)
    }
    #[cfg(not(all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    {
        let _ = state;
        Ok(None)
    }
}

#[tauri::command]
#[specta::specta]
pub(super) async fn save_ppsspp_package_path(
    state: State<'_, AppState>,
    package_path: String,
) -> Result<Option<String>, CommandError> {
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    {
        let rabbitden_core::LibraryLocation::Channel(channel) = state.location else {
            return Ok(None);
        };
        #[cfg(windows)]
        let saved = rabbitden_core::save_ppsspp_archive(channel, package_path).await;
        #[cfg(target_os = "linux")]
        let saved = rabbitden_core::save_ppsspp_appimage(channel, package_path.into()).await;
        saved.map(Some).map_err(CommandError::inventory)
    }
    #[cfg(not(all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    {
        let _ = (state, package_path);
        Ok(None)
    }
}

#[tauri::command]
#[specta::specta]
pub(super) async fn check_psp_homebrew(
    state: State<'_, AppState>,
    copy_id: String,
    source_sha256: String,
) -> Result<Option<PspHomebrewDesktopCheck>, CommandError> {
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    {
        state
            .library()
            .await?
            .inspect_selected_psp_homebrew(&copy_id, &source_sha256)
            .await
            .map(|inspection| {
                Some(PspHomebrewDesktopCheck {
                    homebrew_sha256: inspection.sha256,
                    archive_sha256: inspection.archive_sha256,
                })
            })
            .map_err(CommandError::inventory)
    }
    #[cfg(not(all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    {
        let _ = (state, copy_id, source_sha256);
        Ok(None)
    }
}

#[tauri::command]
#[specta::specta]
pub(super) async fn play_psp_homebrew(
    state: State<'_, AppState>,
    copy_id: String,
    source_sha256: String,
    package_path: String,
) -> Result<Option<PpssppDesktopReceipt>, CommandError> {
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    {
        use rabbitden_core::{LibraryLocation, PpssppSessionResult};
        use std::path::Path;

        let LibraryLocation::Channel(_channel) = state.location else {
            return Ok(None);
        };
        let library = state.library().await?;
        let package = Path::new(&package_path);
        #[cfg(windows)]
        let result = rabbitden_core::play_ppsspp_homebrew(
            library,
            &copy_id,
            Some(&source_sha256),
            package,
            Some(_channel),
            std::future::pending(),
        )
        .await
        .map_err(CommandError::inventory)?;
        #[cfg(target_os = "linux")]
        let Some(result) = rabbitden_core::play_managed_ppsspp_homebrew(
            library,
            &copy_id,
            Some(&source_sha256),
            package,
            &state.ppsspp_play,
        )
        .await
        .map_err(CommandError::inventory)?
        else {
            return Ok(None);
        };
        let completed = result.completed();
        let (cleanup_pending, session) = match result {
            PpssppSessionResult::ProcessExited { receipt } => (
                receipt.cleanup_warning.is_some(),
                Some(PpssppDesktopSession {
                    version: receipt.build.version,
                    package_sha256: receipt.build.bundle_sha256,
                    homebrew_sha256: receipt.content.sha256,
                    archive_sha256: receipt.content.archive_sha256,
                    exit_code: receipt.exit_code,
                }),
            ),
            PpssppSessionResult::Interrupted => (false, None),
        };
        Ok(Some(PpssppDesktopReceipt {
            completed,
            cleanup_pending,
            session,
        }))
    }
    #[cfg(not(all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    {
        let _ = (state, copy_id, source_sha256, package_path);
        Ok(None)
    }
}

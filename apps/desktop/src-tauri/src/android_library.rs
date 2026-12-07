use super::{AppState, CommandError};
use rabbitden_core::{
    AndroidNesCheck, AndroidPspHomebrewCheck, AndroidRaHashPageImport, ErrorCode, RaIdentity,
};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::State;

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(super) struct AndroidFolder {
    id: String,
    display_name: Option<String>,
    completed_at: Option<String>,
}

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
struct AndroidFile {
    document_id: Vec<u16>,
    display_name: String,
    declared_size: Option<String>,
}

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(super) struct AndroidFiles {
    files: Vec<AndroidFile>,
    next_cursor: Option<String>,
}

#[derive(Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(super) struct AndroidNesExportRequest {
    root_id: String,
    document_id: Vec<u16>,
    source_sha256: String,
    capture_sha256: String,
    page_game_id: u32,
}

#[derive(Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(super) struct AndroidPspCopyRequest {
    root_id: String,
    document_id: Vec<u16>,
    source_sha256: String,
}

#[derive(Deserialize, Serialize, Type)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub(super) enum AndroidCopyExport {
    Cancelled,
    Busy,
    CopyUnavailable,
    CopyChanged,
    ListingChanged,
    PreparationFailed,
    DestinationUnavailable,
    DestinationUnverified,
    Exported {
        display_name: String,
        size_bytes: u32,
        sha256: String,
    },
}

#[derive(Deserialize, Serialize, Type)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(super) enum AndroidPspHandoff {
    Busy,
    CopyUnavailable,
    CopyChanged,
    PreparationFailed,
    EmulatorUnavailable,
    EmulatorUnqualified,
    HandoffFailed,
    HandoffRequested,
}

fn android_error(message: &str) -> CommandError {
    CommandError::Application {
        code: ErrorCode::FilesystemError,
        message: message.into(),
        recording_code: None,
    }
}

#[tauri::command]
#[specta::specta]
pub(super) async fn get_android_folders(
    state: State<'_, AppState>,
) -> Result<Vec<AndroidFolder>, CommandError> {
    #[cfg(all(target_os = "android", feature = "desktop-runtime"))]
    {
        Ok(state
            .library()
            .await?
            .android_inventory_folders()
            .await
            .map_err(CommandError::inventory)?
            .into_iter()
            .map(|root| AndroidFolder {
                id: root.id,
                display_name: root.display_name,
                completed_at: root.completed_at,
            })
            .collect())
    }
    #[cfg(not(all(target_os = "android", feature = "desktop-runtime")))]
    {
        let _ = state;
        Err(android_error(
            "This device does not support Android folders.",
        ))
    }
}

#[tauri::command]
#[specta::specta]
pub(super) async fn check_android_folder_access(
    root_id: String,
    state: State<'_, AppState>,
) -> Result<bool, CommandError> {
    #[cfg(all(target_os = "android", feature = "desktop-runtime"))]
    {
        let address = state
            .library()
            .await?
            .android_tree_address(&root_id)
            .await
            .map_err(CommandError::inventory)?;
        // Android asks the provider to cancel after four seconds. A provider can
        // still leave the mobile call pending, so bound the command response too.
        tokio::time::timeout(
            std::time::Duration::from_secs(6),
            state.android_library.folder_access(&address),
        )
        .await
        .map_err(|_| android_error("Android did not finish checking folder access."))?
        .map_err(|_| android_error("Could not check Android folder access."))
    }
    #[cfg(not(all(target_os = "android", feature = "desktop-runtime")))]
    {
        let _ = (root_id, state);
        Err(android_error(
            "This device does not support Android folders.",
        ))
    }
}

#[tauri::command]
#[specta::specta]
pub(super) async fn get_android_files(
    root_id: String,
    cursor: Option<String>,
    state: State<'_, AppState>,
) -> Result<AndroidFiles, CommandError> {
    let page = state
        .library()
        .await?
        .android_inventory_page(&root_id, 50, cursor.as_deref())
        .await
        .map_err(CommandError::inventory)?;
    Ok(AndroidFiles {
        files: page
            .files
            .into_iter()
            .map(|file| AndroidFile {
                document_id: file.document_id,
                display_name: file.display_name,
                declared_size: file.declared_size.map(|size| size.to_string()),
            })
            .collect(),
        next_cursor: page.next_cursor,
    })
}

#[tauri::command]
#[specta::specta]
pub(super) async fn check_android_nes(
    root_id: String,
    document_id: Vec<u16>,
    state: State<'_, AppState>,
) -> Result<AndroidNesCheck, CommandError> {
    #[cfg(all(target_os = "android", feature = "desktop-runtime"))]
    {
        let library = state.library().await?;
        let path = library
            .database_path()
            .to_str()
            .ok_or_else(|| android_error("Could not open the Android Library."))?;
        let Some(address) = library
            .android_nes_address(&root_id, &document_id)
            .await
            .map_err(CommandError::inventory)?
        else {
            return Ok(AndroidNesCheck::CopyUnavailable);
        };
        state
            .android_library
            .check_nes(path, &root_id, &address, &document_id)
            .await
            .map_err(|_| {
                android_error("Could not read this Android cartridge. Try checking it again.")
            })
    }
    #[cfg(not(all(target_os = "android", feature = "desktop-runtime")))]
    {
        let _ = (root_id, document_id, state);
        Err(android_error(
            "This device does not support Android folders.",
        ))
    }
}

#[tauri::command]
#[specta::specta]
pub(super) async fn check_android_psp_homebrew(
    root_id: String,
    document_id: Vec<u16>,
    state: State<'_, AppState>,
) -> Result<AndroidPspHomebrewCheck, CommandError> {
    #[cfg(all(target_os = "android", feature = "desktop-runtime"))]
    {
        let library = state.library().await?;
        let path = library
            .database_path()
            .to_str()
            .ok_or_else(|| android_error("Could not open the Android Library."))?;
        let Some((address, revision)) = library
            .android_psp_homebrew_address(&root_id, &document_id)
            .await
            .map_err(CommandError::inventory)?
        else {
            return Ok(AndroidPspHomebrewCheck::CopyUnavailable);
        };
        state
            .android_library
            .check_psp_homebrew(path, &root_id, &address, &document_id, revision)
            .await
            .map_err(|_| android_error("Could not read this PSP package. Try checking it again."))
    }
    #[cfg(not(all(target_os = "android", feature = "desktop-runtime")))]
    {
        let _ = (root_id, document_id, state);
        Err(android_error(
            "This device does not support Android folders.",
        ))
    }
}

#[tauri::command]
#[specta::specta]
pub(super) async fn get_android_nes_check(
    root_id: String,
    document_id: Vec<u16>,
    state: State<'_, AppState>,
) -> Result<Option<RaIdentity>, CommandError> {
    state
        .library()
        .await?
        .android_nes_identity(&root_id, &document_id)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn import_android_ra_hash_page(
    root_id: String,
    document_id: Vec<u16>,
    captured_at: String,
    state: State<'_, AppState>,
) -> Result<AndroidRaHashPageImport, CommandError> {
    #[cfg(all(target_os = "android", feature = "desktop-runtime"))]
    {
        let library = state.library().await?;
        let path = library
            .database_path()
            .to_str()
            .ok_or_else(|| android_error("Could not open the Android Library."))?;
        let Some(address) = library
            .android_hash_page_address(&root_id, &document_id)
            .await
            .map_err(CommandError::inventory)?
        else {
            return Ok(AndroidRaHashPageImport::CopyUnavailable);
        };
        state
            .android_library
            .import_hash_page(path, &root_id, &address, &document_id, &captured_at)
            .await
            .map_err(|_| {
                android_error("Could not read the saved hash page. Try importing it again.")
            })
    }
    #[cfg(not(all(target_os = "android", feature = "desktop-runtime")))]
    {
        let _ = (root_id, document_id, captured_at, state);
        Err(android_error(
            "This device does not support Android folders.",
        ))
    }
}

#[tauri::command]
#[specta::specta]
pub(super) async fn export_android_psp_copy(
    request: AndroidPspCopyRequest,
    state: State<'_, AppState>,
) -> Result<AndroidCopyExport, CommandError> {
    let AndroidPspCopyRequest {
        root_id,
        document_id,
        source_sha256,
    } = request;
    #[cfg(all(target_os = "android", feature = "desktop-runtime"))]
    {
        let library = state.library().await?;
        let Some((address, revision)) = library
            .android_psp_homebrew_address(&root_id, &document_id)
            .await
            .map_err(CommandError::inventory)?
        else {
            return Ok(AndroidCopyExport::CopyUnavailable);
        };
        let path = library
            .database_path()
            .to_str()
            .ok_or_else(|| android_error("Could not open the Android Library."))?;
        state
            .android_library
            .export_psp(tauri_plugin_android_library::VerifiedPspRequest {
                database_path: path,
                root_id: &root_id,
                authority: &address.authority,
                tree_document_id: &address.document_id,
                document_id: &document_id,
                source_sha256: &source_sha256,
                inventory_revision: revision,
            })
            .await
            .map_err(|_| android_error("Could not save the verified PSP package."))
    }
    #[cfg(not(all(target_os = "android", feature = "desktop-runtime")))]
    {
        let _ = (root_id, document_id, source_sha256, state);
        Err(android_error(
            "This device does not support Android folders.",
        ))
    }
}

#[tauri::command]
#[specta::specta]
pub(super) async fn open_android_psp_in_ppsspp(
    request: AndroidPspCopyRequest,
    state: State<'_, AppState>,
) -> Result<AndroidPspHandoff, CommandError> {
    let AndroidPspCopyRequest {
        root_id,
        document_id,
        source_sha256,
    } = request;
    #[cfg(all(target_os = "android", feature = "desktop-runtime"))]
    {
        let library = state.library().await?;
        let Some((address, revision)) = library
            .android_psp_homebrew_address(&root_id, &document_id)
            .await
            .map_err(CommandError::inventory)?
        else {
            return Ok(AndroidPspHandoff::CopyUnavailable);
        };
        let path = library
            .database_path()
            .to_str()
            .ok_or_else(|| android_error("Could not open the Android Library."))?;
        state
            .android_library
            .open_psp_in_ppsspp(tauri_plugin_android_library::VerifiedPspRequest {
                database_path: path,
                root_id: &root_id,
                authority: &address.authority,
                tree_document_id: &address.document_id,
                document_id: &document_id,
                source_sha256: &source_sha256,
                inventory_revision: revision,
            })
            .await
            .map_err(|_| android_error("Could not open the verified PSP package in PPSSPP."))
    }
    #[cfg(not(all(target_os = "android", feature = "desktop-runtime")))]
    {
        let _ = (root_id, document_id, source_sha256, state);
        Err(android_error(
            "This device does not support Android folders.",
        ))
    }
}

#[tauri::command]
#[specta::specta]
pub(super) async fn export_android_nes_copy(
    request: AndroidNesExportRequest,
    state: State<'_, AppState>,
) -> Result<AndroidCopyExport, CommandError> {
    #[cfg(all(target_os = "android", feature = "desktop-runtime"))]
    {
        use rabbitden_core::RaIdentityState;

        let library = state.library().await?;
        let Some(address) = library
            .android_nes_address(&request.root_id, &request.document_id)
            .await
            .map_err(CommandError::inventory)?
        else {
            return Ok(AndroidCopyExport::CopyUnavailable);
        };
        let Some(identity) = library
            .android_nes_identity(&request.root_id, &request.document_id)
            .await
            .map_err(CommandError::inventory)?
        else {
            return Ok(AndroidCopyExport::CopyUnavailable);
        };
        if identity
            .observation
            .is_none_or(|observed| observed.file_sha256 != request.source_sha256)
        {
            return Ok(AndroidCopyExport::CopyChanged);
        }
        if !matches!(
            identity.state,
            RaIdentityState::ListedCompatible { listing }
                if listing.page_game_id == request.page_game_id
                    && listing.capture_sha256 == request.capture_sha256
        ) {
            return Ok(AndroidCopyExport::ListingChanged);
        }
        let path = library
            .database_path()
            .to_str()
            .ok_or_else(|| android_error("Could not open the Android Library."))?;
        state
            .android_library
            .export_nes(tauri_plugin_android_library::NesExportRequest {
                database_path: path,
                root_id: &request.root_id,
                authority: &address.authority,
                tree_document_id: &address.document_id,
                document_id: &request.document_id,
                source_sha256: &request.source_sha256,
                capture_sha256: &request.capture_sha256,
                page_game_id: request.page_game_id,
            })
            .await
            .map_err(|_| android_error("Could not save a verified cartridge copy."))
    }
    #[cfg(not(all(target_os = "android", feature = "desktop-runtime")))]
    {
        let AndroidNesExportRequest {
            root_id,
            document_id,
            source_sha256,
            capture_sha256,
            page_game_id,
        } = request;
        let _ = (
            root_id,
            document_id,
            source_sha256,
            capture_sha256,
            page_game_id,
            state,
        );
        Err(android_error(
            "This device does not support Android folders.",
        ))
    }
}

#[tauri::command]
#[specta::specta]
pub(super) async fn pick_android_folder(
    state: State<'_, AppState>,
) -> Result<Option<String>, CommandError> {
    #[cfg(all(target_os = "android", feature = "desktop-runtime"))]
    {
        let path = state
            .library()
            .await?
            .database_path()
            .to_str()
            .ok_or_else(|| android_error("Could not open the Android Library."))?;
        state
            .android_library
            .pick_folder(path)
            .await
            .map(|folder| folder.root_id)
            .map_err(|_| android_error("Could not read the Android folder."))
    }
    #[cfg(not(all(target_os = "android", feature = "desktop-runtime")))]
    {
        let _ = state;
        Err(android_error(
            "This device does not support Android folders.",
        ))
    }
}

#[tauri::command]
#[specta::specta]
pub(super) async fn rescan_android_folder(
    root_id: String,
    state: State<'_, AppState>,
) -> Result<Option<String>, CommandError> {
    scan_registered_android_folder(&root_id, &state, false).await
}

#[tauri::command]
#[specta::specta]
pub(super) async fn reconnect_android_folder(
    root_id: String,
    state: State<'_, AppState>,
) -> Result<Option<String>, CommandError> {
    scan_registered_android_folder(&root_id, &state, true).await
}

async fn scan_registered_android_folder(
    root_id: &str,
    state: &AppState,
    reconnect: bool,
) -> Result<Option<String>, CommandError> {
    #[cfg(all(target_os = "android", feature = "desktop-runtime"))]
    {
        let library = state.library().await?;
        let path = library
            .database_path()
            .to_str()
            .ok_or_else(|| android_error("Could not open the Android Library."))?;
        let address = library
            .android_tree_address(root_id)
            .await
            .map_err(CommandError::inventory)?;
        state
            .android_library
            .scan_registered_folder(path, root_id, &address, reconnect)
            .await
            .map(|folder| folder.root_id)
            .map_err(|_| {
                android_error(if reconnect {
                    "Could not reconnect the Android folder."
                } else {
                    "Could not rescan the Android folder."
                })
            })
    }
    #[cfg(not(all(target_os = "android", feature = "desktop-runtime")))]
    {
        let _ = (root_id, state, reconnect);
        Err(android_error(
            "This device does not support Android folders.",
        ))
    }
}

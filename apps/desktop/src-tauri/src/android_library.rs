use super::{AppState, CommandError};
use rabbitden_core::{AndroidNesCheck, AndroidRaHashPageImport, ErrorCode, RaIdentity};
use serde::Serialize;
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
        state
            .android_library
            .folder_access(&address)
            .await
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

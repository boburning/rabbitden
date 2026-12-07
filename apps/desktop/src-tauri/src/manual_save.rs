use super::{AppState, CommandError};
use rabbitden_core::{
    SaveHistoryPage, SaveHistorySelection, SaveRestore, SaveSnapshot, SaveSnapshotComparison,
    SaveSnapshotPage, capabilities,
};
use std::path::Path;
use tauri::State;

#[tauri::command]
#[specta::specta]
pub(crate) async fn snapshot_selected_save(
    state: State<'_, AppState>,
    copy_id: String,
    copy_sha256: String,
    path: String,
) -> Result<Option<SaveSnapshot>, CommandError> {
    if !capabilities().local_inventory {
        return Ok(None);
    }
    state
        .library()
        .await?
        .snapshot_selected_save(&copy_id, &copy_sha256, Path::new(&path))
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn get_save_history(
    state: State<'_, AppState>,
    before: Option<String>,
) -> Result<Option<SaveHistoryPage>, CommandError> {
    if !capabilities().local_inventory {
        return Ok(None);
    }
    state
        .library()
        .await?
        .save_history(before.as_deref())
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn get_save_history_selection(
    state: State<'_, AppState>,
    snapshot_id: String,
) -> Result<Option<SaveHistorySelection>, CommandError> {
    if !capabilities().local_inventory {
        return Ok(None);
    }
    state
        .library()
        .await?
        .save_history_selection(&snapshot_id)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn compare_save_history(
    state: State<'_, AppState>,
    first_id: String,
    second_id: String,
) -> Result<Option<SaveSnapshotComparison>, CommandError> {
    if !capabilities().local_inventory {
        return Ok(None);
    }
    state
        .library()
        .await?
        .compare_saved_snapshots(&first_id, &second_id)
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn get_manual_save_snapshots(
    state: State<'_, AppState>,
    copy_id: String,
    before: Option<String>,
) -> Result<SaveSnapshotPage, CommandError> {
    if !capabilities().local_inventory {
        return Ok(SaveSnapshotPage::default());
    }
    state
        .library()
        .await?
        .manual_save_snapshots(&copy_id, before.as_deref())
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn export_manual_save_snapshot(
    state: State<'_, AppState>,
    copy_id: String,
    snapshot_id: String,
    destination: String,
) -> Result<Option<SaveRestore>, CommandError> {
    if !capabilities().local_inventory {
        return Ok(None);
    }
    state
        .library()
        .await?
        .restore_manual_save_snapshot(&copy_id, &snapshot_id, Path::new(&destination))
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

use super::CommandError;
use rabbitden_core::{
    SaveComparison, SaveRestore, capabilities, copy_reviewed_restored_save, verify_restored_save,
};
use std::path::Path;

#[tauri::command]
#[specta::specta]
pub(crate) async fn verify_save_handoff(
    receipt: String,
    source: String,
) -> Result<Option<SaveComparison>, CommandError> {
    if !capabilities().local_inventory {
        return Ok(None);
    }
    verify_restored_save(Path::new(&receipt), Path::new(&source))
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn keep_save_handoff_copy(
    receipt: String,
    source: String,
    reviewed: SaveComparison,
    destination: String,
) -> Result<Option<SaveRestore>, CommandError> {
    if !capabilities().local_inventory {
        return Ok(None);
    }
    copy_reviewed_restored_save(
        Path::new(&receipt),
        Path::new(&source),
        Path::new(&destination),
        reviewed,
    )
    .await
    .map(Some)
    .map_err(CommandError::inventory)
}

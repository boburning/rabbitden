use rabbitden_core::{RaNesPatchResult, RaNesPatchReview};
use std::path::Path;
use tauri::State;

use crate::{AppState, CommandError};

pub(crate) fn supported() -> bool {
    cfg!(all(windows, target_arch = "x86_64"))
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn review_nes_patch(
    state: State<'_, AppState>,
    copy_id: String,
    source_sha256: String,
    page_game_id: u32,
    patch: String,
) -> Result<RaNesPatchResult, CommandError> {
    if !supported() {
        return Ok(RaNesPatchResult::UnsupportedPlatform);
    }
    state
        .library()
        .await?
        .review_nes_patch(&copy_id, &source_sha256, page_game_id, Path::new(&patch))
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn save_reviewed_nes_patch(
    state: State<'_, AppState>,
    review: RaNesPatchReview,
    patch: String,
    destination: String,
) -> Result<RaNesPatchResult, CommandError> {
    if !supported() {
        return Ok(RaNesPatchResult::UnsupportedPlatform);
    }
    state
        .library()
        .await?
        .save_reviewed_nes_patch(review, Path::new(&patch), Path::new(&destination))
        .await
        .map_err(CommandError::inventory)
}

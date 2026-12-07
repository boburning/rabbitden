use rabbitden_core::{
    CopyRelink, ErrorCode, RaCatalogPatchReview, RaCatalogPatchReviewResult, RaNesPatchResult,
    RaNesPatchReview, RaPreparation, RaPreparedCopyHistoryCursor, RaPreparedCopyHistoryPage,
    RaPreparedCopyOpen, RaPreparedCopyOpenRequest, RaPreparedCopyRecoveryInput,
    RaPreparedReceiptExport, RaPreparedVerificationState, RaSavedPreparedCopyStatus,
    RaSavedPreparedRelink, capabilities, verify_prepared_copy_with_limit_overrides,
};
use std::path::Path;
use tauri::State;

use crate::{AppState, CommandError};

pub(crate) fn supported() -> bool {
    cfg!(all(
        any(target_os = "linux", windows),
        target_arch = "x86_64"
    ))
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn save_verified_nes_copy(
    state: State<'_, AppState>,
    copy_id: String,
    source_sha256: String,
    page_game_id: u32,
    listing_capture_sha256: String,
    destination: String,
) -> Result<Option<RaPreparation>, CommandError> {
    if !supported() {
        return Ok(None);
    }
    state
        .library()
        .await?
        .prepare_reviewed_nes_copy(
            &copy_id,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            Path::new(&destination),
        )
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn save_verified_game_boy_copy(
    state: State<'_, AppState>,
    copy_id: String,
    source_sha256: String,
    page_game_id: u32,
    listing_capture_sha256: String,
    destination: String,
) -> Result<Option<RaPreparation>, CommandError> {
    if !supported() {
        return Ok(None);
    }
    state
        .library()
        .await?
        .prepare_reviewed_game_boy_copy(
            &copy_id,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            Path::new(&destination),
        )
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn save_verified_game_boy_color_copy(
    state: State<'_, AppState>,
    copy_id: String,
    source_sha256: String,
    page_game_id: u32,
    listing_capture_sha256: String,
    destination: String,
) -> Result<Option<RaPreparation>, CommandError> {
    if !supported() {
        return Ok(None);
    }
    state
        .library()
        .await?
        .prepare_reviewed_game_boy_color_copy(
            &copy_id,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            Path::new(&destination),
        )
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn save_verified_game_boy_advance_copy(
    state: State<'_, AppState>,
    copy_id: String,
    source_sha256: String,
    page_game_id: u32,
    listing_capture_sha256: String,
    destination: String,
) -> Result<Option<RaPreparation>, CommandError> {
    if !supported() {
        return Ok(None);
    }
    state
        .library()
        .await?
        .prepare_reviewed_game_boy_advance_copy(
            &copy_id,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            Path::new(&destination),
        )
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn save_verified_super_nintendo_copy(
    state: State<'_, AppState>,
    copy_id: String,
    source_sha256: String,
    page_game_id: u32,
    listing_capture_sha256: String,
    destination: String,
) -> Result<Option<RaPreparation>, CommandError> {
    if !supported() {
        return Ok(None);
    }
    state
        .library()
        .await?
        .prepare_reviewed_super_nintendo_copy(
            &copy_id,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            Path::new(&destination),
        )
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn save_verified_nintendo_64_copy(
    state: State<'_, AppState>,
    copy_id: String,
    source_sha256: String,
    page_game_id: u32,
    listing_capture_sha256: String,
    destination: String,
) -> Result<Option<RaPreparation>, CommandError> {
    if !supported() {
        return Ok(None);
    }
    state
        .library()
        .await?
        .prepare_reviewed_nintendo_64_copy(
            &copy_id,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            Path::new(&destination),
        )
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn save_verified_mega_drive_copy(
    state: State<'_, AppState>,
    copy_id: String,
    source_sha256: String,
    page_game_id: u32,
    listing_capture_sha256: String,
    destination: String,
) -> Result<Option<RaPreparation>, CommandError> {
    if !supported() {
        return Ok(None);
    }
    state
        .library()
        .await?
        .prepare_reviewed_mega_drive_copy(
            &copy_id,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            Path::new(&destination),
        )
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn save_verified_master_system_or_game_gear_copy(
    state: State<'_, AppState>,
    extension: String,
    copy_id: String,
    source_sha256: String,
    page_game_id: u32,
    listing_capture_sha256: String,
    destination: String,
) -> Result<Option<RaPreparation>, CommandError> {
    if !supported() {
        return Ok(None);
    }
    state
        .library()
        .await?
        .prepare_reviewed_master_system_or_game_gear_copy(
            &extension,
            &copy_id,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            Path::new(&destination),
        )
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn save_verified_sega_32x_or_sg1000_copy(
    state: State<'_, AppState>,
    extension: String,
    copy_id: String,
    source_sha256: String,
    page_game_id: u32,
    listing_capture_sha256: String,
    destination: String,
) -> Result<Option<RaPreparation>, CommandError> {
    if !supported() {
        return Ok(None);
    }
    state
        .library()
        .await?
        .prepare_reviewed_sega_32x_or_sg1000_copy(
            &extension,
            &copy_id,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            Path::new(&destination),
        )
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn save_verified_atari_copy(
    state: State<'_, AppState>,
    extension: String,
    copy_id: String,
    source_sha256: String,
    page_game_id: u32,
    listing_capture_sha256: String,
    destination: String,
) -> Result<Option<RaPreparation>, CommandError> {
    if !supported() {
        return Ok(None);
    }
    state
        .library()
        .await?
        .prepare_reviewed_atari_copy(
            &extension,
            &copy_id,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            Path::new(&destination),
        )
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn save_verified_pocket_or_wonderswan_copy(
    state: State<'_, AppState>,
    extension: String,
    copy_id: String,
    source_sha256: String,
    page_game_id: u32,
    listing_capture_sha256: String,
    destination: String,
) -> Result<Option<RaPreparation>, CommandError> {
    if !supported() {
        return Ok(None);
    }
    state
        .library()
        .await?
        .prepare_reviewed_pocket_or_wonderswan_copy(
            &extension,
            &copy_id,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            Path::new(&destination),
        )
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn save_verified_virtual_boy_or_pokemon_mini_copy(
    state: State<'_, AppState>,
    extension: String,
    copy_id: String,
    source_sha256: String,
    page_game_id: u32,
    listing_capture_sha256: String,
    destination: String,
) -> Result<Option<RaPreparation>, CommandError> {
    if !supported() {
        return Ok(None);
    }
    state
        .library()
        .await?
        .prepare_reviewed_virtual_boy_or_pokemon_mini_copy(
            &extension,
            &copy_id,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            Path::new(&destination),
        )
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn save_verified_nintendo_ds_copy(
    state: State<'_, AppState>,
    dsi: bool,
    copy_id: String,
    source_sha256: String,
    page_game_id: u32,
    listing_capture_sha256: String,
    destination: String,
) -> Result<Option<RaPreparation>, CommandError> {
    if !supported() {
        return Ok(None);
    }
    state
        .library()
        .await?
        .prepare_reviewed_nintendo_ds_copy(
            dsi,
            &copy_id,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            Path::new(&destination),
        )
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn save_verified_dedicated_cartridge_copy(
    state: State<'_, AppState>,
    extension: String,
    copy_id: String,
    source_sha256: String,
    page_game_id: u32,
    listing_capture_sha256: String,
    destination: String,
) -> Result<Option<RaPreparation>, CommandError> {
    if !supported() {
        return Ok(None);
    }
    state
        .library()
        .await?
        .prepare_reviewed_dedicated_desktop_copy(
            &extension,
            &copy_id,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            Path::new(&destination),
        )
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn save_verified_famicom_disk_copy(
    state: State<'_, AppState>,
    copy_id: String,
    source_sha256: String,
    page_game_id: u32,
    listing_capture_sha256: String,
    destination: String,
) -> Result<Option<RaPreparation>, CommandError> {
    if !supported() {
        return Ok(None);
    }
    state
        .library()
        .await?
        .prepare_reviewed_famicom_disk_copy(
            &copy_id,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            Path::new(&destination),
        )
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn export_prepared_copy_receipt(
    state: State<'_, AppState>,
    receipt_json: String,
    destination: String,
) -> Result<Option<RaPreparedReceiptExport>, CommandError> {
    if !supported() {
        return Ok(None);
    }
    state
        .library()
        .await?
        .export_prepared_copy_receipt(receipt_json, Path::new(&destination))
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn open_prepared_copy_receipt(
    state: State<'_, AppState>,
    receipt: String,
    source_copy_id: String,
    source_sha256: String,
) -> Result<Option<RaPreparedCopyOpen>, CommandError> {
    if !supported() {
        return Ok(None);
    }
    state
        .library()
        .await?
        .open_prepared_copy_receipt(Path::new(&receipt), &source_copy_id, &source_sha256)
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn get_prepared_copy_history(
    state: State<'_, AppState>,
    source_copy_id: String,
    before: Option<RaPreparedCopyHistoryCursor>,
) -> Result<Option<RaPreparedCopyHistoryPage>, CommandError> {
    if !supported() {
        return Ok(None);
    }
    state
        .library()
        .await?
        .prepared_copy_history(&source_copy_id, before)
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn get_saved_prepared_copy_status(
    state: State<'_, AppState>,
    source_copy_id: String,
    output: String,
) -> Result<Option<RaSavedPreparedCopyStatus>, CommandError> {
    if !supported() {
        return Ok(None);
    }
    state
        .location
        .saved_prepared_copy_status(&source_copy_id, &output)
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn relink_saved_prepared_copy(
    state: State<'_, AppState>,
    review: RaSavedPreparedRelink,
    path: String,
) -> Result<Option<CopyRelink>, CommandError> {
    if !supported() {
        return Ok(None);
    }
    state
        .library()
        .await?
        .relink_saved_prepared_copy(review, path.into())
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn open_saved_prepared_copy(
    state: State<'_, AppState>,
    source_copy_id: String,
    source_sha256: String,
    output: String,
) -> Result<Option<RaPreparedCopyOpen>, CommandError> {
    if !supported() {
        return Ok(None);
    }
    state
        .library()
        .await?
        .open_saved_prepared_copy(&source_copy_id, &source_sha256, &output)
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn rebuild_saved_prepared_copy(
    state: State<'_, AppState>,
    source_copy_id: String,
    source_sha256: String,
    output: String,
    input: RaPreparedCopyRecoveryInput,
) -> Result<Option<RaPreparation>, CommandError> {
    if !supported() {
        return Ok(None);
    }
    state
        .library()
        .await?
        .rebuild_saved_prepared_copy(&source_copy_id, &source_sha256, &output, input)
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn verify_prepared_copy_receipt(
    receipt: String,
    candidate: String,
) -> Result<RaPreparedVerificationState, CommandError> {
    if !capabilities().local_inventory {
        return Err(CommandError::Application {
            code: ErrorCode::FilesystemError,
            message: "Open the desktop app to verify a preparation receipt.".into(),
            recording_code: None,
        });
    }
    verify_prepared_copy_with_limit_overrides(
        Path::new(&receipt),
        Path::new(&candidate),
        Default::default(),
    )
    .await
    .map(|verification| verification.state)
    .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn review_catalog_patch(
    state: State<'_, AppState>,
    copy_id: String,
    source_sha256: String,
    system_id: u32,
    page_game_id: u32,
    target_ra_hash: Option<String>,
) -> Result<Option<RaCatalogPatchReviewResult>, CommandError> {
    #[cfg(all(any(target_os = "linux", windows), target_arch = "x86_64"))]
    {
        state
            .library()
            .await?
            .review_catalog_patch(
                &copy_id,
                &source_sha256,
                system_id,
                page_game_id,
                target_ra_hash.as_deref(),
            )
            .await
            .map(Some)
            .map_err(CommandError::inventory)
    }
    #[cfg(not(all(any(target_os = "linux", windows), target_arch = "x86_64")))]
    {
        let _ = (
            state,
            copy_id,
            source_sha256,
            system_id,
            page_game_id,
            target_ra_hash,
        );
        Ok(None)
    }
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn save_reviewed_catalog_patch(
    state: State<'_, AppState>,
    review: RaCatalogPatchReview,
    destination: String,
) -> Result<Option<RaPreparation>, CommandError> {
    #[cfg(all(any(target_os = "linux", windows), target_arch = "x86_64"))]
    {
        state
            .library()
            .await?
            .prepare_reviewed_catalog_patch(review, Path::new(&destination))
            .await
            .map(Some)
            .map_err(CommandError::inventory)
    }
    #[cfg(not(all(any(target_os = "linux", windows), target_arch = "x86_64")))]
    {
        let _ = (state, review, destination);
        Ok(None)
    }
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn open_prepared_catalog_copy(
    state: State<'_, AppState>,
    request: RaPreparedCopyOpenRequest,
) -> Result<Option<RaPreparedCopyOpen>, CommandError> {
    if !supported() {
        return Ok(None);
    }
    state
        .library()
        .await?
        .open_desktop_prepared_ra_copy(request)
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn review_nes_patch(
    state: State<'_, AppState>,
    copy_id: String,
    source_sha256: String,
    page_game_id: u32,
    patch: String,
    ips_source_sha256: Option<String>,
) -> Result<RaNesPatchResult, CommandError> {
    if !supported() {
        return Ok(RaNesPatchResult::UnsupportedPlatform);
    }
    state
        .library()
        .await?
        .review_nes_patch(
            &copy_id,
            &source_sha256,
            page_game_id,
            Path::new(&patch),
            ips_source_sha256.as_deref(),
        )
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

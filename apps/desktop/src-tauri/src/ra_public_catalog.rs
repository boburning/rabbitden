use crate::{AppState, CommandError};
use rabbitden_core::{
    RaCatalogAchievementFilter, RaHashPageReview, RaPublicCatalogBrowsePage,
    RaPublicCatalogComparison, RaPublicCatalogRequest, RaPublicCatalogSystems,
};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::State;

#[tauri::command]
#[specta::specta]
pub(crate) async fn get_ra_public_catalog_systems(
    after: Option<u32>,
    state: State<'_, AppState>,
) -> Result<RaPublicCatalogSystems, CommandError> {
    state
        .library()
        .await?
        .ra_public_catalog_systems(after)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn get_ra_public_catalog_page(
    request: RaPublicCatalogRequest,
    state: State<'_, AppState>,
) -> Result<Option<RaPublicCatalogBrowsePage>, CommandError> {
    state
        .library()
        .await?
        .ra_public_catalog_browse_page(request)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn get_ra_public_catalog_comparison(
    system_id: u32,
    game_ids: Vec<u32>,
    state: State<'_, AppState>,
) -> Result<Option<RaPublicCatalogComparison>, CommandError> {
    state
        .library()
        .await?
        .compare_ra_public_catalog_games(system_id, &game_ids)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn draw_ra_public_catalog_game(
    system_id: u32,
    query: Option<String>,
    achievements: RaCatalogAchievementFilter,
    state: State<'_, AppState>,
) -> Result<Option<RaPublicCatalogBrowsePage>, CommandError> {
    state
        .library()
        .await?
        .draw_ra_public_catalog_browse_game(system_id, query, achievements)
        .await
        .map_err(CommandError::inventory)
}

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RaPublicCatalogImportReceipt {
    system_id: u32,
    system_name: String,
    game_count: u32,
    updated: bool,
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn import_saved_ra_public_catalog(
    files: Vec<String>,
    captured_at: String,
    state: State<'_, AppState>,
) -> Result<RaPublicCatalogImportReceipt, CommandError> {
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    {
        let paths: Vec<std::path::PathBuf> = files.into_iter().map(Into::into).collect();
        let imported = state
            .library()
            .await?
            .import_ra_public_system_catalog(&paths, &captured_at)
            .await
            .map_err(CommandError::inventory)?;
        Ok(RaPublicCatalogImportReceipt {
            system_id: imported.catalog.system_id,
            system_name: imported.catalog.system_name,
            game_count: imported.catalog.game_count,
            updated: imported.updated,
        })
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = (files, captured_at, state);
        Err(CommandError::inventory(
            rabbitden_core::Error::InvalidRaCapture(
                "Open the desktop app to import a saved public catalog",
            ),
        ))
    }
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn review_saved_ra_hash_page(
    file: String,
    captured_at: String,
    state: State<'_, AppState>,
) -> Result<RaHashPageReview, CommandError> {
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    {
        state
            .location
            .review_ra_hash_page(std::path::Path::new(&file), &captured_at)
            .await
            .map_err(CommandError::inventory)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = (file, captured_at, state);
        Err(desktop_hash_page_error())
    }
}

#[derive(Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReviewedHashPageImport {
    file: String,
    captured_at: String,
    candidate_sha256: String,
    previous_sha256: Option<String>,
}

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RaPublicHashPageImportReceipt {
    page_game_id: u32,
    updated: bool,
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn import_saved_ra_hash_page(
    review: ReviewedHashPageImport,
    state: State<'_, AppState>,
) -> Result<RaPublicHashPageImportReceipt, CommandError> {
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    {
        let imported = state
            .library()
            .await?
            .import_reviewed_ra_hash_page(
                review.file,
                &review.captured_at,
                rabbitden_core::RaHashPageImportGuard {
                    candidate_sha256: &review.candidate_sha256,
                    previous_sha256: review.previous_sha256.as_deref(),
                },
            )
            .await
            .map_err(CommandError::inventory)?;
        Ok(RaPublicHashPageImportReceipt {
            page_game_id: imported.page_game_id,
            updated: imported.updated,
        })
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = (review, state);
        Err(desktop_hash_page_error())
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn desktop_hash_page_error() -> CommandError {
    CommandError::inventory(rabbitden_core::Error::InvalidRaCapture(
        "Open the desktop app to review or import a saved public hash page",
    ))
}

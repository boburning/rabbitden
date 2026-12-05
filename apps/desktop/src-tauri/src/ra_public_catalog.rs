use crate::{AppState, CommandError};
use rabbitden_core::{RaPublicCatalogBrowsePage, RaPublicCatalogRequest, RaPublicCatalogSystems};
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

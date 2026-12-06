use super::{AppState, CommandError};
use rabbitden_core::{
    Error, RaChecklistGroup, RaChecklistKind, RaChecklistPageSetRoute, capabilities,
    preview_ra_checklist,
};
use serde::Serialize;
use specta::Type;
use tauri::State;

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(super) struct ChecklistLinkPreview {
    kind: RaChecklistKind,
    target_account: String,
    groups: Vec<RaChecklistGroup>,
}

#[tauri::command]
#[specta::specta]
pub(super) fn preview_ra_checklist_link(
    link: String,
) -> Result<ChecklistLinkPreview, CommandError> {
    preview_ra_checklist(&link)
        .map(|preview| ChecklistLinkPreview {
            kind: preview.kind,
            target_account: preview.target_account,
            groups: preview.groups,
        })
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn check_ra_checklist_saved_routes(
    link: String,
    offset: u32,
    page_size: u16,
    state: State<'_, AppState>,
) -> Result<Vec<RaChecklistPageSetRoute>, CommandError> {
    if !capabilities().local_inventory {
        return Err(CommandError::inventory(Error::InvalidRaChecklistLink(
            "Open the desktop app to check saved set routes.",
        )));
    }
    let preview = preview_ra_checklist(&link).map_err(CommandError::inventory)?;
    state
        .location
        .preview_saved_checklist_set_route_page(&preview, offset, page_size)
        .await
        .map_err(CommandError::inventory)
}

use super::CommandError;
use rabbitden_core::{RaChecklistGroup, RaChecklistKind, preview_ra_checklist};
use serde::Serialize;
use specta::Type;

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

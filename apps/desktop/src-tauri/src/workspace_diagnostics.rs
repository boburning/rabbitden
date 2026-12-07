use crate::{AppState, CommandError};
use rabbitden_core::DiagnosticSelection;
use serde::Serialize;
use specta::Type;
use std::path::Path;
use tauri::State;

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorkspaceDiagnosticPreview {
    contents: String,
    fingerprint: String,
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn preview_workspace_diagnostics(
    selection: DiagnosticSelection,
    state: State<'_, AppState>,
) -> Result<Option<WorkspaceDiagnosticPreview>, CommandError> {
    if !cfg!(any(target_os = "linux", target_os = "macos", windows)) {
        return Ok(None);
    }
    let preview = state
        .location
        .preview_diagnostics(selection)
        .await
        .map_err(CommandError::inventory)?;
    Ok(Some(WorkspaceDiagnosticPreview {
        contents: preview.contents().map_err(CommandError::inventory)?,
        fingerprint: preview.fingerprint,
    }))
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn export_workspace_diagnostics(
    selection: DiagnosticSelection,
    fingerprint: String,
    destination: String,
    state: State<'_, AppState>,
) -> Result<Option<String>, CommandError> {
    if !cfg!(any(target_os = "linux", target_os = "macos", windows)) {
        return Ok(None);
    }
    state
        .location
        .export_diagnostics(selection, &fingerprint, Path::new(&destination))
        .await
        .map_err(CommandError::inventory)?;
    Ok(Some(destination))
}

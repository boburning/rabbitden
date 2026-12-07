use super::{AppState, CommandError};
use rabbitden_core::{
    Error, RaChecklistSourcePage, RaGameChecklistComparison, RaLibraryShelf, capabilities,
};
use serde::Serialize;
use specta::Type;
use std::{num::NonZeroU32, path::PathBuf};
use tauri::State;

#[derive(Serialize, Type)]
pub(super) struct ChecklistShelfAdoption {
    shelf: RaLibraryShelf,
    archived: bool,
}

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(super) struct ChecklistShelfRevision {
    revision: NonZeroU32,
    updated: bool,
}

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(super) struct ChecklistReferenceExport {
    output: String,
    revision: NonZeroU32,
    includes_private_note: bool,
    directory_sync_error: Option<String>,
}

fn require_desktop(message: &'static str) -> Result<(), CommandError> {
    if capabilities().local_inventory {
        Ok(())
    } else {
        Err(CommandError::inventory(Error::InvalidRaLibraryShelf(
            message,
        )))
    }
}

#[tauri::command]
#[specta::specta]
pub(super) async fn adopt_ra_game_checklist(
    name: String,
    link: String,
    state: State<'_, AppState>,
) -> Result<ChecklistShelfAdoption, CommandError> {
    require_desktop("Open the desktop app to save a game checklist to a shelf.")?;
    state
        .library()
        .await?
        .adopt_ra_game_checklist_with_archive_state(&name, &link)
        .await
        .map(|(adopted, archived)| ChecklistShelfAdoption {
            shelf: adopted.shelf,
            archived,
        })
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn get_ra_shelf_checklist_source(
    shelf_id: String,
    revision: Option<NonZeroU32>,
    offset: u32,
    state: State<'_, AppState>,
) -> Result<Option<RaChecklistSourcePage>, CommandError> {
    require_desktop("Open the desktop app to read a saved checklist.")?;
    state
        .location
        .ra_library_shelf_checklist_source_page(&shelf_id, revision, offset, 30)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn export_ra_shelf_checklist_reference(
    shelf_id: String,
    revision: NonZeroU32,
    destination: PathBuf,
    include_private_note: bool,
    state: State<'_, AppState>,
) -> Result<ChecklistReferenceExport, CommandError> {
    require_desktop("Open the desktop app to save an offline checklist reference.")?;
    if !destination
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("html"))
    {
        return Err(CommandError::inventory(Error::InvalidRaLibraryShelf(
            "Choose a file name ending in .html",
        )));
    }
    state
        .location
        .export_ra_checklist_reading_reference(
            &shelf_id,
            Some(revision),
            destination,
            include_private_note,
        )
        .await
        .map(|result| ChecklistReferenceExport {
            output: result.output,
            revision: result.revision,
            includes_private_note: result.includes_private_note,
            directory_sync_error: result.directory_sync_error,
        })
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn compare_ra_shelf_checklist_revision(
    shelf_id: String,
    link: String,
    state: State<'_, AppState>,
) -> Result<Option<RaGameChecklistComparison>, CommandError> {
    require_desktop("Open the desktop app to compare a new checklist.")?;
    state
        .location
        .compare_active_ra_library_shelf_checklist(&shelf_id, &link)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn adopt_ra_shelf_checklist_revision(
    shelf_id: String,
    link: String,
    reviewed_token: String,
    state: State<'_, AppState>,
) -> Result<ChecklistShelfRevision, CommandError> {
    require_desktop("Open the desktop app to adopt a reviewed checklist.")?;
    state
        .location
        .adopt_active_ra_game_checklist_revision(&shelf_id, &link, &reviewed_token)
        .await
        .map(|result| ChecklistShelfRevision {
            revision: result.adoption.revision,
            updated: result.updated,
        })
        .map_err(CommandError::inventory)
}

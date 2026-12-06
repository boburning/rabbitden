use super::{AppState, CommandError};
use rabbitden_core::{Error, RaLibraryShelf, capabilities};
use serde::Serialize;
use specta::Type;
use tauri::State;

#[derive(Serialize, Type)]
pub(super) struct ChecklistShelfAdoption {
    shelf: RaLibraryShelf,
    archived: bool,
}

#[tauri::command]
#[specta::specta]
pub(super) async fn adopt_ra_game_checklist(
    name: String,
    link: String,
    state: State<'_, AppState>,
) -> Result<ChecklistShelfAdoption, CommandError> {
    if !capabilities().local_inventory {
        return Err(CommandError::inventory(Error::InvalidRaLibraryShelf(
            "Open the desktop app to save a game checklist to a shelf.",
        )));
    }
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

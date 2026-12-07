use super::{AppState, CommandError};
use rabbitden_core::{
    Error, Memory, MemoryFields, MemoryFilter, MemoryImageChange, MemoryImageExport, MemoryPage,
    capabilities,
};
use serde::Deserialize;
use std::{num::NonZeroU32, path::PathBuf};
use tauri::State;

const PAGE_SIZE: u16 = 12;

/// What an edit does to the memory's image.
#[derive(Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(super) enum MemoryImageEdit {
    Keep,
    /// Copy the image from this file. The file itself is not changed.
    Replace {
        path: String,
    },
    Remove,
}

impl From<MemoryImageEdit> for MemoryImageChange {
    fn from(edit: MemoryImageEdit) -> Self {
        match edit {
            MemoryImageEdit::Keep => Self::Keep,
            MemoryImageEdit::Replace { path } => Self::Replace(PathBuf::from(path)),
            MemoryImageEdit::Remove => Self::Remove,
        }
    }
}

/// Open the desktop workspace first, as other library commands do, so a read or
/// write never meets a workspace this app has not yet updated.
async fn require_desktop(state: &AppState) -> Result<(), CommandError> {
    if !capabilities().local_inventory {
        return Err(CommandError::inventory(Error::InvalidMemory(
            "Open the desktop app to manage memories",
        )));
    }
    state.library().await.map(|_| ())
}

/// One page of memories, newest day first. Spoiler titles stay withheld unless revealed.
#[tauri::command]
#[specta::specta]
pub(super) async fn get_memories(
    game_id: Option<NonZeroU32>,
    reveal_spoilers: bool,
    after: Option<String>,
    state: State<'_, AppState>,
) -> Result<MemoryPage, CommandError> {
    require_desktop(&state).await?;
    let filter = MemoryFilter {
        game_id,
        favorites_only: false,
        reveal_spoilers,
    };
    state
        .location
        .memories(filter, PAGE_SIZE, after.as_deref())
        .await
        .map_err(CommandError::inventory)
}

/// One memory in full, including a spoiler's title and note.
#[tauri::command]
#[specta::specta]
pub(super) async fn get_memory(
    memory_id: String,
    state: State<'_, AppState>,
) -> Result<Option<Memory>, CommandError> {
    require_desktop(&state).await?;
    state
        .location
        .memory(&memory_id)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn add_memory(
    fields: MemoryFields,
    image_path: Option<String>,
    state: State<'_, AppState>,
) -> Result<Memory, CommandError> {
    require_desktop(&state).await?;
    state
        .location
        .add_memory(fields, image_path.map(PathBuf::from))
        .await
        .map_err(CommandError::inventory)
}

/// Replace a memory's fields if it still has the version the edit started from.
#[tauri::command]
#[specta::specta]
pub(super) async fn edit_memory(
    memory_id: String,
    expected_updated_at: String,
    fields: MemoryFields,
    image: MemoryImageEdit,
    state: State<'_, AppState>,
) -> Result<Memory, CommandError> {
    require_desktop(&state).await?;
    state
        .location
        .edit_memory(&memory_id, &expected_updated_at, fields, image.into())
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn remove_memory(
    memory_id: String,
    expected_updated_at: String,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    require_desktop(&state).await?;
    state
        .location
        .remove_memory(&memory_id, &expected_updated_at)
        .await
        .map_err(CommandError::inventory)
}

/// Write a copy of the image to a new file the person chose. This does not publish it.
#[tauri::command]
#[specta::specta]
pub(super) async fn export_memory_image(
    memory_id: String,
    destination: String,
    state: State<'_, AppState>,
) -> Result<MemoryImageExport, CommandError> {
    require_desktop(&state).await?;
    state
        .location
        .export_memory_image(&memory_id, &PathBuf::from(destination))
        .await
        .map_err(CommandError::inventory)
}

/// Serve memory images to the main WebView as
/// `raden-memory://localhost/<memory-id>-<version>`, so image bytes never pass through
/// command IPC. The version is the digits of the memory's `updatedAt`; it only gives an
/// edited image a new address so the WebView does not reuse an earlier image.
#[cfg(all(
    feature = "desktop-runtime",
    any(target_os = "linux", target_os = "macos", windows)
))]
pub(super) mod scheme {
    use super::super::{AppState, cached_game_icon::image_response};
    use tauri::{
        Manager, UriSchemeContext, UriSchemeResponder, Wry,
        http::{Method, Request, StatusCode},
    };

    /// Each image is at most 8 MiB, so these bound the memory a page of previews can hold.
    pub(in super::super) const MAX_PENDING_REQUESTS: usize = 24;
    pub(in super::super) const MAX_ACTIVE_READS: usize = 2;

    fn memory_id(request: &Request<Vec<u8>>) -> Option<String> {
        let uri = request.uri();
        if request.method() != Method::GET
            || !request.body().is_empty()
            || uri.query().is_some()
            || !matches!(uri.host(), Some("localhost" | "raden-memory.localhost"))
        {
            return None;
        }
        // `convertFileSrc` percent-encodes `/`, so the parts are joined with `-`, as icons are.
        let (id, version) = uri.path().strip_prefix('/')?.split_once('-')?;
        let valid_id = id.len() == 32
            && id
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
        let valid_version =
            (1..=32).contains(&version.len()) && version.bytes().all(|byte| byte.is_ascii_digit());
        (valid_id && valid_version).then(|| id.to_owned())
    }

    pub(in super::super) fn respond(
        context: UriSchemeContext<'_, Wry>,
        request: Request<Vec<u8>>,
        responder: UriSchemeResponder,
    ) {
        let not_found = || image_response(StatusCode::NOT_FOUND, Vec::new(), "image/png");
        let Some(memory_id) = memory_id(&request).filter(|_| context.webview_label() == "main")
        else {
            responder.respond(not_found());
            return;
        };
        let app = context.app_handle().clone();
        let Some(state) = app.try_state::<AppState>() else {
            responder.respond(not_found());
            return;
        };
        let Some(admission) = state.memory_image_budget.admit() else {
            responder.respond(image_response(
                StatusCode::SERVICE_UNAVAILABLE,
                Vec::new(),
                "image/png",
            ));
            return;
        };
        tauri::async_runtime::spawn(async move {
            let _admission = admission;
            let image = match app.try_state::<AppState>() {
                Some(state) => read(&state, &memory_id).await,
                None => None,
            };
            responder.respond(image.map_or_else(not_found, |image| {
                image_response(StatusCode::OK, image.bytes, image.image_type)
            }));
        });
    }

    async fn read(state: &AppState, memory_id: &str) -> Option<rabbitden_core::MemoryImage> {
        let _read = state.memory_image_budget.read().await?;
        state.library().await.ok()?;
        state.location.memory_image(memory_id).await.ok()?
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn accepts_only_an_exact_memory_id() {
            let id = "0123456789abcdef0123456789abcdef";
            // Built as `convertFileSrc(`${id}-${digits}`, 'raden-memory')` builds it.
            let valid = Request::get(format!("raden-memory://localhost/{id}-20261207112614"))
                .body(Vec::new())
                .unwrap();
            assert_eq!(memory_id(&valid).as_deref(), Some(id));
            for url in [
                format!("raden-memory://localhost/{id}"),
                format!("raden-memory://localhost/{id}%2F1"),
                format!("raden-memory://localhost/{id}/1"),
                format!("raden-memory://localhost/{id}-1?v=1"),
                format!("raden-memory://other/{id}-1"),
                format!("raden-memory://localhost/{}-1", id.to_uppercase()),
                format!("raden-memory://localhost/{id}-extra"),
                format!("raden-memory://localhost/{id}-1-2"),
                format!("raden-memory://localhost/{id}-{}", "1".repeat(33)),
                format!("raden-memory://localhost/{}-1", &id[1..]),
                "raden-memory://localhost/..%2Flibrary.sqlite3".to_owned(),
            ] {
                let request = Request::get(url.as_str()).body(Vec::new()).unwrap();
                assert_eq!(memory_id(&request), None, "{url}");
            }
            let post = Request::post(format!("raden-memory://localhost/{id}-1"))
                .body(Vec::new())
                .unwrap();
            assert_eq!(memory_id(&post), None);
        }
    }
}

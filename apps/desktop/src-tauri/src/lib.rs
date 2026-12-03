#[cfg(feature = "desktop-runtime")]
use rabbitden_core::Channel;
use rabbitden_core::{
    Capabilities, ErrorCode, Library, LibraryLocation, LibraryPage, LibraryPageRequest,
    LibrarySnapshot, ScanReport, capabilities,
};
use serde::Serialize;
use specta::Type;
#[cfg(feature = "desktop-runtime")]
use tauri::Manager;
use tauri::State;
use tokio::sync::OnceCell;

#[derive(Clone, Debug, Serialize, Type)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum CommandError {
    Application { code: ErrorCode, message: String },
}

impl CommandError {
    fn inventory(error: rabbitden_core::Error) -> Self {
        Self::Application {
            code: error.code(),
            message: error.to_string(),
        }
    }
}

struct AppState {
    location: LibraryLocation,
    library: OnceCell<Library>,
}

impl AppState {
    async fn library(&self) -> Result<&Library, CommandError> {
        // Opening is lazy so storage/migration failures reach the interface.
        // Failed initialization is not cached: Reload library can retry safely.
        self.library
            .get_or_try_init(|| self.location.open())
            .await
            .map_err(CommandError::inventory)
    }
}

#[tauri::command]
#[specta::specta]
async fn get_library(state: State<'_, AppState>) -> Result<LibrarySnapshot, CommandError> {
    state
        .library()
        .await?
        .snapshot()
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn get_library_page(
    request: LibraryPageRequest,
    state: State<'_, AppState>,
) -> Result<LibraryPage, CommandError> {
    state
        .library()
        .await?
        .library_page(request)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn scan_library(
    root_path: String,
    state: State<'_, AppState>,
) -> Result<ScanReport, CommandError> {
    state
        .library()
        .await?
        .scan(root_path)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
fn get_capabilities() -> Capabilities {
    capabilities()
}

/// One command registry owns both native dispatch and generated IPC bindings.
pub fn command_builder<R: tauri::Runtime>() -> tauri_specta::Builder<R> {
    tauri_specta::Builder::new()
        .commands(tauri_specta::collect_commands![
            get_library,
            get_library_page,
            scan_library,
            get_capabilities
        ])
        .error_handling(tauri_specta::ErrorHandlingMode::Result)
}

#[cfg(feature = "desktop-runtime")]
pub fn run() {
    let context = tauri::generate_context!();
    let channel = Channel::from_application_id(&context.config().identifier)
        .expect("The package identifier does not select a RAbbitDen channel");
    channel
        .validate_namespace()
        .expect("RAbbitDen could not validate the default channel namespace");
    let commands = command_builder::<tauri::Wry>();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            app.manage(AppState {
                location: LibraryLocation::Channel(channel),
                library: OnceCell::new(),
            });
            Ok(())
        })
        .invoke_handler(commands.invoke_handler())
        .run(context)
        .expect("RAbbitDen could not initialize its native window");
}

#[cfg(all(test, feature = "bindings"))]
mod tests;

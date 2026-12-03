use rabbitden_core::{Capabilities, ErrorCode, Library, LibrarySnapshot, ScanReport, capabilities};
#[cfg(feature = "desktop-runtime")]
use rabbitden_core::{Channel, Error};
use serde::Serialize;
use specta::Type;
use std::path::PathBuf;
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
    database_path: Result<PathBuf, CommandError>,
    library: OnceCell<Library>,
}

impl AppState {
    async fn library(&self) -> Result<&Library, CommandError> {
        let path = self.database_path.as_ref().map_err(Clone::clone)?;
        // Opening is lazy so storage/migration failures reach the interface.
        // Failed initialization is not cached: Reload library can retry safely.
        self.library
            .get_or_try_init(|| Library::open(path))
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
            scan_library,
            get_capabilities
        ])
        .error_handling(tauri_specta::ErrorHandlingMode::Result)
}

#[cfg(feature = "desktop-runtime")]
pub fn run() {
    let commands = command_builder::<tauri::Wry>();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let channel = Channel::from_application_id(&app.config().identifier)
                .ok_or("The package identifier does not select a RAbbitDen channel")?;
            app.manage(AppState {
                database_path: channel
                    .directories()
                    .map(|directories| directories.data.join("library.sqlite3"))
                    .ok_or_else(|| CommandError::inventory(Error::DataDirectoryUnavailable)),
                library: OnceCell::new(),
            });
            Ok(())
        })
        .invoke_handler(commands.invoke_handler())
        .run(tauri::generate_context!())
        .expect("RAbbitDen could not initialize its native window");
}

#[cfg(all(test, feature = "bindings"))]
mod tests;

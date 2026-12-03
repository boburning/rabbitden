use super::*;
use serde_json::{Value, json};
use std::{fs, path::PathBuf};
use tauri::{
    WebviewWindow, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets},
    webview::InvokeRequest,
};

fn application(database_path: PathBuf) -> tauri::App<MockRuntime> {
    mock_builder()
        .manage(AppState {
            location: LibraryLocation::Explicit(database_path),
            library: OnceCell::new(),
        })
        .invoke_handler(command_builder::<MockRuntime>().invoke_handler())
        .build(mock_context(noop_assets()))
        .expect("mock application")
}

fn invoke(window: &WebviewWindow<MockRuntime>, command: &str, body: Value) -> Result<Value, Value> {
    get_ipc_response(
        window,
        InvokeRequest {
            cmd: command.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            // The runtime owns the platform-specific local origin.
            url: window.url().expect("mock webview origin"),
            body: InvokeBody::Json(body),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.into(),
        },
    )
    .map(|body| body.deserialize::<Value>().expect("JSON response"))
}

#[test]
fn registered_commands_scan_and_read_through_the_tauri_boundary() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let root = directory.path().join("games");
    fs::create_dir(&root).expect("fixture folder");
    fs::write(root.join("synthetic.bin"), b"first-party synthetic bytes").expect("fixture");
    let app = application(directory.path().join("data/library.sqlite3"));
    let window = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .expect("mock webview");

    let capabilities = invoke(&window, "get_capabilities", json!({})).expect("capabilities");
    assert_eq!(capabilities["raIdentification"], false);
    let empty = invoke(&window, "get_library", json!({})).expect("empty inventory");
    assert_eq!(empty["entries"].as_array().expect("entries").len(), 0);
    let report =
        invoke(&window, "scan_library", json!({"rootPath": root})).expect("camelCase scan command");
    assert_eq!(report["filesScanned"], 1);
    let saved = invoke(&window, "get_library", json!({})).expect("persisted inventory");
    assert_eq!(saved["entries"][0]["compatibility"], "not_checked");
    assert_eq!(saved["lastScan"]["complete"], true);
    let page = invoke(
        &window,
        "get_library_page",
        json!({
            "request": { "pageSize": 1, "availability": "present", "rootId": report["rootId"] }
        }),
    )
    .expect("persisted inventory page");
    assert_eq!(page["entries"], saved["entries"]);
    assert_eq!(page["nextCursor"], Value::Null);
    assert_eq!(
        fs::read(root.join("synthetic.bin")).expect("original"),
        b"first-party synthetic bytes"
    );
}

#[test]
fn storage_failure_is_structured_and_lazy_initialization_can_retry() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let blocker = directory.path().join("blocked");
    fs::write(&blocker, b"fixture blocking parent directory").expect("blocker");
    let app = application(blocker.join("library.sqlite3"));
    let window = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .expect("mock webview despite storage issue");

    let error = invoke(&window, "get_library", json!({})).expect_err("storage error");
    assert_eq!(error["kind"], "application");
    assert_eq!(error["code"], "filesystem_error");
    assert!(
        error["message"]
            .as_str()
            .is_some_and(|message| !message.is_empty())
    );
    assert_eq!(
        fs::read(&blocker).expect("unchanged blocker"),
        b"fixture blocking parent directory"
    );
    // The user can repair a path and retry; failed initialization is not cached.
    fs::remove_file(&blocker).expect("remove our temporary fixture");
    fs::create_dir(&blocker).expect("repair our temporary path");
    let recovered = invoke(&window, "get_library", json!({})).expect("retry succeeds");
    assert_eq!(recovered["entries"].as_array().expect("entries").len(), 0);
}

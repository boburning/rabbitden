use super::*;
use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};
use tauri::{
    WebviewWindow, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets},
    webview::InvokeRequest,
};

#[expect(
    clippy::expect_used,
    reason = "A failed mock application must fail its test"
)]
fn application(database_path: PathBuf) -> tauri::App<MockRuntime> {
    let commands = command_builder::<MockRuntime>();
    let app = mock_builder()
        .invoke_handler(commands.invoke_handler())
        .build(mock_context(noop_assets()))
        .expect("mock application");
    commands.mount_events(&app);
    manage_library(&app, LibraryLocation::Explicit(database_path));
    app
}

#[expect(
    clippy::expect_used,
    reason = "Mock IPC fixtures require a valid window origin and JSON response"
)]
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

#[cfg(not(all(any(target_os = "linux", windows), target_arch = "x86_64")))]
#[test]
fn unavailable_catalog_patch_commands_do_not_open_the_workspace() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database = directory.path().join("data/library.sqlite3");
    let app = application(database.clone());
    let window = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .expect("mock webview");
    let capabilities = invoke(&window, "get_capabilities", json!({})).expect("capabilities");
    assert_eq!(capabilities["patching"], false);
    let review = invoke(
        &window,
        "review_catalog_patch",
        json!({"copyId": "synthetic", "sourceSha256": "0".repeat(64), "systemId": 4, "pageGameId": 1}),
    )
    .expect("catalog patch review command");
    assert_eq!(review, Value::Null);
    let save = invoke(
        &window,
        "save_reviewed_catalog_patch",
        json!({
            "review": {
                "copyId": "synthetic", "sourceSha256": "0".repeat(64), "systemId": 4,
                "pageGameId": 1, "targetRaHash": "1".repeat(32),
                "listingCaptureSha256": "2".repeat(64), "patchCaptureSha256": "3".repeat(64),
                "downloadUrl": "https://example.invalid/fixture.zip"
            },
            "destination": directory.path().join("never-written.gb")
        }),
    )
    .expect("catalog patch save command");
    assert_eq!(save, Value::Null);
    let opened = invoke(
        &window,
        "open_prepared_catalog_copy",
        json!({
            "request": {
                "sourceCopyId": "synthetic", "sourceSha256": "0".repeat(64),
                "output": directory.path().join("never-written.gb"), "outputSha256": "1".repeat(64),
                "outputBytes": 32768, "raHash": "2".repeat(32), "systemId": 4, "pageGameId": 1,
                "listingCaptureSha256": "3".repeat(64)
            }
        }),
    )
    .expect("open prepared catalog copy command");
    assert_eq!(opened, Value::Null);
    assert!(!database.exists());
    assert!(!directory.path().join("never-written.gb").exists());
}

#[cfg(all(any(target_os = "linux", windows), target_arch = "x86_64"))]
#[test]
fn available_catalog_patch_review_reads_the_workspace() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let database = directory.path().join("data/library.sqlite3");
    let app = application(database.clone());
    let window = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .expect("mock webview");
    let capabilities = invoke(&window, "get_capabilities", json!({})).expect("capabilities");
    assert_eq!(capabilities["patching"], true);
    let review = invoke(
        &window,
        "review_catalog_patch",
        json!({"copyId": "synthetic", "sourceSha256": "0".repeat(64), "systemId": 4, "pageGameId": 1}),
    )
    .expect("catalog patch review command");
    assert_eq!(review["state"], "patch_not_listed");
    assert!(database.is_file());
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
#[test]
fn discover_hash_import_requires_the_reviewed_candidate_and_previous_listing() {
    fn write_page(path: &std::path::Path, hash: &str) {
        let html = format!(
            r#"<!doctype html><html><head>
<link rel="canonical" href="https://retroachievements.org/game/73/hashes" data-inertia>
<meta name="description" content="View the 1 supported game hash registered for Sample achievements.">
</head><body><script type="application/json" data-page="app">
{{"component":"game/[game]/hashes","url":"/game/73/hashes","props":{{
"game":{{"id":73,"title":"Sample","system":{{"id":7}}}},
"hashes":[{{"md5":"{hash}","labels":[{{"label":"fixture"}}]}}]
}}}}</script></body></html>"#
        );
        fs::write(path, html).expect("saved page");
    }

    let directory = tempfile::tempdir().expect("temporary directory");
    let database = directory.path().join("data/library.sqlite3");
    let file = directory.path().join("hashes.html");
    let app = application(database.clone());
    let window = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .expect("mock webview");
    let review = |at: &str| {
        invoke(
            &window,
            "review_saved_ra_hash_page",
            json!({"file": file, "capturedAt": at}),
        )
        .expect("review")
    };
    let import = |at: &str, evidence: &Value| {
        invoke(
            &window,
            "import_saved_ra_hash_page",
            json!({"review": {
                "file": file,
                "capturedAt": at,
                "candidateSha256": evidence["candidate"]["captureSha256"],
                "previousSha256": evidence["previous"]["captureSha256"]
            }}),
        )
    };

    const FIRST: &str = "2026-01-01T00:00:00Z";
    const SECOND: &str = "2026-01-02T00:00:00Z";
    const THIRD: &str = "2026-01-03T00:00:00Z";
    let initial_hash = "1".repeat(32);
    let later_hash = "2".repeat(32);
    write_page(&file, &initial_hash);
    let initial = review(FIRST);
    assert_eq!(initial["added"][0]["raHash"], initial_hash);
    assert_eq!(initial["rawCopyMatches"]["state"], "workspace_unavailable");
    assert!(!database.exists());
    write_page(&file, &later_hash);
    let changed = import(FIRST, &initial).expect_err("changed file");
    assert!(
        changed["message"]
            .as_str()
            .is_some_and(|message| message.contains("candidate listing changed"))
    );

    write_page(&file, &initial_hash);
    assert_eq!(
        import(FIRST, &initial).expect("initial import")["updated"],
        true
    );
    assert_eq!(
        import(FIRST, &initial).expect("exact retry")["updated"],
        false
    );
    write_page(&file, &later_hash);
    let stale = review(THIRD);
    assert_eq!(stale["added"][0]["raHash"], later_hash);
    assert_eq!(stale["removed"][0]["raHash"], initial_hash);
    assert_eq!(stale["rawCopyMatches"]["countsByHash"][&later_hash], 0);

    let intervening = review(SECOND);
    assert_eq!(
        import(SECOND, &intervening).expect("intervening update")["updated"],
        true
    );
    let changed = import(THIRD, &stale).expect_err("changed saved listing");
    assert!(
        changed["message"]
            .as_str()
            .is_some_and(|message| message.contains("saved listing changed"))
    );
    let next = review(THIRD);
    assert_eq!(
        next["previous"]["captureSha256"],
        intervening["candidate"]["captureSha256"]
    );
    assert_eq!(import(THIRD, &next).expect("fresh review")["updated"], true);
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
    let empty = invoke(&window, "get_library_overview", json!({})).expect("empty inventory");
    assert_eq!(empty["counts"]["files"], 0);
    assert_eq!(empty["lastScan"], Value::Null);
    let (send, receive) = mpsc::channel();
    ScanProgressChanged::listen_any(&app, move |event| {
        send.send(event.payload.0).expect("event receiver");
    });
    let report =
        invoke(&window, "scan_library", json!({"rootPath": root})).expect("camelCase scan command");
    assert_eq!(report["filesScanned"], 1);
    let deadline = Instant::now() + Duration::from_secs(5);
    let receive_update = || {
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .expect("scan progress must complete before the deadline");
        receive
            .recv_timeout(remaining)
            .expect("scan progress before the deadline")
            .expect("scan progress must retain its job details")
    };
    let started = receive_update();
    assert_eq!(started.state, rabbitden_core::ScanJobState::Running);
    assert_eq!(report["jobId"], started.job_id);
    let mut examined = started.files_examined;
    let completed = loop {
        let update = receive_update();
        assert_eq!(update.job_id, started.job_id);
        assert_eq!(update.root_path, started.root_path);
        assert!(
            update.files_examined >= examined,
            "scan progress must not move backwards: {update:?} after {examined} files"
        );
        match update.state {
            rabbitden_core::ScanJobState::Running => examined = update.files_examined,
            rabbitden_core::ScanJobState::Completed => break update,
            other => panic!("successful scan ended with {other:?}"),
        }
    };
    assert_eq!(completed.files_examined, 1);
    let activity = invoke(&window, "get_scan_activity", json!({})).expect("scan activity");
    assert_eq!(activity["latest"]["id"], completed.job_id);
    assert_eq!(activity["lastCompletedAt"], report["completedAt"]);
    let jobs = invoke(
        &window,
        "get_scan_job_page",
        json!({"request": {"pageSize": 1, "cursor": null}}),
    )
    .expect("persisted scan job page");
    assert_eq!(jobs["jobs"][0]["id"], completed.job_id);
    assert_eq!(jobs["jobs"][0]["state"], "completed");
    assert!(jobs["nextCursor"].is_null());
    let page = invoke(
        &window,
        "get_library_page",
        json!({
            "request": { "pageSize": 1, "availability": "present", "rootId": report["rootId"], "query": "SYNTHETIC" }
        }),
    )
    .expect("persisted inventory page");
    let overview = invoke(&window, "get_library_overview", json!({})).expect("inventory overview");
    assert_eq!(
        overview["counts"],
        json!({"files": 1, "present": 1, "missing": 0})
    );
    assert_eq!(overview["roots"][0]["root"]["id"], report["rootId"]);
    assert_eq!(page["revision"], overview["revision"]);
    assert_eq!(page["entries"][0]["compatibility"], "not_checked");
    assert_eq!(overview["lastScan"], report);
    assert_eq!(report["jobId"], completed.job_id);
    assert_eq!(report["issueCount"], 0);
    assert!(report.get("issues").is_none());
    assert_eq!(page["nextCursor"], Value::Null);
    let diagnostics = invoke(
        &window,
        "get_scan_issues",
        json!({"request": {"jobId": report["jobId"], "pageSize": 1}}),
    )
    .expect("persisted scan diagnostics");
    assert_eq!(diagnostics["jobId"], report["jobId"]);
    assert_eq!(diagnostics["issues"], json!([]));
    assert_eq!(diagnostics["nextCursor"], Value::Null);
    let invalid_page = invoke(
        &window,
        "get_scan_issues",
        json!({"request": {"jobId": report["jobId"], "pageSize": 201}}),
    )
    .expect_err("bounded diagnostic request");
    assert_eq!(invalid_page["code"], "invalid_scan_issue_page");
    let later = invoke(&window, "refresh_root", json!({"rootId": report["rootId"]}))
        .expect("refresh the registered root");
    assert_eq!(later["filesAdded"], 0);
    assert_eq!(later["rootId"], report["rootId"]);
    let activity = invoke(&window, "get_scan_activity", json!({})).expect("refresh activity");
    assert_eq!(activity["latest"]["refreshRootId"], report["rootId"]);
    let current = invoke(&window, "get_library_overview", json!({})).expect("current overview");
    assert_ne!(current["revision"], overview["revision"]);
    assert_eq!(current["lastScan"], later);
    let prior_diagnostics = invoke(
        &window,
        "get_scan_issues",
        json!({"request": {"jobId": report["jobId"], "pageSize": 1}}),
    )
    .expect("previous attempt diagnostics");
    assert_eq!(prior_diagnostics, diagnostics);
    assert_eq!(
        fs::read(root.join("synthetic.bin")).expect("original"),
        b"first-party synthetic bytes"
    );
}

#[test]
fn portable_folder_commands_bind_without_observing_and_scan_locally() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("source-files");
    let local = temp.path().join("local-files");
    fs::create_dir(&source).unwrap();
    fs::create_dir(&local).unwrap();
    fs::write(source.join("fixture.bin"), b"remote fixture").unwrap();
    fs::write(local.join("fixture.bin"), b"actual local fixture").unwrap();
    let archive = temp.path().join("portable.sqlite3");
    let exporting = application(temp.path().join("source-workspace/library.sqlite3"));
    let exporter = WebviewWindowBuilder::new(&exporting, "main", Default::default())
        .build()
        .unwrap();
    let scan = invoke(&exporter, "scan_library", json!({ "rootPath": source })).unwrap();
    let root = &scan["rootId"];
    let output = invoke(
        &exporter,
        "export_portable_folders",
        json!({ "path": archive }),
    )
    .unwrap();
    assert_eq!(output["rootCount"], 1);
    assert_eq!(output["copyCount"], 1);
    let reading = application(temp.path().join("local-workspace/library.sqlite3"));
    let importer = WebviewWindowBuilder::new(&reading, "main", Default::default())
        .build()
        .unwrap();
    let reviewed = invoke(
        &importer,
        "review_portable_folders",
        json!({ "path": archive, "after": null, "fingerprint": null }),
    )
    .unwrap();
    assert_eq!(&reviewed["roots"][0]["id"], root);
    let fingerprint = &reviewed["fingerprint"];
    assert_eq!(fingerprint, &output["fingerprint"]);
    let paths = invoke(
        &importer,
        "review_portable_copies",
        json!({ "path": archive, "root": root, "after": null, "fingerprint": fingerprint }),
    )
    .unwrap();
    assert_eq!(paths["copies"][0]["relativePath"], "fixture.bin");
    fs::write(source.join("other.bin"), b"added after review").unwrap();
    invoke(&exporter, "refresh_root", json!({ "rootId": root })).unwrap();
    let changed = temp.path().join("changed.sqlite3");
    let after_edit = invoke(
        &exporter,
        "export_portable_folders",
        json!({ "path": changed }),
    )
    .unwrap();
    assert_eq!(after_edit["roots"][0]["id"], *root);
    assert_ne!(after_edit["fingerprint"], *fingerprint);
    let original = fs::read(&archive).unwrap();
    fs::copy(changed, &archive).unwrap();
    let bind_request =
        json!({ "path": archive, "root": root, "directory": local, "fingerprint": fingerprint });
    let refusal = invoke(&importer, "bind_portable_folder", bind_request.clone()).unwrap_err();
    assert_eq!(refusal["code"], "invalid_stored_data");
    let untouched = invoke(&importer, "get_library_overview", json!({})).unwrap();
    assert_eq!(untouched["roots"], json!([]));
    fs::write(&archive, original).unwrap();
    let bound = invoke(&importer, "bind_portable_folder", bind_request).unwrap();
    assert_eq!(&bound["rootId"], root);
    let empty = invoke(&importer, "get_library_overview", json!({})).unwrap();
    assert_eq!(empty["counts"]["files"], 0);
    invoke(&importer, "refresh_root", json!({ "rootId": root })).unwrap();
    let page = invoke(
        &importer,
        "get_library_page",
        json!({ "request": { "rootId": root, "pageSize": 1 } }),
    )
    .unwrap();
    assert_eq!(page["entries"][0]["id"], paths["copies"][0]["id"]);
    assert_eq!(
        page["entries"][0]["sizeBytes"],
        b"actual local fixture".len()
    );
}

#[test]
fn workspace_recovery_round_trips_through_registered_commands() {
    let directory = tempfile::tempdir().unwrap();
    let sources = directory.path().join("source");
    let restored_dir = directory.path().join("restored");
    let backup = directory.path().join("backup.sqlite3");
    fs::create_dir(&sources).unwrap();
    fs::create_dir(&restored_dir).unwrap();
    fs::write(sources.join("synthetic.bin"), b"unchanged source").unwrap();
    let first = application(directory.path().join("active/library.sqlite3"));
    let window = WebviewWindowBuilder::new(&first, "main", Default::default())
        .build()
        .unwrap();
    invoke(&window, "scan_library", json!({ "rootPath": sources })).unwrap();

    let saved = invoke(
        &window,
        "create_workspace_backup",
        json!({ "destination": backup }),
    )
    .unwrap();
    assert_eq!(saved["files"], 1);
    let destination = json!({ "kind": "directory", "path": restored_dir });
    let review = invoke(
        &window,
        "preview_restore",
        json!({ "backupPath": backup, "destination": destination }),
    )
    .unwrap();
    assert_eq!(review["status"], "ready");
    assert!(!restored_dir.join("library.sqlite3").exists());
    let refusal = invoke(
        &window,
        "restore_workspace",
        json!({ "backupPath": backup, "destination": destination, "fingerprint": "obsolete" }),
    )
    .unwrap_err();
    assert_eq!(refusal["code"], "workspace_restore_changed");
    let restored = invoke(
        &window,
        "restore_workspace",
        json!({ "backupPath": backup, "destination": destination, "fingerprint": review["fingerprint"] }),
    )
    .unwrap();
    assert_eq!(restored["status"], "restored");

    let second = application(restored_dir.join("library.sqlite3"));
    let reopened = WebviewWindowBuilder::new(&second, "main", Default::default())
        .build()
        .unwrap();
    let original = invoke(&window, "get_library_overview", json!({})).unwrap();
    let recovered = invoke(&reopened, "get_library_overview", json!({})).unwrap();
    assert_eq!(original, recovered);
    let extra = directory.path().join("extra-source");
    fs::create_dir(&extra).unwrap();
    fs::write(extra.join("extra.bin"), b"extra source").unwrap();
    invoke(&reopened, "scan_library", json!({ "rootPath": extra })).unwrap();
    let preserved = directory.path().join("preserved.sqlite3");
    invoke(
        &reopened,
        "create_workspace_backup",
        json!({ "destination": preserved }),
    )
    .unwrap();
    let replace_request = json!({
        "kind": "replace",
        "archive": backup,
        "currentBackup": preserved,
        "destination": destination,
    });
    let replacement = invoke(
        &window,
        "review_workspace_change",
        json!({ "request": replace_request }),
    )
    .unwrap();
    assert_eq!(
        replacement["inventoryComparison"]["files"]["onlyInDestination"],
        1,
    );
    let applied = invoke(
        &window,
        "apply_workspace_change",
        json!({ "request": replace_request, "fingerprint": replacement["fingerprint"] }),
    )
    .unwrap();
    let preserved_path = fs::canonicalize(&preserved).unwrap();
    assert_eq!(applied["preservedBackup"], preserved_path.to_str().unwrap());
    let replaced = invoke(&reopened, "get_library_overview", json!({})).unwrap();
    assert_eq!(replaced["counts"]["files"], 1);

    let undo_request = json!({
        "kind": "undo",
        "archive": preserved,
        "currentBackup": backup,
        "destination": destination,
    });
    let undo = invoke(
        &window,
        "review_workspace_change",
        json!({ "request": undo_request }),
    )
    .unwrap();
    invoke(
        &window,
        "apply_workspace_change",
        json!({ "request": undo_request, "fingerprint": undo["fingerprint"] }),
    )
    .unwrap();
    let undone = invoke(&reopened, "get_library_overview", json!({})).unwrap();
    assert_eq!(undone["counts"]["files"], 2);
    assert_eq!(
        fs::read(sources.join("synthetic.bin")).unwrap(),
        b"unchanged source"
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

    let watch = invoke(&window, "get_folder_watch", json!({})).expect("idle watch without storage");
    assert_eq!(watch["state"], "idle");

    let error = invoke(&window, "get_library_overview", json!({})).expect_err("storage error");
    assert_eq!(error["kind"], "application");
    assert_eq!(error["code"], "filesystem_error");
    assert_eq!(error["recordingCode"], Value::Null);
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
    let recovered = invoke(&window, "get_library_overview", json!({})).expect("retry succeeds");
    assert_eq!(recovered["counts"]["files"], 0);
    let watch = invoke(&window, "get_folder_watch", json!({})).expect("idle watch after retry");
    assert_eq!(watch["state"], "idle");
}

#[test]
fn selected_copy_ra_commands_use_the_same_persisted_observation() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("games");
    fs::create_dir(&root).unwrap();
    let file = root.join("first-party.nes");
    let mut image = vec![0_u8; 16 + 16_384];
    image[..4].copy_from_slice(b"NES\x1a");
    image[4] = 1;
    fs::write(&file, &image).unwrap();

    let app = application(directory.path().join("work/library.sqlite3"));
    let window = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    invoke(&window, "scan_library", json!({"rootPath": root})).unwrap();
    let page = invoke(
        &window,
        "get_library_page",
        json!({"request": {"pageSize": 1}}),
    )
    .unwrap();
    let input = json!({"copyId": page["entries"][0]["id"], "systemId": 7});
    let before = invoke(&window, "get_ra_game_ownership", input.clone()).unwrap();
    assert_eq!(before["identity"]["state"], "unobserved");
    assert_eq!(before["ownership"]["state"], "hash_unavailable");
    let checked = invoke(&window, "identify_ra_copy", input.clone()).unwrap();
    assert_eq!(checked["probe"]["result"]["state"], "computed");
    assert_eq!(checked["identity"]["state"], "unknown");
    assert_eq!(
        checked["identity"]["observation"]["raHash"],
        "ce338fe6899778aacfc28414f2d9498b"
    );
    let saved = invoke(&window, "get_ra_game_ownership", input).unwrap();
    assert_eq!(saved["identity"], checked["identity"]);
    assert_eq!(saved["ownership"]["state"], "unknown");
    let progress = invoke(
        &window,
        "get_ra_saved_game_progress",
        json!({"gameId": 101}),
    )
    .unwrap();
    assert!(progress.is_null());
    assert_eq!(fs::read(file).unwrap(), image);
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
#[test]
fn progress_refresh_rejects_a_request_without_a_selected_profile() {
    let directory = tempfile::tempdir().unwrap();
    let app = application(directory.path().join("work/library.sqlite3"));
    let window = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    let error = invoke(
        &window,
        "refresh_ra_game_progress",
        json!({"gameId": 101, "accountUlid": "00000000000000000000000ABC"}),
    )
    .unwrap_err();
    assert_eq!(error["code"], "invalid_ra_account_identifier");
}

#[cfg(windows)]
#[test]
fn chd_parent_command_accepts_the_simplified_windows_picker_path() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let root = directory.path().join("games");
    fs::create_dir(&root).expect("fixture folder");
    let mut image = [0; 140];
    image[..8].copy_from_slice(b"MComprHD");
    image[8..12].copy_from_slice(&124_u32.to_be_bytes());
    image[12..16].copy_from_slice(&5_u32.to_be_bytes());
    image[32..40].copy_from_slice(&37632_u64.to_be_bytes());
    image[40..48].copy_from_slice(&124_u64.to_be_bytes());
    image[56..60].copy_from_slice(&18816_u32.to_be_bytes());
    image[60..64].copy_from_slice(&2352_u32.to_be_bytes());
    let mut child = image;
    child[104..124].fill(0x4a);
    image[84..104].fill(0x4a);
    let parent = root.join("Parent.ChD");
    fs::write(root.join("Child.CHD"), child).expect("child fixture");
    fs::write(&parent, image).expect("parent fixture");
    let stored_parent = fs::canonicalize(&parent).expect("canonical parent");
    let stored_parent = stored_parent.to_str().expect("UTF-8 fixture path");
    let picker_parent = stored_parent
        .strip_prefix(r"\\?\")
        .expect("canonical Windows drive prefix");

    let app = application(directory.path().join("data/library.sqlite3"));
    let window = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .expect("mock webview");
    invoke(&window, "scan_library", json!({ "rootPath": root })).expect("scan fixture");
    let page = invoke(
        &window,
        "get_library_page",
        json!({ "request": { "pageSize": 1, "availability": "present", "query": "Child" } }),
    )
    .expect("selected child inventory");
    let entry = &page["entries"][0];
    let result = invoke(
        &window,
        "compare_library_disc_chd_parent",
        json!({
            "copyId": entry["id"],
            "sourceSha256": entry["sha256"],
            "candidatePath": picker_parent
        }),
    )
    .expect("compare through Windows IPC");
    assert_eq!(result["parentMatch"], "matches_declared_sha1");
    assert_eq!(result["candidateFileName"], "Parent.ChD");
}

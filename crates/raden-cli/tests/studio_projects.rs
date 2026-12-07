use serde_json::{Value, json};
use std::process::Command;
use tempfile::TempDir;

#[allow(
    clippy::unwrap_used,
    reason = "fixture command or JSON errors must fail the scenario"
)]
fn output(temp: &TempDir, workspace: &str, args: &[&str], expected: i32) -> Value {
    let result = Command::new(env!("CARGO_BIN_EXE_raden"))
        .current_dir(temp.path())
        .args(["--data-dir", workspace, "--json"])
        .args(args)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(expected), "{args:?} {result:?}");
    serde_json::from_slice(&result.stdout).unwrap()
}

#[test]
fn edits_active_drafts_without_replacing_their_identity_or_unselected_fields() {
    let temp = TempDir::new().unwrap();
    let run = |args: &[&str], expected: i32| {
        output(
            &temp,
            "workspace",
            &[&["studio-projects"][..], args].concat(),
            expected,
        )
    };
    assert_eq!(
        run(&["edit", &"0".repeat(32), "--title", "Draft"], 1)["error"]["code"],
        "filesystem_error"
    );
    assert!(!temp.path().join("workspace").exists());

    let original = run(
        &[
            "create",
            "Harbor draft",
            "--system-id",
            "4",
            "--game-id",
            "42",
            "--set-id",
            "70",
        ],
        0,
    );
    let id = original["projectId"].as_str().unwrap();
    let edit_title = ["edit", id, "--title", "  Harbor outline  "];
    let renamed = run(&edit_title, 0);
    assert_eq!(renamed["projectId"], id);
    assert_eq!(renamed["createdAt"], original["createdAt"]);
    assert_eq!(renamed["title"], "Harbor outline");
    assert_eq!(renamed["context"], original["context"]);
    assert_eq!(run(&edit_title, 0), renamed);

    assert_eq!(
        run(&["edit", id, "--game-id", "99"], 1)["error"]["code"],
        "invalid_studio_project"
    );
    assert_eq!(run(&["show", id], 0), renamed);
    let retargeted = run(
        &[
            "edit",
            id,
            "--game-id",
            "99",
            "--clear-set-id",
            "--clear-system-id",
        ],
        0,
    );
    assert_eq!(
        retargeted["context"],
        json!({"systemId": null, "gameId": 99, "setId": null})
    );
    let linked = run(&["edit", id, "--set-id", "88"], 0);
    assert_eq!(
        linked["context"],
        json!({"systemId": null, "gameId": 99, "setId": 88})
    );
    assert_eq!(
        run(&["edit", id, "--clear-game-id"], 1)["error"]["code"],
        "invalid_studio_project"
    );
    assert_eq!(run(&["show", id], 0), linked);

    let archived = run(&["archive", id], 0);
    assert_eq!(
        run(&["edit", id, "--title", "Another name"], 1)["error"]["code"],
        "invalid_studio_project"
    );
    assert_eq!(run(&["show", id], 0), archived);
    run(&["restore", id], 0);
    let cleared = run(&["edit", id, "--clear-game-id", "--clear-set-id"], 0);
    assert_eq!(cleared["projectId"], id);
    assert_eq!(cleared["createdAt"], original["createdAt"]);
    assert!(cleared["archivedAt"].is_null());
    assert_eq!(
        cleared["context"],
        json!({"systemId": null, "gameId": null, "setId": null})
    );
}

#[test]
fn preflights_one_local_trigger_with_pinned_rcheevos() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("trigger.txt");
    let check = |definition: &str, exit| {
        std::fs::write(&path, definition).unwrap();
        output(
            &temp,
            "absent",
            &["studio-projects", "validate-trigger", "trigger.txt"],
            exit,
        )
    };

    assert_eq!(
        check("0xH1234=1\r\n", 0),
        json!({"engineVersion": "12.5.0", "state": "valid"}),
    );
    assert_eq!(check("invalid", 1)["state"], "syntax_error");
    let trailing = check("0xH1234=1)", 1);
    assert_eq!(trailing["state"], "syntax_error");
    assert_eq!(trailing["message"], "Unexpected text after the trigger");
    let finding = check("0xH1234=1_N:0xH2345=2", 1);
    assert_eq!(finding["state"], "validation_finding");
    assert!(
        finding["message"]
            .as_str()
            .unwrap()
            .contains("expects another condition")
    );
    for invalid in [
        "\n",
        "0xH1234=1\n0xH2345=2",
        "0xH1234=1\n\n",
        "\t0xH1234=1",
        "0xH1234=1\u{a0}",
        &" ".repeat(4097),
    ] {
        assert_eq!(check(invalid, 1)["error"]["code"], "invalid_studio_project");
    }
    std::fs::write(&path, "0xH1234=1\n").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_raden"))
        .current_dir(temp.path())
        .args([
            "--json",
            "studio-projects",
            "validate-trigger",
            "trigger.txt",
        ])
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert_eq!(
        serde_json::from_slice::<Value>(&result.stdout).unwrap()["state"],
        "valid",
    );
    assert!(!temp.path().join("absent").exists());
}

#[test]
fn reads_studio_attention_from_the_saved_project_and_plan() {
    let temp = TempDir::new().unwrap();
    let run = |args: &[&str], expected: i32| {
        output(
            &temp,
            "workspace",
            &[&["studio-projects"][..], args].concat(),
            expected,
        )
    };
    assert_eq!(
        run(&["attention", &"a".repeat(32)], 1)["error"]["code"],
        "filesystem_error"
    );
    assert!(!temp.path().join("workspace").exists());
    let project = run(&["create", "Harbor project"], 0);
    let project_id = project["projectId"].as_str().unwrap();
    let attention = || run(&["attention", project_id], 0);
    assert_eq!(
        attention(),
        json!({
            "projectId": project_id,
            "title": "Harbor project",
            "archived": false,
            "items": [
                "system_reference_missing", "game_reference_missing", "coverage_not_recorded"
            ]
        })
    );
    assert_eq!(run(&["show", project_id], 0), project);
    assert_eq!(run(&["plan", project_id], 0)["updatedAt"], Value::Null);

    let with_refs = run(
        &["edit", project_id, "--system-id", "7", "--game-id", "111"],
        0,
    );
    std::fs::write(temp.path().join("coverage.txt"), "Private route notes").unwrap();
    std::fs::write(
        temp.path().join("questions.txt"),
        "Private timing questions",
    )
    .unwrap();
    let plan = run(
        &[
            "plan",
            project_id,
            "edit",
            "--coverage",
            "coverage.txt",
            "--open-questions",
            "questions.txt",
        ],
        0,
    );
    let found = attention();
    assert_eq!(found["items"], json!(["open_questions_recorded"]));
    assert!(!found.to_string().contains("Private"));
    assert_eq!(run(&["plan", project_id], 0), plan);
    assert_eq!(run(&["show", project_id], 0), with_refs);

    let archived = run(&["archive", project_id], 0);
    let archived_attention = attention();
    assert_eq!(archived_attention["archived"], true);
    assert_eq!(archived_attention["items"], found["items"]);
    assert_eq!(run(&["show", project_id], 0), archived);
    assert_eq!(run(&["plan", project_id], 0), plan);

    run(&["restore", project_id], 0);
    run(&["plan", project_id, "edit", "--clear-open-questions"], 0);
    assert_eq!(attention()["items"], json!([]));
    run(&["plan", project_id, "edit", "--clear-coverage"], 0);
    assert_eq!(attention()["items"], json!(["coverage_not_recorded"]));
}

#[tokio::test]
async fn keeps_independent_project_identity_through_archive_and_workspace_restore() {
    use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};

    let temp = TempDir::new().unwrap();
    let projects = |workspace: &str, args: &[&str], expected: i32| {
        let args = [&["studio-projects"][..], args].concat();
        output(&temp, workspace, &args, expected)
    };
    let run = |args: &[&str], expected: i32| projects("workspace", args, expected);
    assert_eq!(run(&["list"], 1)["error"]["code"], "filesystem_error");
    assert_eq!(
        run(&["create", "Bad\u{1b} title"], 1)["error"]["code"],
        "invalid_studio_project"
    );
    assert!(!temp.path().join("workspace").exists());

    let original = run(
        &[
            "create",
            "  Harbor draft  ",
            "--system-id",
            "4",
            "--game-id",
            "42",
            "--set-id",
            "70",
        ],
        0,
    );
    let original_id = original["projectId"].as_str().unwrap();
    assert_eq!(original["title"], "Harbor draft");
    assert_eq!(
        original["context"],
        json!({"systemId": 4, "gameId": 42, "setId": 70})
    );
    assert_eq!(original["createdAt"], original["updatedAt"]);
    assert!(original["archivedAt"].is_null());
    assert_eq!(
        run(&["show", &original_id.to_ascii_uppercase()], 0),
        original
    );

    let second = run(&["create", "Harbor draft"], 0);
    assert_ne!(original["projectId"], second["projectId"]);
    assert_eq!(
        second["context"],
        json!({"systemId": null, "gameId": null, "setId": null})
    );
    let first_page = run(&["list", "--limit", "1"], 0);
    let cursor = first_page["nextAfterProjectId"].as_str().unwrap();
    assert_eq!(cursor, first_page["projects"][0]["projectId"]);
    let remaining = run(&["list", "--limit", "1", "--after", cursor], 0);
    assert!(remaining["nextAfterProjectId"].is_null());
    assert_ne!(
        first_page["projects"][0]["projectId"],
        remaining["projects"][0]["projectId"]
    );
    assert_eq!(run(&["show", original_id], 0), original);

    let read_plan = |workspace| projects(workspace, &["plan", original_id], 0);
    let history = |workspace| projects(workspace, &["plan", original_id, "history"], 0);
    let revision =
        |workspace, number| projects(workspace, &["plan", original_id, "revision", number], 0);
    let empty = read_plan("workspace");
    assert!(empty["updatedAt"].is_null() && empty["coverage"].is_null());
    assert_eq!(history("workspace")["revisions"], json!([]));
    let coverage = "Opening route\r\nEnding coverage";
    let questions = "What should count during a replay?\n";
    std::fs::write(temp.path().join("coverage.txt"), coverage).unwrap();
    std::fs::write(temp.path().join("questions.txt"), questions).unwrap();
    let plan_edit = [
        "plan",
        original_id,
        "edit",
        "--coverage",
        "coverage.txt",
        "--open-questions",
        "questions.txt",
    ];
    let plan = run(&plan_edit, 0);
    assert_eq!(plan["projectId"], original_id);
    assert_eq!(plan["coverage"], coverage);
    assert_eq!(plan["openQuestions"], questions);
    assert!(plan["updatedAt"].is_string());
    assert_eq!(run(&plan_edit, 0), plan);
    assert_eq!(read_plan("workspace"), plan);
    let first_history = history("workspace");
    assert_eq!(
        first_history["revisions"],
        json!([{"revision": 1, "updatedAt": plan["updatedAt"],
                "hasCoverage": true, "hasOpenQuestions": true}])
    );
    assert_eq!(run(&["show", original_id], 0), original);

    let archived = run(&["archive", original_id], 0);
    assert_eq!(archived["projectId"], original["projectId"]);
    assert_eq!(archived["createdAt"], original["createdAt"]);
    assert_eq!(archived["context"], original["context"]);
    assert_eq!(archived["archivedAt"], archived["updatedAt"]);
    assert!(archived["archivedAt"].is_string());
    assert_eq!(run(&["archive", original_id], 0), archived);
    assert_eq!(read_plan("workspace"), plan);
    assert_eq!(history("workspace"), first_history);
    assert_eq!(revision("workspace", "1")["coverage"], coverage);
    assert_eq!(
        run(&["plan", original_id, "edit", "--clear-coverage"], 1)["error"]["code"],
        "invalid_studio_project"
    );
    assert_eq!(read_plan("workspace"), plan);
    assert_eq!(run(&["list"], 0)["projects"], json!([second]));
    assert_eq!(
        run(&["list", "--archived"], 0)["projects"],
        json!([archived])
    );
    assert_eq!(
        run(&["show", "00000000000000000000000000000000"], 1)["error"]["code"],
        "invalid_studio_project"
    );

    output(
        &temp,
        "workspace",
        &["backup-workspace", "drafts.sqlite3"],
        0,
    );
    std::fs::create_dir(temp.path().join("restored")).unwrap();
    let preview = output(
        &temp,
        "workspace",
        &["preview-restore", "drafts.sqlite3", "restored"],
        0,
    );
    output(
        &temp,
        "workspace",
        &[
            "restore-workspace",
            "drafts.sqlite3",
            "restored",
            "--fingerprint",
            preview["fingerprint"].as_str().unwrap(),
        ],
        0,
    );

    assert_eq!(projects("restored", &["show", original_id], 0), archived);
    assert_eq!(
        projects("restored", &["list"], 0)["projects"],
        json!([second])
    );
    let restored = projects("restored", &["restore", original_id], 0);
    assert_eq!(restored["projectId"], original["projectId"]);
    assert_eq!(restored["title"], original["title"]);
    assert_eq!(restored["createdAt"], original["createdAt"]);
    assert_eq!(restored["context"], original["context"]);
    assert!(restored["archivedAt"].is_null());
    assert_eq!(projects("restored", &["restore", original_id], 0), restored);
    assert_eq!(run(&["show", original_id], 0), archived);

    assert_eq!(read_plan("restored"), plan);
    assert_eq!(history("restored"), first_history);
    let updated_plan = projects(
        "restored",
        &["plan", original_id, "edit", "--clear-coverage"],
        0,
    );
    assert!(updated_plan["coverage"].is_null());
    assert_eq!(updated_plan["openQuestions"], questions);
    assert_eq!(read_plan("workspace"), plan);
    let updated_history = history("restored");
    assert_eq!(updated_history["revisions"][0]["revision"], 2);
    assert_eq!(revision("restored", "1")["coverage"], coverage);

    output(
        &temp,
        "restored",
        &["backup-workspace", "preserved.sqlite3"],
        0,
    );
    let replacement = [
        "drafts.sqlite3",
        "restored",
        "--preserved-backup",
        "preserved.sqlite3",
    ];
    let preview = output(
        &temp,
        "workspace",
        &[&["preview-replace"][..], &replacement].concat(),
        0,
    );
    output(
        &temp,
        "workspace",
        &[
            &["replace-workspace"][..],
            &replacement,
            &["--fingerprint", preview["fingerprint"].as_str().unwrap()],
        ]
        .concat(),
        0,
    );
    assert_eq!(projects("restored", &["show", original_id], 0), archived);
    assert_eq!(
        projects("restored", &["list"], 0)["projects"],
        json!([second])
    );

    assert_eq!(read_plan("restored"), plan);
    assert_eq!(history("restored"), first_history);

    let undo = [
        "preserved.sqlite3",
        "restored",
        "--installed-backup",
        "drafts.sqlite3",
    ];
    let preview = output(
        &temp,
        "workspace",
        &[&["preview-undo-replacement"][..], &undo].concat(),
        0,
    );
    output(
        &temp,
        "workspace",
        &[
            &["undo-replacement"][..],
            &undo,
            &["--fingerprint", preview["fingerprint"].as_str().unwrap()],
        ]
        .concat(),
        0,
    );
    assert_eq!(projects("restored", &["show", original_id], 0), restored);
    assert_eq!(read_plan("restored"), updated_plan);
    assert_eq!(history("restored"), updated_history);
    let cleared = projects(
        "restored",
        &["plan", original_id, "edit", "--clear-open-questions"],
        0,
    );
    assert_eq!(cleared, empty);
    let cleared_revision = revision("restored", "3");
    assert!(cleared_revision["coverage"].is_null() && cleared_revision["openQuestions"].is_null());
    assert!(cleared_revision["updatedAt"].is_string());
    assert_eq!(revision("restored", "1")["coverage"], coverage);
    assert_eq!(read_plan("workspace"), plan);
    assert_eq!(run(&["show", original_id], 0), archived);
    // Workspace restore can supply a revision whose timestamp is malformed.
    let database = temp.path().join("restored/library.sqlite3");
    let mut connection =
        SqliteConnection::connect_with(&SqliteConnectOptions::new().filename(database))
            .await
            .unwrap();
    sqlx::query(
        "UPDATE studio_plan_revisions SET coverage = ?, updated_at = ?
         WHERE project_id = ? AND revision = (SELECT MAX(revision)
             FROM studio_plan_revisions WHERE project_id = ?)",
    )
    .bind(coverage)
    .bind("invalid\u{1b}[31m")
    .bind(original_id)
    .bind(original_id)
    .execute(&mut connection)
    .await
    .unwrap();
    connection.close().await.unwrap();
    for arguments in [
        vec!["plan", original_id],
        vec!["plan", original_id, "edit", "--coverage", "coverage.txt"],
    ] {
        let invalid = projects("restored", &arguments, 1);
        assert_eq!(invalid["error"]["code"], "invalid_stored_data");
        assert!(
            invalid["error"]["message"]
                .as_str()
                .unwrap()
                .contains("Invalid Studio set plan timestamp")
        );
    }
}

#[test]
fn pages_the_earlier_plan_revisions_after_a_new_edit() {
    let temp = tempfile::tempdir().unwrap();
    let run = |arguments: &[&str], code| {
        output(
            &temp,
            "workspace",
            &[&["studio-projects"][..], arguments].concat(),
            code,
        )
    };
    let project = run(&["create", "Draft with revisions"], 0);
    let id = project["projectId"].as_str().unwrap();
    let coverage = temp.path().join("coverage.txt");
    for revision in 1..=26 {
        std::fs::write(&coverage, format!("Coverage {revision}\n")).unwrap();
        run(&["plan", id, "edit", "--coverage", "coverage.txt"], 0);
    }
    let recent = run(&["plan", id, "history"], 0);
    let rows = recent["revisions"].as_array().unwrap();
    assert_eq!(rows.len(), 25);
    assert_eq!(rows.first().unwrap()["revision"], 26);
    assert_eq!(rows.last().unwrap()["revision"], 2);
    assert_eq!(recent["nextBefore"], 2);

    run(&["plan", id, "edit", "--clear-coverage"], 0);
    let remaining = run(&["plan", id, "history", "--before", "2"], 0);
    assert_eq!(
        remaining["revisions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["revision"].as_i64().unwrap())
            .collect::<Vec<_>>(),
        [1],
    );
    assert!(remaining["nextBefore"].is_null());
    assert_eq!(
        run(&["plan", id, "revision", "1"], 0)["coverage"],
        "Coverage 1\n"
    );
    assert!(
        run(&["plan", id, "revision", "28"], 1)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("revision is unavailable")
    );
}

#[test]
fn restores_exact_plan_text_by_appending_a_revision() {
    let temp = tempfile::tempdir().unwrap();
    let run = |arguments: &[&str], code| {
        output(
            &temp,
            "workspace",
            &[&["studio-projects"][..], arguments].concat(),
            code,
        )
    };
    let project = run(&["create", "Restorable plan"], 0);
    let id = project["projectId"].as_str().unwrap();
    let coverage = "First route\r\nFinish past the pier\n";
    let questions = "Does a replay count?\n";
    std::fs::write(temp.path().join("coverage.txt"), coverage).unwrap();
    std::fs::write(temp.path().join("questions.txt"), questions).unwrap();
    run(
        &[
            "plan",
            id,
            "edit",
            "--coverage",
            "coverage.txt",
            "--open-questions",
            "questions.txt",
        ],
        0,
    );
    run(
        &[
            "plan",
            id,
            "edit",
            "--clear-coverage",
            "--clear-open-questions",
        ],
        0,
    );
    std::fs::write(temp.path().join("coverage.txt"), "Different route").unwrap();
    run(&["plan", id, "edit", "--coverage", "coverage.txt"], 0);
    let history = || run(&["plan", id, "history"], 0);
    let before = history();
    let missing = run(&["plan", id, "restore-revision", "100"], 1);
    assert_eq!(missing["error"]["code"], "invalid_studio_project");
    run(&["archive", id], 0);
    let archived = run(&["plan", id, "restore-revision", "1"], 1);
    assert_eq!(archived["error"]["code"], "invalid_studio_project");
    assert_eq!(history(), before);
    run(&["restore", id], 0);

    let restored = run(&["plan", id, "restore-revision", "1"], 0);
    assert_eq!(restored["coverage"], coverage);
    assert_eq!(restored["openQuestions"], questions);
    let restored_history = history();
    assert_eq!(restored_history["revisions"][0]["revision"], 4);
    assert_eq!(
        run(&["plan", id, "revision", "3"], 0)["coverage"],
        "Different route"
    );
    assert_eq!(run(&["plan", id, "restore-revision", "1"], 0), restored);
    assert_eq!(history(), restored_history);

    let cleared = run(&["plan", id, "restore-revision", "2"], 0);
    assert!(cleared["coverage"].is_null() && cleared["openQuestions"].is_null());
    assert_eq!(history()["revisions"][0]["revision"], 5);
    assert_eq!(run(&["plan", id, "revision", "4"], 0)["coverage"], coverage);
}

#[test]
fn transfers_reviewed_metadata_as_a_separate_active_studio_draft() {
    use std::fs;

    let temp = TempDir::new().unwrap();
    let run = |workspace: &str, args: &[&str], expected: i32| {
        output(
            &temp,
            workspace,
            &[&["studio-projects"][..], args].concat(),
            expected,
        )
    };
    let original = run(
        "original",
        &[
            "create",
            "Harbor draft",
            "--system-id",
            "4",
            "--game-id",
            "42",
            "--set-id",
            "70",
        ],
        0,
    );
    let id = original["projectId"].as_str().unwrap();
    fs::write(
        temp.path().join("private-plan.txt"),
        "Private coverage note",
    )
    .unwrap();
    let private_plan = run(
        "original",
        &["plan", id, "edit", "--coverage", "private-plan.txt"],
        0,
    );
    let archived = run("original", &["archive", id], 0);
    let file = temp.path().join("draft.json");

    fs::write(&file, b"keep this existing file").unwrap();
    run("original", &["export", id, "draft.json"], 1);
    assert_eq!(fs::read(&file).unwrap(), b"keep this existing file");
    fs::remove_file(&file).unwrap();
    run("original", &["export", id, "draft.json"], 0);
    let saved_bytes = fs::read(&file).unwrap();

    let review = run("incoming", &["review-package", "draft.json"], 0);
    assert!(!temp.path().join("incoming").exists());
    assert_eq!(
        review["draft"],
        json!({
            "format": "rabbitden-studio-draft",
            "formatVersion": 1,
            "title": "Harbor draft",
            "context": original["context"],
        })
    );
    let fingerprint = review["packageSha256"].as_str().unwrap();
    let import = ["import", "draft.json", "--reviewed-sha256", fingerprint];
    let mut changed = review["draft"].clone();
    changed["title"] = json!("Edited after review");
    fs::write(&file, serde_json::to_vec(&changed).unwrap()).unwrap();
    let stale = run("incoming", &import, 1);
    assert_eq!(stale["error"]["code"], "invalid_studio_project");
    assert!(
        stale["error"]["message"]
            .as_str()
            .unwrap()
            .contains("package changed")
    );
    assert!(!temp.path().join("incoming").exists());

    changed["context"]["gameId"] = Value::Null;
    fs::write(&file, serde_json::to_vec(&changed).unwrap()).unwrap();
    run("incoming", &["review-package", "draft.json"], 1);
    run("incoming", &import, 1);
    assert!(!temp.path().join("incoming").exists());

    fs::write(&file, b" ".repeat(4097)).unwrap();
    run("incoming", &["review-package", "draft.json"], 1);
    assert!(!temp.path().join("incoming").exists());

    fs::write(&file, &saved_bytes).unwrap();
    let collision = temp.path().join("collision");
    fs::create_dir(&collision).unwrap();
    let wal = collision.join("library.sqlite3-wal");
    fs::write(&wal, &saved_bytes).unwrap();
    fs::hard_link(&wal, temp.path().join("alternate.json")).unwrap();
    for selected in ["collision/library.sqlite3-wal", "alternate.json"] {
        let result = run(
            "collision",
            &["import", selected, "--reviewed-sha256", fingerprint],
            1,
        );
        assert_eq!(result["error"]["code"], "invalid_studio_project");
        assert!(
            result["error"]["message"]
                .as_str()
                .unwrap()
                .contains("sidecar files")
        );
        assert_eq!(fs::read(&wal).unwrap(), saved_bytes);
        assert!(!collision.join("library.sqlite3").exists());
    }
    let imported = run("incoming", &import, 0);
    let imported_id = imported["projectId"].as_str().unwrap();
    assert_ne!(imported_id, id);
    assert_eq!(imported["title"], original["title"]);
    assert_eq!(imported["context"], original["context"]);
    assert!(imported["archivedAt"].is_null());
    assert_eq!(run("incoming", &["show", imported_id], 0), imported);
    assert!(run("incoming", &["plan", imported_id], 0)["coverage"].is_null());
    assert_eq!(run("original", &["plan", id], 0), private_plan);
    assert_eq!(run("original", &["show", id], 0), archived);
    assert_eq!(fs::read(&file).unwrap(), saved_bytes);
}

#[test]
fn transfers_explicit_private_plans_with_the_reviewed_project() {
    use std::fs;

    let temp = TempDir::new().unwrap();
    let run = |workspace: &str, args: &[&str], expected: i32| {
        output(
            &temp,
            workspace,
            &[&["studio-projects"][..], args].concat(),
            expected,
        )
    };
    let project = run(
        "source",
        &[
            "create",
            "Portable project",
            "--system-id",
            "7",
            "--game-id",
            "111",
        ],
        0,
    );
    let id = project["projectId"].as_str().unwrap();
    let package = temp.path().join("plan.json");
    assert_eq!(
        run("source", &["export", id, "plan.json", "--include-plan"], 1)["error"]["code"],
        "invalid_studio_project"
    );
    assert!(!package.exists());

    let coverage = format!(
        "Route A\r\n{}",
        "\u{0000}".repeat(64 * 1024 - "Route A\r\n".len())
    );
    let questions = "Which route should earn the final point?\n確認";
    fs::write(temp.path().join("coverage.txt"), &coverage).unwrap();
    fs::write(temp.path().join("questions.txt"), questions).unwrap();
    let saved_plan = run(
        "source",
        &[
            "plan",
            id,
            "edit",
            "--coverage",
            "coverage.txt",
            "--open-questions",
            "questions.txt",
        ],
        0,
    );
    let archived = run("source", &["archive", id], 0);
    run("source", &["export", id, "plan.json", "--include-plan"], 0);
    let exact_bytes = fs::read(&package).unwrap();
    assert!(exact_bytes.len() > 4 * 1024);
    let review = run("destination", &["review-package", "plan.json"], 0);
    assert!(!temp.path().join("destination").exists());
    assert_eq!(review["draft"]["formatVersion"], 2);
    assert_eq!(
        review["draft"]["plan"],
        json!({"coverage": coverage, "openQuestions": questions})
    );
    let fingerprint = review["packageSha256"].as_str().unwrap();
    let import = ["import", "plan.json", "--reviewed-sha256", fingerprint];

    let mut changed = review["draft"].clone();
    changed["plan"]["openQuestions"] = json!("Different after review");
    fs::write(&package, serde_json::to_vec(&changed).unwrap()).unwrap();
    assert_eq!(
        run("destination", &import, 1)["error"]["code"],
        "invalid_studio_project"
    );
    assert!(!temp.path().join("destination").exists());
    changed["plan"]["coverage"] = json!("x".repeat(64 * 1024 + 1));
    fs::write(&package, serde_json::to_vec(&changed).unwrap()).unwrap();
    assert_eq!(
        run("destination", &["review-package", "plan.json"], 1)["error"]["code"],
        "invalid_studio_project"
    );
    fs::write(&package, &exact_bytes).unwrap();

    let imported = run("destination", &import, 0);
    let imported_id = imported["projectId"].as_str().unwrap();
    assert_ne!(imported_id, id);
    assert_eq!(imported["context"], project["context"]);
    assert!(imported["archivedAt"].is_null());
    let imported_plan = run("destination", &["plan", imported_id], 0);
    assert_eq!(imported_plan["coverage"], saved_plan["coverage"]);
    assert_eq!(imported_plan["openQuestions"], saved_plan["openQuestions"]);
    assert_eq!(imported_plan["updatedAt"], imported["createdAt"]);
    let revisions = run("destination", &["plan", imported_id, "history"], 0);
    assert_eq!(revisions["revisions"].as_array().unwrap().len(), 1);
    assert_eq!(revisions["revisions"][0]["revision"], 1);
    assert_eq!(run("source", &["show", id], 0), archived);
    assert_eq!(run("source", &["plan", id], 0), saved_plan);
    assert_eq!(fs::read(package).unwrap(), exact_bytes);
}

#[test]
fn separates_package_note_lines_from_review_headings() {
    let temp = TempDir::new().unwrap();
    let file = temp.path().join("plan.json");
    std::fs::write(
        &file,
        json!({
            "format": "rabbitden-studio-draft",
            "formatVersion": 2,
            "title": "Sample project",
            "context": {},
            "plan": {
                "coverage": "Route A\n\nOpen questions\nCheck route B\nPackage SHA-256 · fake",
                "openQuestions": null
            }
        })
        .to_string(),
    )
    .unwrap();
    let reviewed = Command::new(env!("CARGO_BIN_EXE_raden"))
        .current_dir(temp.path())
        .args([
            "--data-dir",
            "workspace",
            "studio-projects",
            "review-package",
            "plan.json",
        ])
        .output()
        .unwrap();
    assert!(reviewed.status.success(), "{reviewed:?}");
    let stdout = String::from_utf8(reviewed.stdout).unwrap();
    assert!(stdout.contains(
        "Intended coverage\n  | Route A\n  | \n  | Open questions\n  | Check route B\n  | Package SHA-256 · fake\n"
    ));
    assert!(!stdout.lines().any(|line| line == "Open questions"));
    assert_eq!(
        stdout
            .lines()
            .filter(|line| line.starts_with("Package SHA-256"))
            .count(),
        1
    );
    assert!(!temp.path().join("workspace").exists());
}

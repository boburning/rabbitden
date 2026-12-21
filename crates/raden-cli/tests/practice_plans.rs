use serde_json::Value;
use std::{fs, process::Command};
use tempfile::TempDir;

#[test]
fn practice_attempts_keep_the_exact_original_across_replacement_and_undo() {
    let temp = TempDir::new().unwrap();
    let games = temp.path().join("games");
    fs::create_dir(&games).unwrap();
    let cartridge = games.join("practice.nes");
    let save = temp.path().join("original.srm");
    let notes = temp.path().join("attempt.txt");
    fs::write(&cartridge, b"original cartridge").unwrap();
    fs::write(&save, b"original save bytes").unwrap();

    let run = |args: &[&str], expected| {
        let result = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args(["--data-dir", "workspace", "--json"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(expected), "{args:?} {result:?}");
        serde_json::from_slice::<Value>(&result.stdout).unwrap()
    };
    let practice =
        |args: &[&str], expected| run(&[&["practice-plan"][..], args].concat(), expected);
    practice(&["list"], 1);
    assert!(!temp.path().join("workspace").exists());
    run(&["scan", "games"], 0);
    let library = run(&["library"], 0);
    let copy_id = library["entries"][0]["id"].as_str().unwrap();
    let snapshot = run(&["save-snapshot", copy_id, "original.srm"], 0);
    let snapshot_id = snapshot["id"].as_str().unwrap();

    let plan = practice(&["create", snapshot_id, "First checkpoint"], 0);
    let plan_id = plan["plan"]["id"].as_str().unwrap();
    assert_eq!(plan["intendedMode"], "casual");
    assert_eq!(plan["originalSnapshot"], snapshot);
    assert_eq!(plan["scannedCopyState"], "current");
    assert!(plan["scannedOriginalPath"].is_string());
    assert_eq!(practice(&["list"], 0)["plans"][0], plan["plan"]);
    assert_eq!(
        practice(&["create", snapshot_id, "First\nCheckpoint"], 1)["error"]["code"],
        "invalid_practice_plan"
    );
    let other = practice(&["create", snapshot_id, "Separate practice"], 0);
    let other_id = other["plan"]["id"].as_str().unwrap();
    assert_ne!(plan_id, other_id);

    fs::write(&notes, "\u{2003}").unwrap();
    assert_eq!(
        practice(&["record", plan_id, "attempt.txt"], 1)["error"]["code"],
        "invalid_practice_plan"
    );
    for number in 1..=11 {
        let note = format!("Try {number}\r\nPractice route");
        fs::write(&notes, &note).unwrap();
        let attempt = practice(&["record", plan_id, "attempt.txt"], 0);
        assert_eq!(attempt["attempt"], number);
        assert_eq!(attempt["notes"], note);
    }
    let first_page = practice(&["attempts", plan_id], 0);
    assert_eq!(first_page["attempts"].as_array().unwrap().len(), 10);
    assert_eq!(first_page["nextAfterAttempt"], 10);
    let second_page = practice(&["attempts", plan_id, "--after", "10"], 0);
    assert_eq!(second_page["attempts"].as_array().unwrap().len(), 1);
    assert_eq!(second_page["attempts"][0]["attempt"], 11);
    assert!(second_page["nextAfterAttempt"].is_null());
    assert!(
        practice(&["attempts", other_id], 0)["attempts"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    run(&["backup-workspace", "before.sqlite3"], 0);
    fs::write(&cartridge, b"new cartridge version").unwrap();
    run(&["scan", "games"], 0);
    let stale = practice(&["show", plan_id], 0);
    assert_eq!(stale["originalSnapshot"], snapshot);
    assert_eq!(stale["scannedCopyState"], "earlier_version");
    assert!(stale["scannedOriginalPath"].is_null());
    fs::remove_file(&cartridge).unwrap();
    run(&["scan", "games"], 0);
    let missing = practice(&["show", plan_id], 0);
    assert_eq!(missing["originalSnapshot"], snapshot);
    assert_eq!(missing["scannedCopyState"], "missing");
    assert!(missing["scannedOriginalPath"].is_null());
    fs::write(&cartridge, b"new cartridge version").unwrap();
    run(&["scan", "games"], 0);
    fs::write(&notes, "After the scan").unwrap();
    let latest = practice(&["record", plan_id, "attempt.txt"], 0);
    assert_eq!(latest["attempt"], 12);

    run(&["backup-workspace", "preserved.sqlite3"], 0);
    let replacement = [
        "before.sqlite3",
        "workspace",
        "--preserved-backup",
        "preserved.sqlite3",
    ];
    let apply = |preview, command, args: &[&str]| {
        let review = run(&[&[preview][..], args].concat(), 0);
        run(
            &[
                &[command][..],
                args,
                &["--fingerprint", review["fingerprint"].as_str().unwrap()],
            ]
            .concat(),
            0,
        )
    };
    apply("preview-replace", "replace-workspace", &replacement);
    assert_eq!(
        practice(&["attempts", plan_id, "--after", "10"], 0),
        second_page
    );

    let undo = [
        "preserved.sqlite3",
        "workspace",
        "--installed-backup",
        "before.sqlite3",
    ];
    apply("preview-undo-replacement", "undo-replacement", &undo);
    assert_eq!(practice(&["show", plan_id], 0), stale);
    assert_eq!(
        practice(&["attempts", plan_id, "--after", "11"], 0)["attempts"][0],
        latest
    );

    run(&["restore-save-snapshot", snapshot_id, "saved-copy.srm"], 0);
    assert_eq!(
        fs::read(temp.path().join("saved-copy.srm")).unwrap(),
        b"original save bytes"
    );
    assert_eq!(fs::read(&save).unwrap(), b"original save bytes");
    assert_eq!(fs::read(&cartridge).unwrap(), b"new cartridge version");
}

#[test]
fn recovery_reviews_divergent_private_practice_data_with_identical_inventory() {
    let temp = TempDir::new().unwrap();
    fs::create_dir(temp.path().join("games")).unwrap();
    fs::write(
        temp.path().join("games/practice.nes"),
        b"original cartridge",
    )
    .unwrap();
    fs::write(temp.path().join("original.srm"), b"original save").unwrap();
    let run = |workspace: &str, args: &[&str]| {
        let result = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args(["--data-dir", workspace, "--json"])
            .args(args)
            .output()
            .unwrap();
        assert!(result.status.success(), "{args:?} {result:?}");
        serde_json::from_slice::<Value>(&result.stdout).unwrap()
    };
    let live = "workspace";
    let branch = "separate";
    run(live, &["scan", "games"]);
    let library = run(live, &["library"]);
    let copy_id = library["entries"][0]["id"].as_str().unwrap();
    let snapshot = run(live, &["save-snapshot", copy_id, "original.srm"]);
    let snapshot_id = snapshot["id"].as_str().unwrap();
    let create =
        |workspace, title| run(workspace, &["practice-plan", "create", snapshot_id, title]);
    let shared = create(live, "Shared plan");
    let shared_id = shared["plan"]["id"].as_str().unwrap();
    run(live, &["backup-workspace", "common.sqlite3"]);
    fs::create_dir(temp.path().join(branch)).unwrap();
    let preview = run(live, &["preview-restore", "common.sqlite3", branch]);
    run(
        live,
        &[
            "restore-workspace",
            "common.sqlite3",
            branch,
            "--fingerprint",
            preview["fingerprint"].as_str().unwrap(),
        ],
    );

    let note = temp.path().join("note.txt");
    let record = |workspace, plan, text| {
        fs::write(&note, text).unwrap();
        run(workspace, &["practice-plan", "record", plan, "note.txt"])
    };
    let current = record(live, shared_id, "Private destination note");
    let incoming = record(branch, shared_id, "Private incoming note");
    let current_only = create(live, "Private destination plan");
    let current_only_id = current_only["plan"]["id"].as_str().unwrap();
    record(live, current_only_id, "Destination only");
    record(live, current_only_id, "Another destination attempt");
    let incoming_only = create(branch, "Private incoming plan");
    record(
        branch,
        incoming_only["plan"]["id"].as_str().unwrap(),
        "Incoming only",
    );
    run(live, &["backup-workspace", "preserved.sqlite3"]);
    run(branch, &["backup-workspace", "incoming.sqlite3"]);

    let compare = |command, archive, backup_flag, other, attempts| {
        let review = run(live, &[command, archive, live, backup_flag, other]);
        let counts = &review["inventoryComparison"];
        let expected_counts = |backup, destination, changed| serde_json::json!({"onlyInBackup": backup, "onlyInDestination": destination, "changed": changed});
        for key in ["roots", "files", "saveSnapshots"] {
            assert_eq!(counts[key], expected_counts(0, 0, 0));
        }
        assert_eq!(counts["practicePlans"], expected_counts(1, 1, 0));
        assert_eq!(counts["practiceAttempts"], attempts);
        assert!(!review.to_string().contains("Private"));
        review
    };

    let replacement = compare(
        "preview-replace",
        "incoming.sqlite3",
        "--preserved-backup",
        "preserved.sqlite3",
        serde_json::json!({"onlyInBackup": 1, "onlyInDestination": 2, "changed": 1}),
    );
    run(
        live,
        &[
            "replace-workspace",
            "incoming.sqlite3",
            live,
            "--preserved-backup",
            "preserved.sqlite3",
            "--fingerprint",
            replacement["fingerprint"].as_str().unwrap(),
        ],
    );
    assert_eq!(
        run(live, &["practice-plan", "attempts", shared_id])["attempts"][0],
        incoming
    );

    let undo = compare(
        "preview-undo-replacement",
        "preserved.sqlite3",
        "--installed-backup",
        "incoming.sqlite3",
        serde_json::json!({"onlyInBackup": 2, "onlyInDestination": 1, "changed": 1}),
    );
    run(
        live,
        &[
            "undo-replacement",
            "preserved.sqlite3",
            live,
            "--installed-backup",
            "incoming.sqlite3",
            "--fingerprint",
            undo["fingerprint"].as_str().unwrap(),
        ],
    );
    assert_eq!(
        run(live, &["practice-plan", "attempts", shared_id])["attempts"][0],
        current
    );
    assert_eq!(
        run(live, &["practice-plan", "attempts", current_only_id])["attempts"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

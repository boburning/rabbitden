use serde_json::Value;
use std::process::{Command, Output};
use tempfile::TempDir;

fn raden(temp: &TempDir, workspace: &str, args: &[&str]) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_raden"))
        .current_dir(temp.path())
        .args(["--data-dir", workspace, "--json"])
        .args(args)
        .output()
}

fn report(result: Output, expected: i32) -> serde_json::Result<Value> {
    assert_eq!(result.status.code(), Some(expected), "{result:?}");
    serde_json::from_slice(&result.stdout)
}

/// A missing string reads as empty, which no assertion here accepts as a real value.
fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

#[test]
fn blind_keeps_listed_spoilers_hidden_but_allows_one_deliberate_reveal() {
    let temp = TempDir::new().unwrap();
    let run = |workspace: &str, args: &[&str], expected| {
        report(raden(&temp, workspace, args).unwrap(), expected).unwrap()
    };

    // Reading the choice does not create a workspace.
    assert_eq!(
        run("workspace", &["blind", "status"], 1)["error"]["code"],
        "filesystem_error"
    );
    assert!(!temp.path().join("workspace").exists());

    let spoiler = run(
        "workspace",
        &[
            "memories",
            "add",
            "--day",
            "2026-12-01",
            "--title",
            "The narrator was the boss",
            "--spoiler",
            "on",
        ],
        0,
    );
    let off = run("workspace", &["blind", "status"], 0);
    assert_eq!(off["enabled"], false);
    assert!(off["updatedAt"].is_null());
    let revealed = run("workspace", &["memories", "list", "--reveal-spoilers"], 0);
    assert_eq!(revealed["blind"], false);
    assert_eq!(revealed["memories"][0]["title"], spoiler["title"]);

    let on = run("workspace", &["blind", "on"], 0);
    assert_eq!(on["enabled"], true);
    // Saving the same choice again keeps its saved time.
    assert_eq!(run("workspace", &["blind", "on"], 0), on);
    assert_eq!(run("workspace", &["blind", "status"], 0), on);

    // A whole-list reveal stays hidden while Blind is on, in JSON and in text.
    let hidden = run("workspace", &["memories", "list", "--reveal-spoilers"], 0);
    assert_eq!(hidden["blind"], true);
    assert!(hidden["memories"][0]["title"].is_null());
    let plain = Command::new(env!("CARGO_BIN_EXE_raden"))
        .current_dir(temp.path())
        .args([
            "--data-dir",
            "workspace",
            "memories",
            "list",
            "--reveal-spoilers",
        ])
        .output()
        .unwrap();
    let plain = String::from_utf8(plain.stdout).unwrap();
    assert!(!plain.contains("narrator"), "{plain}");
    assert!(plain.contains("Blind is on"), "{plain}");
    // Opening one memory is a deliberate reveal and still works.
    let shown = run(
        "workspace",
        &["memories", "show", text(&spoiler["memoryId"])],
        0,
    );
    assert_eq!(shown["title"], spoiler["title"]);

    // Backup, restore and replacement carry the choice.
    run("workspace", &["backup-workspace", "first.sqlite3"], 0);
    std::fs::create_dir(temp.path().join("restored")).unwrap();
    let preview = run(
        "workspace",
        &["preview-restore", "first.sqlite3", "restored"],
        0,
    );
    run(
        "workspace",
        &[
            "restore-workspace",
            "first.sqlite3",
            "restored",
            "--fingerprint",
            text(&preview["fingerprint"]),
        ],
        0,
    );
    assert_eq!(run("restored", &["blind", "status"], 0), on);
    run("restored", &["backup-workspace", "preserved.sqlite3"], 0);
    let off = run("workspace", &["blind", "off"], 0);
    assert_eq!(off["enabled"], false);
    assert_ne!(off["updatedAt"], on["updatedAt"]);
    run("workspace", &["backup-workspace", "incoming.sqlite3"], 0);
    let replacement = [
        "incoming.sqlite3",
        "restored",
        "--preserved-backup",
        "preserved.sqlite3",
    ];
    let preview = run(
        "workspace",
        &[&["preview-replace"][..], &replacement].concat(),
        0,
    );
    run(
        "workspace",
        &[
            &["replace-workspace"][..],
            &replacement,
            &["--fingerprint", text(&preview["fingerprint"])],
        ]
        .concat(),
        0,
    );
    assert_eq!(run("restored", &["blind", "status"], 0), off);
}

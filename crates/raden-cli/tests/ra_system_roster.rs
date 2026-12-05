use serde_json::{Value, json};
use std::{fs, process::Command};
use tempfile::TempDir;

#[test]
fn validates_and_restores_the_latest_complete_offline_roster() {
    let temp = TempDir::new().unwrap();
    let run = |args: &[&str], expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args(["--data-dir", "live", "--json"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected), "{args:?} {output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let save = |name: &str, capture: &Value| {
        fs::write(temp.path().join(name), serde_json::to_vec(capture).unwrap()).unwrap();
    };
    assert_eq!(run(&["ra-systems"], 0), Value::Null);

    let first = json!({
        "formatVersion": 1,
        "sourceUrl": "https://retroachievements.org/API/API_GetConsoleIDs.php?a=0&g=0",
        "capturedAt": "2026-01-01T00:00:00Z",
        "statusCode": 200,
        "recordCount": 3,
        "response": [
            {"ID": 100, "Name": "Hubs", "Active": true, "IsGameSystem": false},
            {"ID": 7, "Name": "NES/Famicom", "Active": true, "IsGameSystem": true, "IconURL": "https://static.retroachievements.org/assets/images/system/nes.png"},
            {"ID": 0, "Name": "Unknown", "Active": false, "IsGameSystem": true},
        ],
    });
    save("first.json", &first);
    let imported = run(&["import-ra-systems", "first.json"], 0);
    let saved = run(&["ra-systems"], 0);
    assert_eq!(imported["updated"], true);
    assert_eq!(imported["roster"], saved);
    assert_eq!(
        saved["systems"],
        json!([
            {"id": 0, "name": "Unknown", "active": false, "isGameSystem": true},
            {"id": 7, "name": "NES/Famicom", "active": true, "isGameSystem": true},
            {"id": 100, "name": "Hubs", "active": true, "isGameSystem": false},
        ])
    );
    assert_eq!(
        run(&["import-ra-systems", "first.json"], 0)["updated"],
        false
    );
    run(&["backup-workspace", "first.sqlite3"], 0);

    let mut newer = first.clone();
    newer["capturedAt"] = json!("2026-02-01T00:00:00Z");
    newer["response"][1]["Name"] = json!("Nintendo / Famicom");
    newer["sourceUrl"] = json!("https://retroachievements.org/API/API_GetConsoleIDs.php?g=0&a=0");
    let mut filtered = newer.clone();
    filtered["sourceUrl"] =
        json!("https://retroachievements.org/API/API_GetConsoleIDs.php?a=1&g=0");
    let mut ambiguous = newer.clone();
    ambiguous["sourceUrl"] =
        json!("https://retroachievements.org/API/API_GetConsoleIDs.php?a=0&a=0");
    let mut credential_bearing = newer.clone();
    credential_bearing["sourceUrl"] =
        json!("https://retroachievements.org/API/API_GetConsoleIDs.php?a=0&y=fixture");
    let mut incomplete = newer.clone();
    incomplete["response"] = json!([first["response"][1].clone()]);
    let mut repeated = newer.clone();
    repeated["response"][0]["ID"] = json!(7);
    let mut positional = newer.clone();
    positional["response"][0] = json!([100, "Hubs", true, false]);
    for invalid in [
        filtered,
        ambiguous,
        credential_bearing,
        incomplete,
        repeated,
        positional,
    ] {
        save("invalid.json", &invalid);
        run(&["import-ra-systems", "invalid.json"], 1);
        assert_eq!(run(&["ra-systems"], 0), saved);
    }
    save("newer.json", &newer);
    assert_eq!(
        run(&["import-ra-systems", "newer.json"], 0)["updated"],
        true
    );
    let updated = run(&["ra-systems"], 0);
    assert_eq!(updated["systems"][1]["name"], "Nintendo / Famicom");
    assert_eq!(updated["sourceUrl"], newer["sourceUrl"]);
    run(&["import-ra-systems", "first.json"], 1);
    assert_eq!(run(&["ra-systems"], 0), updated);

    run(&["backup-workspace", "newer.sqlite3"], 0);
    let replacement = [
        "first.sqlite3",
        "live",
        "--preserved-backup",
        "newer.sqlite3",
    ];
    let preview = run(&[&["preview-replace"][..], &replacement].concat(), 0);
    run(
        &[
            &["replace-workspace"][..],
            &replacement,
            &["--fingerprint", preview["fingerprint"].as_str().unwrap()],
        ]
        .concat(),
        0,
    );
    assert_eq!(run(&["ra-systems"], 0), saved);
}

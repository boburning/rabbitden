use serde_json::{Value, json};
use std::{fs, process::Command};

#[test]
fn prepares_selected_items_in_order_and_preserves_files_when_some_items_fail() {
    let temp = tempfile::tempdir().unwrap();
    let workspace = temp.path();
    fs::create_dir(workspace.join("games")).unwrap();
    fs::create_dir(workspace.join("outputs")).unwrap();
    let mut cartridge = vec![0_u8; 16 + 16_384];
    cartridge[..5].copy_from_slice(b"NES\x1a\x01");
    fs::write(workspace.join("games/game.nes"), &cartridge).unwrap();
    fs::write(workspace.join("games/bad.zip"), b"PK\x03\x04bad archive").unwrap();
    let listing = json!({
        "formatVersion": 1, "systemId": 7, "pageGameId": 100,
        "sourceUrl": "https://retroachievements.org/game/100/hashes",
        "title": "Synthetic cartridge", "capturedAt": "2026-01-01T00:00:00Z",
        "listedHashCount": 1, "hashes": [{
            "md5": "ce338fe6899778aacfc28414f2d9498b", "labels": ["synthetic"]
        }]
    });
    fs::write(workspace.join("hashes.json"), listing.to_string()).unwrap();
    let run = |args: &[&str], expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(workspace)
            .args(["--data-dir", "data", "--json"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected), "{args:?} {output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    run(&["scan", "games"], 0);
    let library = run(&["library"], 0);
    run(&["import-ra-capture", "hashes.json"], 0);
    let copy_id = |name| {
        library["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["fileName"] == name)
            .unwrap()["id"]
            .as_str()
            .unwrap()
    };
    let item =
        |id, output| json!({"copyId": id, "systemId": 7, "pageGameId": 100, "output": output});
    let first = item(copy_id("game.nes"), "outputs/first.nes");
    let command = ["prepare-ra-batch", "request.json"];
    let request = workspace.join("request.json");
    fs::write(&request, Value::Array(vec![first.clone(); 33]).to_string()).unwrap();
    assert_eq!(run(&command, 1)["error"]["code"], "invalid_stored_data");
    let mut invalid = first.clone();
    invalid["catalogPatch"] = json!("unknown field");
    fs::write(&request, json!([first, invalid]).to_string()).unwrap();
    assert_eq!(run(&command, 1)["error"]["code"], "invalid_stored_data");
    let tuple = json!(["missing", 7, 100, "outputs/tuple.nes", null]);
    fs::write(&request, json!([first, tuple]).to_string()).unwrap();
    assert_eq!(run(&command, 1)["error"]["code"], "invalid_stored_data");
    let duplicate = first
        .to_string()
        .replacen('}', r#", "output":"outputs/duplicate.nes"}"#, 1);
    fs::write(&request, format!("[{first},{duplicate}]")).unwrap();
    assert_eq!(run(&command, 1)["error"]["code"], "invalid_stored_data");
    fs::write(&request, format!("[{first}]{}", " ".repeat(64 * 1024))).unwrap();
    assert_eq!(run(&command, 1)["error"]["code"], "invalid_stored_data");
    assert!(!workspace.join("outputs/first.nes").exists());

    fs::write(
        &request,
        json!([
            first,
            item(copy_id("bad.zip"), "outputs/bad.nes"),
            item(copy_id("game.nes"), "outputs/first.nes"),
            item(copy_id("game.nes"), "missing/child.nes"),
            item(copy_id("game.nes"), "outputs/last.nes"),
        ])
        .to_string(),
    )
    .unwrap();
    let result = run(&command, 1);
    let items = result["items"].as_array().unwrap();
    assert_eq!(items.len(), 5);
    assert_eq!(items[0]["preparation"]["state"], "prepared");
    assert_eq!(items[1]["preparation"]["state"], "copy_rejected");
    assert_eq!(
        items[1]["preparation"]["reason"]["state"],
        "archive_rejected"
    );
    assert_eq!(
        items[1]["preparation"]["reason"]["reason"]["kind"],
        "corrupt"
    );
    assert_eq!(items[2]["preparation"]["state"], "output_exists");
    assert_eq!(items[3]["state"], "failed");
    assert_eq!(items[3]["code"], "filesystem_error");
    assert_eq!(items[4]["preparation"]["state"], "prepared");
    for path in ["games/game.nes", "outputs/first.nes", "outputs/last.nes"] {
        assert_eq!(fs::read(workspace.join(path)).unwrap(), cartridge);
    }
    assert!(!workspace.join("outputs/bad.nes").exists());
    assert_eq!(
        fs::read(workspace.join("games/bad.zip")).unwrap(),
        b"PK\x03\x04bad archive"
    );
}

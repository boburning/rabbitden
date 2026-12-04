use serde_json::Value;
use std::{fs, process::Command};
use tempfile::TempDir;

#[test]
fn reviews_cue_file_order_and_verifies_only_indexed_dependencies() {
    let temp = TempDir::new().unwrap();
    let games = temp.path().join("games");
    let disc = games.join("Disc");
    fs::create_dir_all(disc.join("Music")).unwrap();
    fs::create_dir_all(temp.path().join("other")).unwrap();
    let data = disc.join("Track 1.bin");
    let music = disc.join("Music/Track 2.mp3");
    let cue = disc.join("Disc.CUE");
    fs::write(&data, b"synthetic data").unwrap();
    fs::write(&music, b"synthetic audio").unwrap();
    fs::write(disc.join("opaque.dat"), b"unrecognized format").unwrap();
    fs::write(games.join("external.bin"), b"outside the CUE folder").unwrap();
    fs::write(
        temp.path().join("other/absent.bin"),
        b"other registered root",
    )
    .unwrap();
    let original = concat!(
        "\u{feff}REM FILE \"ignore.txt\" BINARY\r\n",
        "  file \"Track 1.bin\" binary\r\n",
        "    TRACK 01 MODE1/2048\r\n",
        "      INDEX 01 00:00:00\r\n",
        "    track 02 audio\r\n",
        "      INDEX 00 00:02:00\r\n",
        "      index 01 00:04:00\r\n",
        "    TRACK nope AUDIO\r\n",
        "      INDEX 01 00:06:00\r\n",
        "FILE \"Music\\Track 2.mp3\" MP3\r\n",
        "    INDEX 01 00:00:00\r\n",
        "    TRACK 03 AUDIO\r\n",
        "      INDEX 01 00:00:75\r\n",
        "      INDEX 01 00:00:00\r\n",
        "FILE \"Track 1.bin\" BINARY\r\n",
        "FILE ..\\external.bin BINARY\r\n",
        "FILE absent.bin BINARY\r\n",
        "FILE opaque.dat CUSTOM\r\n",
    );
    fs::write(&cue, original).unwrap();
    fs::write(disc.join("Discs.m3u"), "Disc.CUE\n").unwrap();
    let run = |args: &[&str], expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args(["--data-dir", "workspace", "--json"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected), "{args:?} {output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    run(&["scan", "games"], 0);
    run(&["scan", "other"], 0);
    let saved = run(&["library"], 0);
    let entries = saved["entries"].as_array().unwrap();
    let entry = |name: &str| {
        entries
            .iter()
            .find(|entry| entry["fileName"] == name)
            .unwrap()
    };
    let id = entry("Disc.CUE")["id"].as_str().unwrap();
    let inspect = ["inspect-disc-cue", id];
    let verify = ["inspect-disc-cue", id, "--verify-files"];
    let reviewed = run(&inspect, 0);
    assert_eq!(reviewed["sha256"], entry("Disc.CUE")["sha256"]);
    let files = reviewed["files"].as_array().unwrap();
    assert_eq!(
        files
            .iter()
            .map(|file| file["lineNumber"].as_u64().unwrap())
            .collect::<Vec<_>>(),
        [2, 10, 15, 16, 17, 18]
    );
    assert_eq!(files[1]["fileType"], "MP3");
    assert_eq!(files[1]["reference"]["copyId"], entry("Track 2.mp3")["id"]);
    assert_eq!(files[0]["reference"], files[2]["reference"]);
    assert_eq!(files[3]["reference"]["state"], "unusable_path");
    assert_eq!(files[4]["reference"]["state"], "unindexed");
    assert_eq!(files[5]["reference"]["state"], "unsupported_format");
    assert_eq!(
        files[0]["tracks"],
        serde_json::json!([
            {
                "lineNumber": 3, "trackNumber": 1, "mode": "MODE1/2048",
                "indexes": [{"lineNumber": 4, "indexNumber": 1, "fileTime": "00:00:00"}]
            },
            {
                "lineNumber": 5, "trackNumber": 2, "mode": "AUDIO",
                "indexes": [
                    {"lineNumber": 6, "indexNumber": 0, "fileTime": "00:02:00"},
                    {"lineNumber": 7, "indexNumber": 1, "fileTime": "00:04:00"}
                ]
            }
        ])
    );
    assert_eq!(
        files[1]["tracks"],
        serde_json::json!([{
            "lineNumber": 12, "trackNumber": 3, "mode": "AUDIO",
            "indexes": [{"lineNumber": 14, "indexNumber": 1, "fileTime": "00:00:00"}]
        }])
    );
    assert_eq!(files[2]["tracks"], serde_json::json!([]));
    assert_eq!(
        reviewed["trackIssues"],
        serde_json::json!([
            {"lineNumber": 8, "state": "invalid_track"},
            {"lineNumber": 9, "state": "invalid_index"},
            {"lineNumber": 11, "state": "invalid_index"},
            {"lineNumber": 13, "state": "invalid_index"}
        ])
    );
    assert!(files.iter().all(|file| file.get("verification").is_none()));
    let verified = run(&verify, 0);
    for file in &verified["files"].as_array().unwrap()[..3] {
        assert_eq!(file["verification"], "verified");
    }

    let playlist_id = entry("Discs.m3u")["id"].as_str().unwrap();
    let playlist = run(
        &["inspect-disc-playlist", playlist_id, "--verify-tracks"],
        0,
    );
    assert_eq!(playlist["trackReviews"][id]["review"], verified);

    fs::write(&data, b"Synthetic data").unwrap();
    fs::remove_file(&music).unwrap();
    let updated = run(&verify, 0);
    assert_eq!(updated["files"][0]["verification"], "changed");
    assert_eq!(updated["files"][1]["verification"], "unavailable");
    assert_eq!(updated["files"][2]["verification"], "changed");
    assert_eq!(updated["files"][4]["verification"], Value::Null);
    assert_eq!(updated["files"][5]["verification"], Value::Null);
    assert_eq!(run(&inspect, 0), reviewed);
    assert_eq!(run(&["library"], 0), saved);
    assert_eq!(fs::read_to_string(&cue).unwrap(), original);
    assert_eq!(fs::read(&data).unwrap(), b"Synthetic data");

    fs::write(&cue, "FILE \"unterminated BINARY\n").unwrap();
    assert_eq!(run(&verify, 1)["error"]["code"], "invalid_emulator_content");
    run(&["scan", "games"], 0);
    let malformed = run(&verify, 1);
    assert_eq!(malformed["error"]["code"], "invalid_emulator_content");
    assert!(
        malformed["error"]["message"]
            .as_str()
            .unwrap()
            .contains("FILE declaration")
    );
}

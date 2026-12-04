use serde_json::Value;
use std::{fs, process::Command};

#[test]
fn reviews_gdi_tracks_and_playlist_fingerprints_without_writing_inventory() {
    let temp = tempfile::tempdir().unwrap();
    let games = temp.path().join("games");
    let disc = games.join("Disc");
    fs::create_dir_all(disc.join("Tracks")).unwrap();
    let data = disc.join("Tracks/Data Track.bin");
    let audio = disc.join("Sound Track.raw");
    let manifest = disc.join("Game.GDI");
    fs::write(&data, vec![0x41; 2048]).unwrap();
    fs::write(&audio, vec![0; 2352]).unwrap();
    fs::write(disc.join("Pilot's.bin"), vec![0x43; 2048]).unwrap();
    fs::write(disc.join("Game.chd"), b"synthetic CHD placeholder").unwrap();
    let descriptor = concat!(
        "\u{feff}6\r\n",
        "1 0 4 2048 \"Tracks\\Data Track.bin\" 0\r\n",
        "2 450 0 2352 'Sound Track.raw' 0\r\n",
        "\r\n",
        "3 45000 4 2352 ..\\outside.bin 0\r\n",
        "4 45100 4 2352 missing.bin 0\r\n",
        "5 45200 4 512 'Sound Track.raw' 42\r\n",
        "6 45300 4 2048 Pilot's.bin 0\r\n",
    );
    fs::write(&manifest, descriptor).unwrap();
    fs::write(games.join("Discs.m3u"), "Disc/Game.GDI\nDisc/Game.chd\n").unwrap();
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
    let saved = run(&["library"], 0);
    let entries = saved["entries"].as_array().unwrap();
    let entry = |name: &str| {
        entries
            .iter()
            .find(|entry| entry["fileName"] == name)
            .unwrap()
    };
    let id = entry("Game.GDI")["id"].as_str().unwrap();
    let m3u = entry("Discs.m3u")["id"].as_str().unwrap();

    let review = run(&["inspect-disc-gdi", id], 0);
    let primary = &review["tracks"][0];
    assert_eq!(primary["trackNumber"], 1);
    assert_eq!(primary["lineNumber"], 2);
    assert_eq!(primary["startSector"], 0);
    assert_eq!(primary["trackType"], 4);
    assert_eq!(primary["sectorSize"], 2048);
    assert_eq!(primary["fileOffset"], 0);
    assert_eq!(
        primary["reference"]["copyId"],
        entry("Data Track.bin")["id"]
    );
    assert_eq!(
        review["tracks"][1]["reference"]["copyId"],
        entry("Sound Track.raw")["id"]
    );
    assert_eq!(review["tracks"][2]["lineNumber"], 5);
    assert_eq!(review["tracks"][2]["reference"]["state"], "unusable_path");
    assert_eq!(review["tracks"][3]["reference"]["state"], "unindexed");
    assert_eq!(
        review["tracks"][4]["reference"]["state"],
        "unsupported_format"
    );
    assert!(
        review["tracks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|track| track.get("verification").is_none())
    );

    let verify = ["inspect-disc-gdi", id, "--verify-files"];
    let initial = run(&verify, 0);
    assert_eq!(initial["tracks"][0]["verification"], "verified");
    assert_eq!(initial["tracks"][1]["verification"], "verified");
    assert_eq!(initial["tracks"][5]["verification"], "verified");
    assert_eq!(
        initial["tracks"][5]["reference"]["copyId"],
        entry("Pilot's.bin")["id"]
    );
    fs::write(&data, vec![0x42; 2048]).unwrap();
    fs::remove_file(&audio).unwrap();
    let changed = run(&verify, 0);
    assert_eq!(changed["tracks"][0]["verification"], "changed");
    assert_eq!(changed["tracks"][1]["verification"], "unavailable");
    assert!(changed["tracks"][4].get("verification").is_none());

    let playlist = run(&["inspect-disc-playlist", m3u, "--verify-members"], 0);
    assert_eq!(playlist["members"][0]["reference"]["copyId"], id);
    assert_eq!(playlist["members"][0]["verification"], "verified");
    assert_eq!(playlist["members"][1]["verification"], "verified");
    assert_eq!(run(&["library"], 0), saved);

    fs::write(&manifest, "2\n1 0 4 2048 track.bin 0\n").unwrap();
    assert_eq!(run(&verify, 1)["error"]["code"], "invalid_emulator_content");
    run(&["scan", "games"], 0);
    let count = run(&verify, 1);
    assert_eq!(count["error"]["code"], "invalid_emulator_content");
    assert!(
        count["error"]["message"]
            .as_str()
            .unwrap()
            .contains("track count")
    );
}

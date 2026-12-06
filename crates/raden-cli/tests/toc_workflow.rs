use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};
use tempfile::TempDir;

#[test]
fn reviews_cdrdao_track_files_and_preserves_unresolved_sources() {
    let work = TempDir::new().unwrap();
    let root = work.path().join("games");
    let disc = root.join("Disc");
    fs::create_dir_all(disc.join("Audio")).unwrap();
    let data = disc.join("Data Track.bin");
    let audio = disc.join("Audio/Track.wav");
    fs::write(&data, b"synthetic data").unwrap();
    fs::write(&audio, b"synthetic audio").unwrap();
    fs::write(root.join("outside.bin"), b"outside TOC folder").unwrap();
    let toc = disc.join("Disc.TOC");
    let original = concat!(
        "\u{feff}// Edit history\n",
        "CD_ROM FIRST_TRACK_NO7\n",
        "DATAFILE \"Data Track.bin\"\n",
        "TRACKMODE1RW_RAW\n",
        "  DATAFILE \"Data Track.bin\" 00:04:00\n",
        "  DATAFILE \"../outside.bin\"\n",
        "  DATAFILE \"missing.bin\"\n",
        "  DATAFILE \"unterminated\n",
        "  DATAFILE \"Data Track.bin\" \"other.bin\"\n",
        "  DATAFILE \"bad\\q.bin\" TRACKAUDIO AUDIOFILE \"Audio/Track.wav\" 00:00:00 00:04:00\n",
        "  FILE\n    \"Audio/Tr\\141ck.wav\" 0\n",
        "  AUDIOFILE \"\\055\" 0\n",
        "  FIFO \"external-input\" 2352\n",
        "  SILENCE 00:04:00\n",
    );
    fs::write(&toc, original).unwrap();
    fs::write(
        disc.join("Alternate.cue"),
        "FILE \"Data Track.bin\" BINARY\n  TRACK 01 MODE1/2048\n    INDEX 01 00:00:00\n",
    )
    .unwrap();
    fs::write(
        root.join("Discs.m3u"),
        "Disc/Disc.TOC\nDisc/Alternate.cue\nDisc/Disc.TOC\nDisc/Missing.toc\n",
    )
    .unwrap();
    let run = |args: &[&str], expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(work.path())
            .args(["--data-dir", "workspace", "--json"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected), "{args:?} {output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };

    run(&["scan", "games"], 0);
    let inventory = run(&["library"], 0);
    let descriptor = inventory["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["fileName"] == "Disc.TOC")
        .unwrap();
    let entry_id = |filename: &str| {
        inventory["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["fileName"] == filename)
            .unwrap()["id"]
            .as_str()
            .unwrap()
    };
    let id = descriptor["id"].as_str().unwrap();
    let playlist_id = entry_id("Discs.m3u");
    let cue_id = entry_id("Alternate.cue");
    let verify_playlist = ["inspect-disc-playlist", playlist_id, "--verify-tracks"];
    let reviewed = run(&["inspect-disc-toc", id], 0);
    assert_eq!(reviewed["sha256"], descriptor["sha256"]);
    let tracks = reviewed["tracks"].as_array().unwrap();
    assert_eq!(tracks.len(), 2);
    assert_eq!(tracks[0]["trackNumber"], 7);
    assert_eq!(tracks[0]["lineNumber"], 4);
    assert_eq!(tracks[0]["mode"], "MODE1");
    assert_eq!(
        tracks[0]["files"][0]["reference"]["state"],
        "recorded_present"
    );
    assert_eq!(tracks[0]["files"][1]["reference"]["state"], "unusable_path");
    assert_eq!(tracks[0]["files"][2]["reference"]["state"], "unindexed");
    assert_eq!(tracks[1]["trackNumber"], 8);
    assert_eq!(tracks[1]["mode"], "AUDIO");
    assert_eq!(tracks[0]["subchannelMode"], "RW_RAW");
    assert_eq!(tracks[1]["files"][0]["directive"], "AUDIOFILE");
    assert_eq!(tracks[1]["files"][1]["directive"], "FILE");
    // Library relative paths use the platform separator.
    let audio_path = Path::new("Disc").join("Audio").join("Track.wav");
    assert_eq!(
        tracks[1]["files"][0]["relativePath"],
        audio_path.to_str().unwrap()
    );
    assert_eq!(
        tracks[1]["files"][0]["reference"],
        tracks[1]["files"][1]["reference"]
    );
    assert!(
        tracks
            .iter()
            .flat_map(|track| track["files"].as_array().unwrap())
            .all(|file| file.get("verification").is_none())
    );
    assert_eq!(
        reviewed["sourceIssues"],
        json!([
            {"state": "file_before_track", "lineNumber": 3},
            {"state": "invalid_file", "lineNumber": 8},
            {"state": "invalid_file", "lineNumber": 9},
            {"state": "invalid_file", "lineNumber": 10},
            {"state": "unsupported_input", "lineNumber": 13, "directive": "AUDIOFILE"},
            {"state": "unsupported_input", "lineNumber": 14, "directive": "FIFO"}
        ])
    );

    let verify = ["inspect-disc-toc", id, "--verify-files"];
    let verified = run(&verify, 0);
    assert_eq!(
        verified["tracks"][0]["files"][0]["verification"],
        "verified"
    );
    let playlist = run(&verify_playlist, 0);
    assert_eq!(playlist["members"][0]["reference"]["copyId"], id);
    assert_eq!(playlist["members"][1]["reference"]["copyId"], cue_id);
    assert_eq!(
        playlist["members"][2]["reference"],
        playlist["members"][0]["reference"]
    );
    assert_eq!(playlist["members"][3]["reference"]["state"], "unindexed");
    assert_eq!(playlist["trackReviews"].as_object().unwrap().len(), 2);
    assert_eq!(playlist["trackReviews"][id]["state"], "toc");
    assert_eq!(playlist["trackReviews"][id]["review"], verified);
    assert_eq!(playlist["trackReviews"][cue_id]["state"], "cue");
    fs::write(&data, b"Synthetic data").unwrap();
    fs::remove_file(&audio).unwrap();
    let current = run(&verify, 0);
    assert_eq!(current["tracks"][0]["files"][0]["verification"], "changed");
    assert_eq!(
        current["tracks"][1]["files"][0]["verification"],
        "unavailable"
    );
    assert!(
        current["tracks"][0]["files"][1]
            .get("verification")
            .is_none()
    );
    let changed = run(&verify_playlist, 0);
    assert_eq!(changed["trackReviews"][id]["review"], current);
    assert_eq!(run(&["library"], 0), inventory);
    assert_eq!(fs::read_to_string(&toc).unwrap(), original);

    fs::write(&toc, "CD_ROM\n").unwrap();
    assert_eq!(run(&verify, 1)["error"]["code"], "invalid_emulator_content");
    let changed_descriptor = run(&verify_playlist, 0);
    assert_eq!(changed_descriptor["members"][0]["verification"], "changed");
    assert!(changed_descriptor["trackReviews"].get(id).is_none());
    assert_eq!(changed_descriptor["trackReviews"][cue_id]["state"], "cue");
    run(&["scan", "games"], 0);
    assert_eq!(run(&verify, 1)["error"]["code"], "invalid_emulator_content");
    let malformed_descriptor = run(&verify_playlist, 0);
    assert_eq!(malformed_descriptor["trackReviews"][id]["state"], "failed");
    assert_eq!(malformed_descriptor["trackReviews"][cue_id]["state"], "cue");
}

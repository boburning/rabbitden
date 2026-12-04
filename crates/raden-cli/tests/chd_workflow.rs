use serde_json::{Value, json};
use std::{fs, process::Command};

#[test]
fn reviews_a_fingerprinted_chd_header_and_reports_its_parent() {
    let temp = tempfile::tempdir().unwrap();
    let directory = temp.path();
    let discs = directory.join("discs");
    fs::create_dir(&discs).unwrap();
    let mut standalone = vec![0u8; 256];
    standalone[..16].copy_from_slice(b"MComprHD\x00\x00\x00\x7c\x00\x00\x00\x05");
    standalone[16..20].copy_from_slice(b"cdzl");
    standalone[32..40].copy_from_slice(&8512_u64.to_be_bytes());
    standalone[40..48].copy_from_slice(&192_u64.to_be_bytes());
    standalone[48..56].copy_from_slice(&128_u64.to_be_bytes());
    standalone[56..60].copy_from_slice(&4096_u32.to_be_bytes());
    standalone[60..64].copy_from_slice(&512_u32.to_be_bytes());
    standalone[64..84].fill(0x17);
    standalone[84..104].fill(0x22);
    let standalone_path = discs.join("standalone.chd");
    fs::write(&standalone_path, &standalone).unwrap();

    let mut child = standalone.clone();
    child[104..124].fill(0x22);
    fs::write(discs.join("child.CHD"), child).unwrap();
    let mut wrong_parent = standalone.clone();
    wrong_parent[64..84].fill(0x22);
    wrong_parent[84..104].fill(0x33);
    fs::write(discs.join("wrong-parent.chd"), wrong_parent).unwrap();
    let mut uncompressed = standalone.clone();
    uncompressed[16..20].fill(0);
    uncompressed[64..104].fill(0);
    fs::write(discs.join("uncompressed.chd"), uncompressed).unwrap();
    let mut bad_map = standalone.clone();
    bad_map[40..48].copy_from_slice(&u64::MAX.to_be_bytes());
    fs::write(discs.join("bad-map.chd"), bad_map).unwrap();
    let mut bad_units = standalone.clone();
    bad_units[60..64].fill(0);
    fs::write(discs.join("bad-units.chd"), bad_units).unwrap();
    let mut old = standalone.clone();
    old[15] = 4;
    fs::write(discs.join("older.chd"), old).unwrap();
    fs::write(
        discs.join("set.m3u"),
        "standalone.chd\nchild.CHD\nolder.chd\nstandalone.chd\n",
    )
    .unwrap();

    let cli = |args: &[&str], json: bool| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_raden"));
        command
            .current_dir(directory)
            .args(["--data-dir", "workspace"]);
        if json {
            command.arg("--json");
        }
        command.args(args).output().unwrap()
    };
    let run = |args: &[&str], expected| {
        let result = cli(args, true);
        assert_eq!(result.status.code(), Some(expected), "{args:?} {result:?}");
        serde_json::from_slice::<Value>(&result.stdout).unwrap()
    };
    run(&["scan", "discs"], 0);
    let library = run(&["library"], 0);
    let entry = |name| {
        library["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["fileName"] == name)
            .unwrap()
    };
    let copy = |name| entry(name)["id"].as_str().unwrap();
    let inspect = |name, expected| run(&["inspect-disc-chd", copy(name)], expected);
    let playlist = copy("set.m3u");
    let verify_tracks = ["inspect-disc-playlist", playlist, "--verify-tracks"];
    let member_review = run(&["inspect-disc-playlist", playlist, "--verify-members"], 0);
    assert!(member_review.get("trackReviews").is_none());
    let playlist_review = run(&verify_tracks, 0);
    assert_eq!(playlist_review["members"], member_review["members"]);
    let tracks = playlist_review["trackReviews"].as_object().unwrap();
    assert_eq!(tracks.len(), 3);
    for name in ["standalone.chd", "child.CHD"] {
        assert_eq!(tracks[copy(name)]["state"], "chd");
        assert_eq!(tracks[copy(name)]["review"], inspect(name, 0));
    }
    assert_eq!(tracks[copy("older.chd")]["state"], "failed");
    assert_eq!(
        tracks[copy("older.chd")]["code"],
        "invalid_emulator_content"
    );
    let output = cli(&verify_tracks, false);
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        text.matches("The header declares a standalone CHD.")
            .count(),
        1
    );
    assert!(text.contains(&format!(
        "Requires parent CHD with SHA-1 {}",
        "22".repeat(20)
    )));
    assert!(text.contains("Disc review failed."));
    let review = inspect("standalone.chd", 0);
    assert_eq!(review["sha256"], entry("standalone.chd")["sha256"]);
    assert_eq!(review["storedBytes"], 256);
    assert_eq!(review["header"]["logicalBytes"], 8512);
    assert_eq!(review["header"]["hunkBytes"], 4096);
    assert_eq!(review["header"]["unitBytes"], 512);
    assert_eq!(review["header"]["compression"], json!(["cdzl"]));
    assert_eq!(review["header"]["dataSha1"], "17".repeat(20));
    assert!(review["header"]["parentSha1"].is_null());
    assert_eq!(
        inspect("child.CHD", 0)["header"]["parentSha1"],
        "22".repeat(20)
    );
    let parent_check = |child, candidate, code| {
        run(
            &["inspect-disc-chd", child, "--parent-copy", candidate],
            code,
        )
    };
    let child_id = copy("child.CHD");
    let parent_id = copy("standalone.chd");
    let match_report = parent_check(child_id, parent_id, 0);
    assert_eq!(match_report["parentMatch"], "matches_declared_sha1");
    assert_eq!(match_report["child"], inspect("child.CHD", 0));
    assert_eq!(match_report["candidate"], review);
    assert_eq!(
        parent_check(child_id, copy("wrong-parent.chd"), 0)["parentMatch"],
        "different_declared_sha1"
    );
    assert_eq!(
        parent_check(child_id, copy("uncompressed.chd"), 0)["parentMatch"],
        "candidate_sha1_unrecorded"
    );
    assert_eq!(
        parent_check(parent_id, child_id, 0)["parentMatch"],
        "no_parent_required"
    );
    for candidate in [child_id, "missing-copy"] {
        assert_eq!(
            parent_check(child_id, candidate, 1)["error"]["code"],
            "invalid_emulator_content"
        );
    }
    let text = cli(
        &["inspect-disc-chd", child_id, "--parent-copy", parent_id],
        false,
    );
    assert!(text.status.success(), "{text:?}");
    assert!(
        String::from_utf8(text.stdout)
            .unwrap()
            .contains("The candidate declares the required overall SHA-1.")
    );
    for (name, message) in [
        (
            "standalone.chd",
            "The header declares a standalone CHD.".to_owned(),
        ),
        (
            "child.CHD",
            format!("Requires parent CHD with SHA-1 {}", "22".repeat(20)),
        ),
    ] {
        let output = cli(&["inspect-disc-chd", copy(name)], false);
        assert!(output.status.success(), "{output:?}");
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(text.contains(&message));
        assert!(text.contains(&format!("Data SHA-1 {}", "17".repeat(20))));
        assert!(text.contains(&format!("Overall SHA-1 {}", "22".repeat(20))));
    }
    let output = cli(&["inspect-disc-chd", copy("uncompressed.chd")], false);
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("Overall SHA-1 unrecorded"));
    assert!(text.contains("Data SHA-1 unrecorded"));
    for (name, reason) in [
        ("bad-map.chd", "outside the stored file"),
        ("bad-units.chd", "invalid hunk or unit sizes"),
        ("older.chd", "requires version 5"),
    ] {
        let error = inspect(name, 1);
        assert_eq!(error["error"]["code"], "invalid_emulator_content");
        assert!(error["error"]["message"].as_str().unwrap().contains(reason));
    }

    assert_eq!(fs::read(&standalone_path).unwrap(), standalone);
    standalone[255] = 0x37;
    fs::write(&standalone_path, &standalone).unwrap();
    let refusal = inspect("standalone.chd", 1);
    assert_eq!(refusal["error"]["code"], "invalid_emulator_content");
    assert!(
        refusal["error"]["message"]
            .as_str()
            .unwrap()
            .to_ascii_lowercase()
            .contains("rescan")
    );
    assert_eq!(
        parent_check(child_id, parent_id, 1)["error"]["code"],
        "invalid_emulator_content"
    );
    let playlist_review = run(&verify_tracks, 0);
    for index in [0, 3] {
        assert_eq!(playlist_review["members"][index]["verification"], "changed");
    }
    assert!(
        playlist_review["trackReviews"]
            .get(copy("standalone.chd"))
            .is_none()
    );
    assert_eq!(
        playlist_review["trackReviews"][copy("child.CHD")]["state"],
        "chd"
    );
    assert_eq!(run(&["library"], 0), library);
    assert_eq!(fs::read(&standalone_path).unwrap(), standalone);

    fs::remove_file(&standalone_path).unwrap();
    run(&["scan", "discs"], 0);
    standalone[255] = 0;
    fs::write(&standalone_path, &standalone).unwrap();
    let missing = run(&verify_tracks, 0);
    assert_eq!(
        missing["members"][0]["reference"]["state"],
        "recorded_missing"
    );
    assert!(
        missing["trackReviews"]
            .get(copy("standalone.chd"))
            .is_none()
    );
}

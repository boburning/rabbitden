use serde_json::Value;
use std::{
    fs,
    process::{Command, Stdio},
};
use tempfile::TempDir;

#[cfg(target_os = "linux")]
#[test]
fn retroarch_inspection_separates_runtime_build_from_core_declaration() {
    use std::os::unix::fs::PermissionsExt;

    let temp = TempDir::new().unwrap();
    let executable = temp.path().join("retroarch");
    let core = temp.path().join("fixture_libretro.so");
    let info = temp.path().join("fixture_libretro.info");
    fs::write(
        &executable,
        b"#!/bin/sh\n[ \"$#\" -eq 1 ] && [ \"$1\" = --version ] || exit 2\nprintf '%s\\n' 'RetroArch - Frontend for libretro' 'Version: 1.22.2 (Git 69a4f0e) Nov 20 2025' 'Compiler: GCC 64-bit'\n",
    )
    .unwrap();
    fs::set_permissions(&executable, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(&core, b"synthetic core bytes, never loaded").unwrap();
    let declaration =
        "corename = \"Test Core\"\nsystemid = \"test\"\nsupported_extensions = \"a|b\"\n";
    fs::write(&info, declaration).unwrap();

    let run = || {
        Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args(["--data-dir", "unused", "--json", "inspect-retroarch"])
            .arg("--executable")
            .arg(&executable)
            .arg("--core")
            .arg(&core)
            .arg("--core-info")
            .arg(&info)
            .output()
            .unwrap()
    };
    let output = run();
    assert!(output.status.success(), "{output:?}");
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["build"]["version"], "1.22.2");
    assert_eq!(report["build"]["gitRevision"], "69a4f0e");
    assert_eq!(report["build"]["wordSize"], 64);
    assert_eq!(report["coreDeclaration"]["coreName"], "Test Core");
    assert_eq!(
        report["coreDeclaration"]["supportedExtensions"],
        serde_json::json!(["a", "b"])
    );
    assert_eq!(report["coreSha256"].as_str().unwrap().len(), 64);
    assert!(!temp.path().join("unused").exists());

    fs::write(&info, format!("{declaration}systemid = \"conflict\"\n")).unwrap();
    let output = run();
    assert_eq!(output.status.code(), Some(1));
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(failure["error"]["code"], "invalid_emulator_installation");
    assert!(!temp.path().join("unused").exists());
}

#[test]
fn disc_playlist_reviews_ordered_members_in_the_saved_folder_scope() {
    let temp = TempDir::new().unwrap();
    let folder = temp.path().join("library/game");
    fs::create_dir_all(folder.join("discs")).unwrap();
    fs::create_dir_all(temp.path().join("other/game")).unwrap();
    fs::write(folder.join("discs/Disc A.chd"), b"synthetic first disc").unwrap();
    fs::write(folder.join("Disc B.cue"), b"synthetic second disc").unwrap();
    let spaced_name = "\u{a0}Disc B.cue";
    fs::write(folder.join(spaced_name), b"different disc").unwrap();
    fs::write(
        temp.path().join("other/game/Disc C.chd"),
        b"outside the selected root",
    )
    .unwrap();
    let manifest = folder.join("Example.M3U");
    let original = "\u{feff}#EXTM3U\r\n\r\nDisc B.cue\r\ndiscs/Disc A.chd\r\nDisc C.chd\r\n../external.cue\r\nChild.m3u\r\nhttps://example.invalid/disc.chd\r\nDisc B.cue/\r\n\u{a0}Disc B.cue\r\ndisc b.cue\r\n";
    fs::write(&manifest, original).unwrap();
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
    run(&["scan", "library"], 0);
    run(&["scan", "other"], 0);
    let saved = run(&["library"], 0);
    let entries = saved["entries"].as_array().unwrap();
    let get = |name: &str| {
        entries
            .iter()
            .find(|entry| entry["fileName"] == name)
            .unwrap()
    };
    let playlist = get("Example.M3U");
    let playlist_id = playlist["id"].as_str().unwrap();
    let inspect = ["inspect-disc-playlist", playlist_id];
    let result = run(&inspect, 0);
    assert_eq!(result["sha256"], playlist["sha256"]);
    let members = result["members"].as_array().unwrap();
    assert_eq!(members[0]["discNumber"], 1);
    assert_eq!(members[0]["lineNumber"], 3);
    assert_eq!(members[0]["reference"]["copyId"], get("Disc B.cue")["id"]);
    assert_eq!(members[1]["reference"]["copyId"], get("Disc A.chd")["id"]);
    assert_eq!(members[7]["reference"]["copyId"], get(spaced_name)["id"]);
    assert_eq!(
        members
            .iter()
            .map(|member| member["reference"]["state"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "recorded_present",
            "recorded_present",
            "unindexed",
            "unusable_path",
            "unsupported_format",
            "unusable_path",
            "unusable_path",
            "recorded_present",
            "unindexed"
        ]
    );
    assert!(members[3]["relativePath"].is_null());
    let text = Command::new(env!("CARGO_BIN_EXE_raden"))
        .current_dir(temp.path())
        .args(["--data-dir", "workspace"])
        .args(inspect)
        .output()
        .unwrap();
    assert!(text.status.success());
    assert!(
        String::from_utf8(text.stdout)
            .unwrap()
            .contains(get(spaced_name)["sha256"].as_str().unwrap())
    );
    fs::write(temp.path().join("card.srm"), b"synthetic memory card").unwrap();
    let snapshot = run(&["save-snapshot", playlist_id, "card.srm"], 0);
    assert_eq!(snapshot["copySha256"], result["sha256"]);

    let verify = ["inspect-disc-playlist", playlist_id, "--verify-members"];
    let verified = run(&verify, 0);
    assert_eq!(verified["members"][0]["verification"], "verified");
    assert_eq!(verified["members"][1]["verification"], "verified");
    assert!(verified["members"][2].get("verification").is_none());
    assert!(members[1].get("verification").is_none());
    fs::write(folder.join("discs/Disc A.chd"), b"Synthetic first disc").unwrap();
    fs::remove_file(folder.join("Disc B.cue")).unwrap();
    let unverified = run(&verify, 0);
    assert_eq!(unverified["members"][0]["verification"], "unavailable");
    assert_eq!(unverified["members"][1]["verification"], "changed");
    assert_eq!(
        unverified["members"][1]["reference"],
        members[1]["reference"]
    );
    assert_eq!(unverified["members"][7]["verification"], "verified");
    assert_eq!(run(&inspect, 0), result);
    run(&["scan", "library"], 0);
    let missing = run(&inspect, 0);
    assert_eq!(
        missing["members"][0]["reference"]["state"],
        "recorded_missing"
    );
    assert_eq!(
        missing["members"][0]["reference"]["copyId"],
        get("Disc B.cue")["id"]
    );

    let changed = original.replacen("Disc B.cue\r\n", "Disc D.cue\r\n", 1);
    assert_eq!(changed.len(), original.len());
    fs::write(&manifest, &changed).unwrap();
    assert_eq!(run(&inspect, 1)["error"]["code"], "invalid_disc_playlist");
    run(&["scan", "library"], 0);
    let reviewed = run(&inspect, 0);
    assert_ne!(reviewed["sha256"], playlist["sha256"]);
    assert_eq!(reviewed["members"][0]["reference"]["state"], "unindexed");
    let history = run(&["save-snapshots", playlist_id], 0);
    assert_eq!(history["snapshots"][0]["copySha256"], result["sha256"]);
    assert_eq!(fs::read_to_string(&manifest).unwrap(), changed);
}

#[cfg(windows)]
#[test]
fn disc_review_refuses_a_substitute_ntfs_folder_with_identical_files() {
    use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};

    let temp = TempDir::new().unwrap();
    let root = temp.path().join("games");
    let replacement = temp.path().join("replacement");
    let original = temp.path().join("original");
    let mut chd = [0; 256];
    chd[..16].copy_from_slice(b"MComprHD\x00\x00\x00\x7c\x00\x00\x00\x05");
    chd[16..20].copy_from_slice(b"cdzl");
    chd[32..40].copy_from_slice(&8512_u64.to_be_bytes());
    chd[40..48].copy_from_slice(&192_u64.to_be_bytes());
    chd[56..60].copy_from_slice(&4096_u32.to_be_bytes());
    chd[60..64].copy_from_slice(&512_u32.to_be_bytes());
    let mut wbfs = [0; 32 * 1024];
    wbfs[..4].copy_from_slice(b"WBFS");
    wbfs[4..8].copy_from_slice(&128_u32.to_be_bytes());
    wbfs[8..10].copy_from_slice(&[9, 15]);
    let mut usb_extreme = [0; 64];
    usb_extreme[..12].copy_from_slice(b"First Volume");
    usb_extreme[32..46].copy_from_slice(b"ul.SLUS_123.45");
    usb_extreme[47] = 1;
    usb_extreme[48] = 0x14;
    usb_extreme[53] = 0x08;
    let mut pbp = [0; 0x2000];
    pbp[..4].copy_from_slice(b"\0PBP");
    for offset in pbp[8..36].as_chunks_mut::<4>().0 {
        *offset = 40_u32.to_le_bytes();
    }
    pbp[36..40].copy_from_slice(&0x1000_u32.to_le_bytes());
    pbp[0x1000..0x100c].copy_from_slice(b"PSISOIMG0000");
    for (offset, value) in [(2, 0xa0), (7, 1), (12, 0xa1), (17, 1), (22, 0xa2), (32, 1)] {
        pbp[0x1800 + offset] = value;
    }
    let files: [(&str, &[u8]); 10] = [
        ("Game.m3u", b"Game.cue\n"),
        (
            "Game.cue",
            b"FILE \"Track.bin\" BINARY\n  TRACK 01 MODE1/2352\n    INDEX 01 00:00:00\n",
        ),
        ("Track.bin", &[0x25; 2352]),
        ("Game.srm", b"existing save"),
        ("Game.chd", &chd),
        ("Game.pbp", &pbp),
        ("Volume.wbfs", &wbfs),
        ("Volume.wbf1", &[0x35; 32 * 1024]),
        ("ul.cfg", &usb_extreme),
        ("ul.D50254E9.SLUS_123.45.00", b"indexed split image part"),
    ];
    for directory in [&root, &replacement] {
        fs::create_dir(directory).unwrap();
        for (name, bytes) in files {
            fs::write(directory.join(name), bytes).unwrap();
        }
    }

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

    let scan = run(&["scan", "games"], 0);
    let root_id = scan["rootId"].as_str().unwrap();
    let has_ntfs_binding = tokio::runtime::Runtime::new().unwrap().block_on(async {
        let options = SqliteConnectOptions::new()
            .filename(temp.path().join("workspace/library.sqlite3"))
            .read_only(true);
        let mut connection = SqliteConnection::connect_with(&options).await.unwrap();
        sqlx::query_scalar::<_, bool>(
            "SELECT windows_ntfs_identity IS NOT NULL FROM library_roots WHERE id = ?",
        )
        .bind(root_id)
        .fetch_one(&mut connection)
        .await
        .unwrap()
    });
    if !has_ntfs_binding {
        return;
    }

    let inventory = run(&["library"], 0);
    let id = |name| {
        inventory["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["fileName"] == name)
            .unwrap()["id"]
            .as_str()
            .unwrap()
    };
    let playlist = id("Game.m3u");
    let cue = id("Game.cue");
    let inspections: [&[&str]; 8] = [
        &["inspect-disc-playlist", playlist],
        &["inspect-disc-playlist", playlist, "--verify-members"],
        &["inspect-disc-playlist", playlist, "--verify-tracks"],
        &["inspect-disc-cue", cue, "--verify-files"],
        &["inspect-disc-chd", id("Game.chd")],
        &["inspect-disc-pbp", id("Game.pbp")],
        &["inspect-disc-wbfs", id("Volume.wbfs"), "--verify-files"],
        &[
            "inspect-disc-usb-extreme",
            id("ul.cfg"),
            "--entry",
            "1",
            "--verify-files",
        ],
    ];
    let expected = inspections.map(|args| run(args, 0));
    assert_eq!(expected[2]["members"][0]["verification"], "verified");
    assert_eq!(expected[2]["trackReviews"][cue]["state"], "cue");
    assert_eq!(expected[3]["files"][0]["verification"], "verified");
    assert_eq!(expected[4]["header"]["logicalBytes"], 8512);
    assert_eq!(
        expected[5]["discHeaderOffsets"],
        serde_json::json!([0x1000])
    );
    assert_eq!(expected[6]["continuations"][0]["verification"], "verified");
    assert_eq!(
        expected[7]["selected"]["parts"][0]["verification"],
        "verified"
    );

    fs::rename(&root, &original).unwrap();
    fs::rename(&replacement, &root).unwrap();
    for args in inspections {
        assert_eq!(run(args, 1)["error"]["code"], "root_binding_changed");
    }
    assert_eq!(run(&["library"], 0), inventory);

    fs::rename(&root, &replacement).unwrap();
    fs::rename(&original, &root).unwrap();
    assert_eq!(inspections.map(|args| run(args, 0)), expected);
    for directory in [&root, &replacement] {
        for (name, bytes) in files {
            assert_eq!(fs::read(directory.join(name)).unwrap(), bytes);
        }
    }
}

#[test]
fn saved_snapshot_comparison_separates_byte_equality_from_copy_identity() {
    let temp = TempDir::new().unwrap();
    let games = temp.path().join("games");
    fs::create_dir(&games).unwrap();
    let origin = games.join("origin.nes");
    let other = games.join("other.nes");
    let save = temp.path().join("save.srm");
    fs::write(&origin, b"same cartridge").unwrap();
    fs::write(&other, b"same cartridge").unwrap();
    fs::write(&save, b"earlier save").unwrap();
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
    run(&["scan", "games"], 0);
    let library = run(&["library"], 0);
    let copy = |name| {
        library["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["fileName"] == name)
            .unwrap()["id"]
            .as_str()
            .unwrap()
    };
    let original = run(&["save-snapshot", copy("origin.nes"), "save.srm"], 0);
    let other_copy = run(&["save-snapshot", copy("other.nes"), "save.srm"], 0);
    let original_id = original["id"].as_str().unwrap();
    let compare = |second: &Value| {
        run(
            &[
                "compare-save-snapshots",
                original_id,
                second["id"].as_str().unwrap(),
            ],
            0,
        )
    };
    let result = compare(&other_copy);
    assert_eq!(result["first"], original);
    assert_eq!(result["second"], other_copy);
    assert_eq!(result["bytesMatch"], true);
    assert_eq!(result["sameCopyVersion"], false);
    assert_eq!(compare(&original)["sameCopyVersion"], true);

    fs::write(&save, b"later save").unwrap();
    let later = run(&["save-snapshot", copy("origin.nes"), "save.srm"], 0);
    let result = compare(&later);
    assert_eq!(result["bytesMatch"], false);
    assert_eq!(result["sameCopyVersion"], true);

    fs::write(&origin, b"new cartridge revision").unwrap();
    run(&["scan", "games"], 0);
    let inventory = run(&["library"], 0);
    let revised = run(&["save-snapshot", copy("origin.nes"), "save.srm"], 0);
    assert_eq!(revised["copyId"], original["copyId"]);
    assert_eq!(compare(&revised)["sameCopyVersion"], false);
    assert_eq!(
        run(&["compare-save-snapshots", original_id, "unknown"], 1)["error"]["code"],
        "invalid_save_snapshot"
    );
    assert_eq!(run(&["library"], 0), inventory);
    assert_eq!(fs::read(origin).unwrap(), b"new cartridge revision");
    assert_eq!(fs::read(other).unwrap(), b"same cartridge");
    assert_eq!(fs::read(save).unwrap(), b"later save");
}

#[test]
fn save_snapshot_commands_preserve_the_original_and_survive_workspace_restore() {
    let temp = TempDir::new().unwrap();
    for name in ["games", "recovered"] {
        fs::create_dir(temp.path().join(name)).unwrap();
    }
    fs::write(temp.path().join("games/example.nes"), b"synthetic game").unwrap();
    let original = temp.path().join("save.srm");
    fs::write(&original, b"earlier save").unwrap();
    let command = |workspace, args: &[&str], expected| {
        let run = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args(["--data-dir", workspace, "--json"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(run.status.code(), Some(expected), "{args:?} {run:?}");
        serde_json::from_slice::<Value>(&run.stdout).unwrap()
    };
    let run = |args: &[&str], expected| command("live", args, expected);
    run(&["scan", "games"], 0);
    let library = run(&["library"], 0);
    let copy = &library["entries"][0];
    let copy_id = copy["id"].as_str().unwrap();
    let database_alias = temp.path().join("database-alias.srm");
    fs::hard_link(temp.path().join("live/library.sqlite3"), &database_alias).unwrap();
    assert_eq!(
        run(&["save-snapshot", copy_id, "database-alias.srm"], 1)["error"]["code"],
        "invalid_save_snapshot"
    );
    fs::remove_file(database_alias).unwrap();

    let saved = run(&["save-snapshot", copy_id, "save.srm"], 0);
    let snapshot_id = saved["id"].as_str().unwrap();
    assert_eq!(saved["copySha256"], copy["sha256"]);
    assert_eq!(saved["sizeBytes"], b"earlier save".len());
    let compare = ["compare-save-snapshot", snapshot_id, "save.srm"];
    assert_eq!(run(&compare, 0)["bytesMatch"], true);
    fs::write(&original, b"progress since snapshot").unwrap();
    assert_eq!(run(&compare, 0)["bytesMatch"], false);
    assert_eq!(
        run(&["restore-save-snapshot", snapshot_id, "save.srm"], 1)["error"]["code"],
        "backup_destination_in_use"
    );
    assert_eq!(fs::read(&original).unwrap(), b"progress since snapshot");

    run(&["backup-workspace", "workspace.sqlite3"], 0);
    let preview = run(&["preview-restore", "workspace.sqlite3", "recovered"], 0);
    run(
        &[
            "restore-workspace",
            "workspace.sqlite3",
            "recovered",
            "--fingerprint",
            preview["fingerprint"].as_str().unwrap(),
        ],
        0,
    );
    let history = command("recovered", &["save-snapshots", copy_id], 0);
    assert_eq!(&history["snapshots"][0], &saved);
    fs::rename(temp.path().join("games"), temp.path().join("offline")).unwrap();
    let restored = command(
        "recovered",
        &["restore-save-snapshot", snapshot_id, "restored.srm"],
        0,
    );
    assert_eq!(restored["sha256"], saved["sha256"]);
    assert_eq!(
        fs::read(temp.path().join("restored.srm")).unwrap(),
        b"earlier save"
    );

    fs::rename(
        temp.path().join("restored.srm"),
        temp.path().join("received.srm"),
    )
    .unwrap();
    let receipt = restored.to_string();
    fs::write(temp.path().join("receipt.json"), &receipt).unwrap();
    fs::write(temp.path().join("edited.srm"), b"Earlier save").unwrap();
    let verify =
        |name, save, expected| command("unopened", &["verify-restored-save", name, save], expected);
    let checked = verify("receipt.json", "received.srm", 0);
    assert_eq!(checked["bytesMatch"], true);
    assert_eq!(checked["sha256"], saved["sha256"]);
    assert_eq!(checked["snapshotId"], snapshot_id);
    assert_eq!(verify("receipt.json", "edited.srm", 1)["bytesMatch"], false);
    let handoff = serde_json::json!({
        "format": "rabbitden-save-handoff-v1",
        "snapshotId": snapshot_id,
        "sizeBytes": saved["sizeBytes"],
        "sha256": saved["sha256"],
    });
    fs::write(temp.path().join("handoff.json"), handoff.to_string()).unwrap();
    assert_eq!(verify("handoff.json", "received.srm", 0), checked);
    assert_eq!(verify("handoff.json", "edited.srm", 1)["bytesMatch"], false);
    let mut unknown = handoff;
    unknown["format"] = serde_json::Value::String("rabbitden-save-handoff-v2".into());
    fs::write(temp.path().join("unknown.json"), unknown.to_string()).unwrap();
    let portable_copy = command(
        "receiver",
        &[
            "copy-restored-save",
            "handoff.json",
            "received.srm",
            "portable.srm",
        ],
        0,
    );
    assert_eq!(portable_copy["snapshotId"], snapshot_id);
    assert_eq!(portable_copy["sha256"], saved["sha256"]);
    assert_eq!(
        fs::read(temp.path().join("portable.srm")).unwrap(),
        b"earlier save"
    );
    fs::write(temp.path().join("bad.json"), b"[]").unwrap();
    fs::write(temp.path().join("oversize.json"), vec![b' '; 65_537]).unwrap();
    for receipt in ["bad.json", "oversize.json", "unknown.json"] {
        assert_eq!(
            verify(receipt, "received.srm", 1)["error"]["code"],
            "invalid_save_snapshot"
        );
    }
    assert!(!temp.path().join("unopened").exists());
    assert_eq!(
        fs::read_to_string(temp.path().join("receipt.json")).unwrap(),
        receipt
    );
    assert_eq!(
        fs::read(temp.path().join("received.srm")).unwrap(),
        b"earlier save"
    );
    assert_eq!(
        fs::read(temp.path().join("edited.srm")).unwrap(),
        b"Earlier save"
    );

    let copy_received = |save, output, expected| {
        command(
            "receiver",
            &["copy-restored-save", "receipt.json", save, output],
            expected,
        )
    };
    let copied = copy_received("received.srm", "kept-copy.srm", 0);
    assert_eq!(copied["snapshotId"], snapshot_id);
    assert_eq!(copied["sha256"], restored["sha256"]);
    assert_eq!(copied["sizeBytes"], restored["sizeBytes"]);
    assert_eq!(
        copy_received("received.srm", "edited.srm", 1)["error"]["code"],
        "backup_destination_in_use"
    );
    assert_eq!(
        copy_received("edited.srm", "unused.srm", 1)["error"]["code"],
        "invalid_save_snapshot"
    );
    assert!(!temp.path().join("receiver").exists());
    assert!(!temp.path().join("unused.srm").exists());
    fs::write(temp.path().join("copied.json"), copied.to_string()).unwrap();
    assert_eq!(
        verify("copied.json", "kept-copy.srm", 0)["bytesMatch"],
        true
    );
    assert_eq!(
        fs::read(temp.path().join("edited.srm")).unwrap(),
        b"Earlier save"
    );
    assert_eq!(
        fs::read(temp.path().join("received.srm")).unwrap(),
        b"earlier save"
    );
    assert_eq!(
        fs::read_to_string(temp.path().join("receipt.json")).unwrap(),
        receipt
    );

    let latest = run(&["save-snapshot", copy_id, "save.srm"], 0);
    let latest_id = latest["id"].as_str().unwrap();
    run(&["backup-workspace", "preserved.sqlite3"], 0);
    let replace = [
        "workspace.sqlite3",
        "live",
        "--preserved-backup",
        "preserved.sqlite3",
    ];
    let review = run(&[&["preview-replace"][..], &replace].concat(), 0);
    let reviewed = [review["fingerprint"].as_str().unwrap()];
    run(
        &[
            &["replace-workspace"][..],
            &replace,
            &["--fingerprint"],
            &reviewed,
        ]
        .concat(),
        0,
    );
    assert_eq!(
        run(&["save-snapshots", copy_id], 0)["snapshots"],
        serde_json::json!([saved])
    );
    run(
        &["restore-save-snapshot", snapshot_id, "replacement.srm"],
        0,
    );
    assert_eq!(
        fs::read(temp.path().join("replacement.srm")).unwrap(),
        b"earlier save"
    );
    let undo = [
        "preserved.sqlite3",
        "live",
        "--installed-backup",
        "workspace.sqlite3",
    ];
    let review = run(&[&["preview-undo-replacement"][..], &undo].concat(), 0);
    let reviewed = [review["fingerprint"].as_str().unwrap()];
    run(
        &[
            &["undo-replacement"][..],
            &undo,
            &["--fingerprint"],
            &reviewed,
        ]
        .concat(),
        0,
    );
    assert_eq!(
        run(&["compare-save-snapshot", latest_id, "save.srm"], 0)["bytesMatch"],
        true
    );
    run(&["restore-save-snapshot", latest_id, "undo-save.srm"], 0);
    assert_eq!(
        fs::read(temp.path().join("undo-save.srm")).unwrap(),
        b"progress since snapshot"
    );
    assert_eq!(fs::read(&original).unwrap(), b"progress since snapshot");
}

#[cfg(unix)]
#[test]
fn shared_workspace_refuses_save_snapshot_creation_and_replacement() {
    use std::os::unix::fs::PermissionsExt;

    let temp = tempfile::tempdir_in("/tmp").unwrap();
    fs::set_permissions(temp.path(), fs::Permissions::from_mode(0o755)).unwrap();
    fs::create_dir(temp.path().join("games")).unwrap();
    fs::write(temp.path().join("games/example.nes"), b"synthetic game").unwrap();
    fs::write(temp.path().join("save.srm"), b"synthetic save").unwrap();
    let run = |workspace, args: &[&str], expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args(["--data-dir", workspace, "--json"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected), "{args:?} {output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    for workspace in ["private", "shared"] {
        run(workspace, &["scan", "games"], 0);
        fs::set_permissions(
            temp.path().join(workspace),
            fs::Permissions::from_mode(0o755),
        )
        .unwrap();
    }
    let private_database = temp.path().join("private/library.sqlite3");
    assert_eq!(
        fs::metadata(private_database).unwrap().permissions().mode() & 0o077,
        0
    );
    let private = run("private", &["library"], 0);
    let private_copy = private["entries"][0]["id"].as_str().unwrap();
    run("private", &["save-snapshot", private_copy, "save.srm"], 0);
    run("private", &["backup-workspace", "incoming.sqlite3"], 0);

    let shared_database = temp.path().join("shared/library.sqlite3");
    fs::set_permissions(shared_database, fs::Permissions::from_mode(0o644)).unwrap();
    let shared = run("shared", &["library"], 0);
    let shared_copy = shared["entries"][0]["id"].as_str().unwrap();
    let refusal = run("shared", &["save-snapshot", shared_copy, "save.srm"], 1);
    assert_eq!(refusal["error"]["code"], "invalid_save_snapshot");
    run("shared", &["backup-workspace", "preserved.sqlite3"], 0);
    let refusal = run(
        "shared",
        &[
            "preview-replace",
            "incoming.sqlite3",
            "shared",
            "--preserved-backup",
            "preserved.sqlite3",
        ],
        1,
    );
    assert_eq!(refusal["error"]["code"], "invalid_save_snapshot");
    assert_eq!(
        run("shared", &["save-snapshots", shared_copy], 0)["snapshots"],
        serde_json::json!([])
    );
}

#[test]
fn occupied_replacement_rejects_database_aliases_and_backup_sidecar_paths() {
    let temp = TempDir::new().unwrap();
    for directory in ["games", "owner", "alias"] {
        fs::create_dir(temp.path().join(directory)).unwrap();
    }
    fs::write(temp.path().join("games/fixture.bin"), b"game fixture").unwrap();
    let run = |arguments: &[&str], expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args(["--data-dir", "source", "--json"])
            .args(arguments)
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(expected),
            "{arguments:?} {output:?}"
        );
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    run(&["scan", "games"], 0);
    run(&["backup-workspace", "archive.sqlite3"], 0);
    let keep = run(&["preview-restore", "archive.sqlite3", "owner"], 0);
    run(
        &[
            "restore-workspace",
            "archive.sqlite3",
            "owner",
            "--fingerprint",
            keep["fingerprint"].as_str().unwrap(),
        ],
        0,
    );
    let preview = |incoming, destination, preserved| {
        run(
            &[
                "preview-replace",
                incoming,
                destination,
                "--preserved-backup",
                preserved,
            ],
            1,
        )
    };
    let database = temp.path().join("owner/library.sqlite3");
    let alias = temp.path().join("alias/library.sqlite3");
    let old_bytes = fs::read(&database).unwrap();
    fs::hard_link(&database, &alias).unwrap();
    let blocked = preview("archive.sqlite3", "alias", "archive.sqlite3");
    assert!(
        blocked["error"]["message"]
            .as_str()
            .unwrap()
            .contains("is linked")
    );
    assert_eq!(fs::read(&database).unwrap(), old_bytes);
    assert!(!temp.path().join("alias/library.sqlite3-wal").exists());
    fs::remove_file(alias).unwrap();

    let archive = fs::read(temp.path().join("archive.sqlite3")).unwrap();
    let sidecar = temp.path().join("owner/library.sqlite3-shm");
    fs::write(&sidecar, &archive).unwrap();
    for (incoming, preserved) in [
        ("archive.sqlite3", "owner/library.sqlite3-shm"),
        ("owner/library.sqlite3-shm", "archive.sqlite3"),
    ] {
        let error = preview(incoming, "owner", preserved);
        assert!(
            error["error"]["message"]
                .as_str()
                .unwrap()
                .contains("sidecar paths")
        );
        assert_eq!(fs::read(&sidecar).unwrap(), archive);
    }
    fs::remove_file(sidecar).unwrap();

    let unrelated = temp.path().join("other");
    fs::write(&unrelated, b"unrelated file").unwrap();
    fs::hard_link(
        &unrelated,
        temp.path().join("owner/library.sqlite3-journal"),
    )
    .unwrap();
    let blocked = preview("archive.sqlite3", "owner", "archive.sqlite3");
    assert!(
        blocked["error"]["message"]
            .as_str()
            .unwrap()
            .contains("is linked")
    );
    assert_eq!(fs::read(unrelated).unwrap(), b"unrelated file");
    assert_eq!(fs::read(database).unwrap(), old_bytes);
}

#[test]
fn occupied_replacement_requires_a_current_review_and_preserves_both_backups() {
    let temp = TempDir::new().unwrap();
    let incoming_games = temp.path().join("incoming-games");
    let local_games = temp.path().join("local-games");
    fs::create_dir(&incoming_games).unwrap();
    fs::create_dir(&local_games).unwrap();
    fs::create_dir(temp.path().join("kept")).unwrap();
    fs::write(incoming_games.join("incoming.bin"), b"incoming source").unwrap();
    fs::write(local_games.join("existing.bin"), b"destination source").unwrap();
    fs::write(
        local_games.join("second.bin"),
        b"another destination source",
    )
    .unwrap();

    let run = |directory: &str, arguments: &[&str], expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args(["--data-dir", directory, "--json"])
            .args(arguments)
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(expected),
            "{arguments:?} {output:?}"
        );
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    run("source", &["scan", "incoming-games"], 0);
    let source = run("source", &["library"], 0);
    run("source", &["backup-workspace", "incoming.sqlite3"], 0);
    run("destination", &["scan", "local-games"], 0);
    run(
        "destination",
        &["backup-workspace", "old-preserved.sqlite3"],
        0,
    );
    let preview = |backup, expected| {
        run(
            "destination",
            &[
                "preview-replace",
                "incoming.sqlite3",
                "destination",
                "--preserved-backup",
                backup,
            ],
            expected,
        )
    };
    let replace = |backup, fingerprint, expected| {
        run(
            "destination",
            &[
                "replace-workspace",
                "incoming.sqlite3",
                "destination",
                "--preserved-backup",
                backup,
                "--fingerprint",
                fingerprint,
            ],
            expected,
        )
    };
    let reviewed = preview("old-preserved.sqlite3", 0);
    assert_eq!(reviewed["inventoryComparison"]["files"]["onlyInBackup"], 1);
    assert_eq!(
        reviewed["inventoryComparison"]["files"]["onlyInDestination"],
        2
    );
    fs::write(local_games.join("later.bin"), b"saved after review").unwrap();
    run("destination", &["scan", "local-games"], 0);
    let prior = run("destination", &["library"], 0);
    let stale = replace(
        "old-preserved.sqlite3",
        reviewed["fingerprint"].as_str().unwrap(),
        1,
    );
    assert_eq!(stale["error"]["code"], "workspace_restore_unavailable");
    assert_eq!(run("destination", &["library"], 0), prior);

    run("destination", &["backup-workspace", "preserved.sqlite3"], 0);
    let backup_path = temp.path().join("preserved.sqlite3");
    let preserved_bytes = fs::read(&backup_path).unwrap();
    let incoming_path = temp.path().join("incoming.sqlite3");
    let incoming_bytes = fs::read(&incoming_path).unwrap();
    let old_page = run("destination", &["library-page", "--page-size", "1"], 0);
    let cursor = old_page["nextCursor"].as_str().unwrap();
    let old_history = run("destination", &["scan-jobs", "--page-size", "1"], 0);
    let history_cursor = old_history["nextCursor"].as_str().unwrap();
    let review = preview("preserved.sqlite3", 0);
    let fingerprint = review["fingerprint"].as_str().unwrap();
    let wrong = replace(
        "preserved.sqlite3",
        reviewed["fingerprint"].as_str().unwrap(),
        1,
    );
    assert_eq!(wrong["error"]["code"], "workspace_restore_changed");
    let applied = replace("preserved.sqlite3", fingerprint, 0);
    assert_ne!(applied["revision"], old_page["revision"]);
    assert_eq!(run("destination", &["library"], 0), source);
    let stale_page = run(
        "destination",
        &["library-page", "--page-size", "1", "--cursor", cursor],
        1,
    );
    assert_eq!(stale_page["error"]["code"], "library_changed");
    let stale_history = run(
        "destination",
        &["scan-jobs", "--page-size", "1", "--cursor", history_cursor],
        1,
    );
    assert_eq!(stale_history["error"]["code"], "invalid_scan_job_page");
    assert_eq!(fs::read(backup_path).unwrap(), preserved_bytes);
    assert_eq!(fs::read(incoming_path).unwrap(), incoming_bytes);
    assert_eq!(
        fs::read(incoming_games.join("incoming.bin")).unwrap(),
        b"incoming source"
    );
    assert_eq!(
        fs::read(local_games.join("later.bin")).unwrap(),
        b"saved after review"
    );

    let keep = run(
        "destination",
        &["preview-restore", "preserved.sqlite3", "kept"],
        0,
    );
    run(
        "destination",
        &[
            "restore-workspace",
            "preserved.sqlite3",
            "kept",
            "--fingerprint",
            keep["fingerprint"].as_str().unwrap(),
        ],
        0,
    );
    assert_eq!(run("kept", &["library"], 0), prior);
    assert_eq!(run("destination", &["library"], 0), source);

    let preview_undo = |backup, expected| {
        run(
            "destination",
            &[
                "preview-undo-replacement",
                backup,
                "destination",
                "--installed-backup",
                "incoming.sqlite3",
            ],
            expected,
        )
    };
    let undo = |backup, fingerprint, expected| {
        run(
            "destination",
            &[
                "undo-replacement",
                backup,
                "destination",
                "--installed-backup",
                "incoming.sqlite3",
                "--fingerprint",
                fingerprint,
            ],
            expected,
        )
    };
    let other = preview_undo("old-preserved.sqlite3", 1);
    assert_eq!(other["error"]["code"], "workspace_restore_unavailable");
    let undo_review = preview_undo("preserved.sqlite3", 0);
    assert_eq!(
        undo_review["inventoryComparison"]["files"]["onlyInBackup"],
        3
    );
    let wrong_operation = undo("preserved.sqlite3", fingerprint, 1);
    assert_eq!(
        wrong_operation["error"]["code"],
        "workspace_restore_changed"
    );
    let undone = undo(
        "preserved.sqlite3",
        undo_review["fingerprint"].as_str().unwrap(),
        0,
    );
    assert_ne!(undone["revision"], applied["revision"]);
    assert_eq!(run("destination", &["library"], 0), prior);
    assert_eq!(
        preview_undo("preserved.sqlite3", 1)["error"]["code"],
        "workspace_restore_unavailable",
    );

    run(
        "destination",
        &["backup-workspace", "next-preserved.sqlite3"],
        0,
    );
    let replacement = preview("next-preserved.sqlite3", 0);
    replace(
        "next-preserved.sqlite3",
        replacement["fingerprint"].as_str().unwrap(),
        0,
    );
    let final_review = preview_undo("next-preserved.sqlite3", 0);
    fs::write(
        incoming_games.join("added-after-replacement.bin"),
        b"later work",
    )
    .unwrap();
    run("destination", &["scan", "incoming-games"], 0);
    let later_inventory = run("destination", &["library"], 0);
    let refused = undo(
        "next-preserved.sqlite3",
        final_review["fingerprint"].as_str().unwrap(),
        1,
    );
    assert_eq!(refused["error"]["code"], "workspace_restore_unavailable");
    assert_eq!(run("destination", &["library"], 0), later_inventory);
    assert_eq!(
        fs::read(incoming_games.join("added-after-replacement.bin")).unwrap(),
        b"later work"
    );
}

#[test]
fn cli_exports_and_inspects_portable_folders_without_opening_a_destination_workspace() {
    let temp = TempDir::new().unwrap();
    let games = temp.path().join("games");
    fs::create_dir(&games).unwrap();
    fs::write(games.join("fixture.bin"), b"abc").unwrap();
    let run = |directory: &str, arguments: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args(["--data-dir", directory, "--json"])
            .args(arguments)
            .output()
            .unwrap()
    };
    let missing = run("separate", &["export-library", "missing.sqlite3"]);
    assert_eq!(missing.status.code(), Some(1));
    assert!(!temp.path().join("missing.sqlite3").exists());
    assert!(!temp.path().join("separate").exists());
    let scan = run("source", &["scan", "games"]);
    assert!(scan.status.success(), "{scan:?}");
    let scan: Value = serde_json::from_slice(&scan.stdout).unwrap();
    let orphan = temp.path().join("unused.sqlite3-wal");
    fs::write(&orphan, b"keep this sidecar").unwrap();
    let blocked = run("source", &["export-library", "unused.sqlite3"]);
    assert_eq!(blocked.status.code(), Some(1));
    let error: Value = serde_json::from_slice(&blocked.stdout).unwrap();
    assert_eq!(error["error"]["code"], "backup_destination_in_use");
    assert!(!temp.path().join("unused.sqlite3").exists());
    assert_eq!(fs::read(orphan).unwrap(), b"keep this sidecar");

    let exported = run("source", &["export-library", "transfer.sqlite3"]);
    assert!(exported.status.success(), "{exported:?}");
    let portable = temp.path().join("transfer.sqlite3");
    let bytes = fs::read(&portable).unwrap();

    let inspected = run("separate", &["inspect-library-export", "transfer.sqlite3"]);
    assert!(inspected.status.success(), "{inspected:?}");
    assert!(!temp.path().join("separate").exists());
    let inspected: Value = serde_json::from_slice(&inspected.stdout).unwrap();
    assert_eq!(
        inspected,
        serde_json::from_slice::<Value>(&exported.stdout).unwrap()
    );
    assert_eq!(inspected["formatVersion"], 1);
    assert_eq!(inspected["rootCount"], 1);
    assert_eq!(inspected["copyCount"], 1);
    assert_eq!(inspected["roots"][0]["id"], scan["rootId"]);

    let collision = run("source", &["export-library", "transfer.sqlite3"]);
    assert_eq!(collision.status.code(), Some(1));
    let error: Value = serde_json::from_slice(&collision.stdout).unwrap();
    assert_eq!(error["error"]["code"], "backup_destination_in_use");
    let not_backup = run("separate", &["inspect-backup", "transfer.sqlite3"]);
    assert_eq!(not_backup.status.code(), Some(1));
    assert_eq!(fs::read(portable).unwrap(), bytes);
}

#[test]
fn portable_folder_binding_retains_copy_ids_until_real_local_observation() {
    let temp = TempDir::new().unwrap();
    let source = temp.path().join("source-games/nested");
    let local = temp.path().join("local-games/nested");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&local).unwrap();
    fs::create_dir(temp.path().join("restored")).unwrap();
    fs::write(source.join("first.bin"), b"source bytes").unwrap();
    fs::write(
        source.join("later.bin"),
        b"unavailable until the second scan",
    )
    .unwrap();
    fs::write(local.join("first.bin"), b"different local bytes").unwrap();
    fs::write(local.join("different.bin"), b"source bytes").unwrap();

    let run = |directory: &str, arguments: &[&str], expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args(["--data-dir", directory, "--json"])
            .args(arguments)
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(expected),
            "{arguments:?} {output:?}"
        );
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let source_scan = run("source", &["scan", "source-games"], 0);
    let root = source_scan["rootId"].as_str().unwrap();
    run("source", &["export-library", "portable.sqlite3"], 0);
    let inspect = ["inspect-library-export", "portable.sqlite3", "--root", root];
    let page = run("target", &inspect, 0);
    assert_eq!(page["rootId"], root);
    assert_eq!(page["copies"][0]["relativePath"], "nested/first.bin");
    assert_eq!(page["copies"][1]["relativePath"], "nested/later.bin");
    assert!(!temp.path().join("target").exists());
    let first_id = page["copies"][0]["id"].as_str().unwrap();
    let later_id = page["copies"][1]["id"].as_str().unwrap();

    let bind = ["bind-library-root", "portable.sqlite3", root, "local-games"];
    let receipt = run("target", &bind, 0);
    assert_eq!(receipt["rootId"], root);
    assert_eq!(receipt["copyCount"], 2);
    assert_eq!(run("target", &bind, 1)["error"]["code"], "root_path_in_use");
    let initial = run("target", &["library"], 0);
    assert_eq!(initial["roots"][0]["id"], root);
    assert!(initial["roots"][0]["lastScannedAt"].is_null());
    assert_eq!(initial["entries"], serde_json::json!([]));
    assert!(initial["lastScan"].is_null());

    let reexport = run("target", &["export-library", "reexport.sqlite3"], 0);
    assert_eq!(reexport["copyCount"], 2);
    assert_eq!(
        run(
            "target",
            &["inspect-library-export", "reexport.sqlite3", "--root", root],
            0
        ),
        page,
    );
    run("target", &["backup-workspace", "backup.sqlite3"], 0);
    let plan = run(
        "target",
        &["preview-restore", "backup.sqlite3", "restored"],
        0,
    );
    let fingerprint = plan["fingerprint"].as_str().unwrap();
    run(
        "target",
        &[
            "restore-workspace",
            "backup.sqlite3",
            "restored",
            "--fingerprint",
            fingerprint,
        ],
        0,
    );

    #[cfg(windows)]
    {
        let bound = temp.path().join("local-games");
        let original = temp.path().join("original-local-games");
        fs::rename(&bound, &original).unwrap();
        fs::create_dir_all(&local).unwrap();
        fs::write(local.join("first.bin"), b"unrelated replacement").unwrap();
        let refused = run("restored", &["refresh-root", root], 1);
        assert_eq!(refused["error"]["code"], "root_binding_changed");
        assert_eq!(run("restored", &["library"], 0), initial);
        fs::rename(&bound, temp.path().join("replacement-local-games")).unwrap();
        fs::rename(original, bound).unwrap();
    }
    run("restored", &["refresh-root", root], 0);
    let observed = run("restored", &["library"], 0);
    let entries = observed["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 2);
    let first = entries
        .iter()
        .find(|entry| entry["fileName"] == "first.bin")
        .unwrap();
    let different = entries
        .iter()
        .find(|entry| entry["fileName"] == "different.bin")
        .unwrap();
    assert_eq!(first["id"], first_id);
    assert_eq!(first["sizeBytes"], b"different local bytes".len());
    assert_ne!(different["id"], first_id);
    assert_ne!(different["id"], later_id);
    assert!(
        entries
            .iter()
            .all(|entry| entry["availability"] == "present")
    );

    run(
        "restored",
        &["export-library", "partly-observed.sqlite3"],
        0,
    );
    let partial = run(
        "restored",
        &[
            "inspect-library-export",
            "partly-observed.sqlite3",
            "--root",
            root,
        ],
        0,
    );
    assert_eq!(partial["copies"][2]["id"], later_id);
    fs::write(local.join("later.bin"), b"now present").unwrap();
    run("restored", &["refresh-root", root], 0);
    let observed = run("restored", &["library"], 0);
    let later = observed["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["fileName"] == "later.bin")
        .unwrap();
    assert_eq!(later["id"], later_id);
    assert_eq!(later["sizeBytes"], b"now present".len());
    assert_eq!(fs::read(source.join("first.bin")).unwrap(), b"source bytes");
}

#[test]
fn cli_json_scans_and_reads_the_same_database_without_network() {
    let temp = TempDir::new().unwrap();
    let data = temp.path().join("state");
    let games = temp.path().join("games");
    fs::create_dir(&games).unwrap();
    fs::write(games.join("fixture.bin"), b"abc").unwrap();
    let run = |command: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .arg("--data-dir")
            .arg("state")
            .arg("--json")
            .args(command)
            .output()
            .unwrap()
    };
    let doctor = run(&["doctor"]);
    assert!(doctor.status.success());
    let doctor: Value = serde_json::from_slice(&doctor.stdout).unwrap();
    assert_eq!(doctor["capabilities"]["raIdentification"], false);
    assert!(doctor["channel"].is_null());
    assert!(!data.exists(), "doctor must not create app storage");
    let scan = run(&["scan", games.to_str().unwrap()]);
    assert!(
        scan.status.success(),
        "{}",
        String::from_utf8_lossy(&scan.stderr)
    );
    let report: Value = serde_json::from_slice(&scan.stdout).unwrap();
    assert_eq!(report["filesAdded"], 1);
    assert_eq!(report["issueCount"], 0);
    assert!(report.get("issues").is_none());
    let diagnostics = run(&["scan-issues", report["jobId"].as_str().unwrap()]);
    assert!(diagnostics.status.success(), "{diagnostics:?}");
    let diagnostics: Value = serde_json::from_slice(&diagnostics.stdout).unwrap();
    assert_eq!(diagnostics["issues"], serde_json::json!([]));
    assert_eq!(diagnostics["jobId"], report["jobId"]);
    let library = run(&["library"]);
    assert!(library.status.success());
    let snapshot: Value = serde_json::from_slice(&library.stdout).unwrap();
    assert_eq!(snapshot["entries"][0]["compatibility"], "not_checked");
    assert_eq!(snapshot["entries"][0]["sizeBytes"], 3);
    let missing = run(&["scan", games.join("missing").to_str().unwrap()]);
    assert_eq!(missing.status.code(), Some(1));
    let error: Value = serde_json::from_slice(&missing.stdout).unwrap();
    assert!(error["error"]["code"].is_string());
    let moved = temp.path().join("moved games");
    fs::rename(&games, &moved).unwrap();
    let rebound = run(&[
        "rebind",
        report["rootId"].as_str().unwrap(),
        moved.to_str().unwrap(),
    ]);
    assert!(rebound.status.success(), "{rebound:?}");
    let rebound: Value = serde_json::from_slice(&rebound.stdout).unwrap();
    assert_eq!(rebound["rootId"], report["rootId"]);
    assert_eq!(rebound["filesUnchanged"], 1);
    let relocated: Value = serde_json::from_slice(&run(&["library"]).stdout).unwrap();
    assert_eq!(relocated["entries"][0]["id"], snapshot["entries"][0]["id"]);
    assert_eq!(fs::read(moved.join("fixture.bin")).unwrap(), b"abc");

    let jobs = run(&["scan-jobs"]);
    assert!(jobs.status.success(), "{jobs:?}");
    let jobs: Value = serde_json::from_slice(&jobs.stdout).unwrap();
    assert_eq!(jobs["jobs"][0]["state"], "completed");
    assert_eq!(jobs["jobs"][0]["filesExamined"], 1);
    assert_eq!(jobs["jobs"][0]["rebindRootId"], report["rootId"]);
    let id = jobs["jobs"][0]["id"].as_str().unwrap();
    let retry = run(&["retry-scan", id]);
    assert_eq!(retry.status.code(), Some(1));
    let error: Value = serde_json::from_slice(&retry.stdout).unwrap();
    assert_eq!(error["error"]["code"], "scan_job_not_retryable");
}

#[test]
fn saved_root_retries_refuse_a_superseded_binding() {
    use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};

    let temp = TempDir::new().unwrap();
    let data = temp.path().join("work");
    let games = temp.path().join("registered");
    let moved = temp.path().join("moved");
    let run = |args: &[&str], expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .arg("--data-dir")
            .arg(&data)
            .arg("--json")
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected), "{output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    fs::create_dir(&games).unwrap();
    fs::write(games.join("fixture.bin"), b"base").unwrap();
    let first = run(&["scan", games.to_str().unwrap()], 0);
    let root = first["rootId"].as_str().unwrap();
    let original = run(&["library"], 0);

    fs::write(games.join("fixture.bin"), b"next").unwrap();
    let refreshed = run(&["refresh-root", root], 0);
    assert_eq!(refreshed["rootId"], root);
    assert_eq!(refreshed["filesUpdated"], 1);
    let history = run(&["scan-jobs"], 0);
    assert_eq!(history["jobs"][0]["refreshRootId"], root);
    let published = run(&["library"], 0);
    assert_eq!(published["entries"][0]["id"], original["entries"][0]["id"]);

    let database = data.join("library.sqlite3");
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let mut connection = SqliteConnection::connect_with(
            &SqliteConnectOptions::new().filename(database),
        )
        .await
        .unwrap();
        let staged = sqlx::query(
            "INSERT INTO scan_jobs (id, root_path, refresh_root_id, rebind_root_id, state, started_at, updated_at)
             SELECT 'fixture-interrupted-refresh', root_path, refresh_root_id, NULL, 'interrupted', started_at, updated_at
             FROM scan_jobs WHERE id = ?1
             UNION ALL
             SELECT 'fixture-interrupted-rebind', root_path, NULL, refresh_root_id, 'interrupted', started_at, updated_at
             FROM scan_jobs WHERE id = ?1",
        )
        .bind(refreshed["jobId"].as_str().unwrap())
        .execute(&mut connection)
        .await
        .unwrap();
        assert_eq!(staged.rows_affected(), 2);
        connection.close().await.unwrap();
    });

    let retried = run(&["retry-scan", "fixture-interrupted-refresh"], 0);
    assert_eq!(retried["rootId"], root);
    assert_eq!(retried["filesUnchanged"], 1);
    #[cfg(unix)]
    let published = run(&["library"], 0);
    fs::rename(&games, &moved).unwrap();
    #[cfg(unix)]
    {
        let other = temp.path().join("other");
        fs::create_dir(&other).unwrap();
        fs::write(other.join("other.bin"), b"unrelated").unwrap();
        std::os::unix::fs::symlink(&other, &games).unwrap();
        let refused = run(&["refresh-root", root], 1);
        assert_eq!(refused["error"]["code"], "root_binding_changed");
        assert_eq!(run(&["library"], 0), published);
        fs::remove_file(&games).unwrap();
    }
    assert_eq!(
        run(&["rebind", root, moved.to_str().unwrap()], 0)["rootId"],
        root
    );
    let refused = run(&["retry-scan", "fixture-interrupted-rebind"], 1);
    assert_eq!(refused["error"]["code"], "root_binding_changed");
    fs::create_dir(&games).unwrap();
    fs::write(games.join("new.bin"), b"unrelated").unwrap();
    let rebound = run(&["library"], 0);
    for id in ["fixture-interrupted-refresh", "fixture-interrupted-rebind"] {
        let refused = run(&["retry-scan", id], 1);
        assert_eq!(refused["error"]["code"], "root_binding_changed");
    }
    assert_eq!(run(&["library"], 0), rebound);
    assert_eq!(run(&["refresh-root", root], 0)["rootId"], root);

    // The path alone matches the old attempt after a move away and back.
    assert_eq!(
        run(&["rebind", root, games.to_str().unwrap()], 0)["rootId"],
        root
    );
    let returned = run(&["library"], 0);
    let history = run(&["scan-jobs"], 0);
    let refused = run(&["retry-scan", "fixture-interrupted-refresh"], 1);
    assert_eq!(refused["error"]["code"], "root_binding_changed");
    assert_eq!(run(&["library"], 0), returned);
    assert_eq!(run(&["scan-jobs"], 0), history);
    assert_eq!(fs::read(moved.join("fixture.bin")).unwrap(), b"next");
    assert_eq!(fs::read(games.join("new.bin")).unwrap(), b"unrelated");
}

#[test]
#[cfg(windows)]
fn ntfs_first_import_keeps_the_unreadable_folder_diagnostic() {
    use std::os::windows::fs::OpenOptionsExt;

    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    let temp = TempDir::new().unwrap();
    let data = temp.path().join("workspace");
    let root = temp.path().join("files");
    fs::create_dir(&root).unwrap();
    let held = fs::OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .share_mode(0)
        .open(&root)
        .unwrap();
    let run = |args: &[&str], expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .arg("--data-dir")
            .arg(&data)
            .arg("--json")
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected), "{args:?} {output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let report = run(&["scan", root.to_str().unwrap()], 3);
    drop(held);
    assert_eq!(report["complete"], false);
    assert_eq!(report["filesScanned"], 0);
    let issues = run(&["scan-issues", report["jobId"].as_str().unwrap()], 0);
    assert_eq!(issues["issues"].as_array().unwrap().len(), 1);
    assert_eq!(issues["issues"][0]["code"], "entry_unreadable");
}

#[test]
#[cfg(windows)]
fn ntfs_relocation_retry_requires_the_original_destination() {
    use std::os::windows::fs::OpenOptionsExt;

    let temp = TempDir::new().unwrap();
    let data = temp.path().join("work");
    let source = temp.path().join("registered");
    let selected = temp.path().join("selected");
    let moved = temp.path().join("moved");
    let run = |args: &[&str], expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .arg("--data-dir")
            .arg(&data)
            .arg("--json")
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected), "{args:?} {output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    fs::create_dir(&source).unwrap();
    fs::create_dir(&selected).unwrap();
    let contents = b"synthetic cartridge";
    fs::write(source.join("cartridge.nes"), contents).unwrap();
    fs::write(selected.join("cartridge.nes"), contents).unwrap();
    let held_file = selected.join("locked.bin");
    fs::write(&held_file, b"locked during relocation").unwrap();
    let first = run(&["scan", source.to_str().unwrap()], 0);
    let root = first["rootId"].as_str().unwrap();
    let inventory = run(&["library"], 0);
    let overview = run(&["library-overview"], 0);

    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(held_file)
        .unwrap();
    let failure = run(&["rebind", root, selected.to_str().unwrap()], 1);
    drop(held);
    assert_eq!(failure["error"]["code"], "rebind_incomplete");
    let history = run(&["scan-jobs"], 0);
    let attempt = &history["jobs"][0];
    assert_eq!(attempt["state"], "failed");
    let job = attempt["id"].as_str().unwrap();

    fs::rename(&selected, &moved).unwrap();
    fs::create_dir(&selected).unwrap();
    fs::write(selected.join("unrelated.nes"), b"other bytes").unwrap();
    let refused = run(&["retry-scan", job], 1);
    assert_eq!(refused["error"]["code"], "root_binding_changed");
    assert_eq!(run(&["library"], 0), inventory);
    assert_eq!(run(&["library-overview"], 0), overview);
    assert_eq!(run(&["scan-jobs"], 0), history);

    fs::rename(&selected, temp.path().join("unrelated")).unwrap();
    fs::rename(&moved, &selected).unwrap();
    let retried = run(&["retry-scan", job], 0);
    assert_eq!(retried["rootId"], root);
    assert_eq!(retried["filesUnchanged"], 1);
    assert_eq!(run(&["scan-jobs"], 0)["jobs"][0]["retryOf"], job);
    let restored = run(&["library"], 0);
    let cartridge = restored["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["fileName"] == "cartridge.nes")
        .unwrap();
    assert_eq!(cartridge["id"], inventory["entries"][0]["id"]);
    assert_eq!(cartridge["sha256"], inventory["entries"][0]["sha256"]);
    assert_eq!(fs::read(source.join("cartridge.nes")).unwrap(), contents);
    assert_eq!(fs::read(selected.join("cartridge.nes")).unwrap(), contents);
}

#[test]
#[cfg(windows)]
fn ntfs_refresh_refuses_another_folder_at_the_saved_path() {
    let temp = TempDir::new().unwrap();
    let data = temp.path().join("work");
    let games = temp.path().join("registered");
    let original = temp.path().join("original");
    let run = |args: &[&str], expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .arg("--data-dir")
            .arg(&data)
            .arg("--json")
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected), "{output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };

    fs::create_dir(&games).unwrap();
    let file = games.join("cartridge.nes");
    fs::write(&file, b"original").unwrap();
    let path = games.to_str().unwrap();
    let first = run(&["scan", path], 0);
    let root = first["rootId"].as_str().unwrap();
    let overview = run(&["library-overview"], 0);
    let inventory = run(&["library"], 0);
    let copy = &inventory["entries"][0];
    let history = run(&["scan-jobs"], 0);
    let archive = temp.path().join("original.sqlite3");
    let archive = archive.to_str().unwrap();
    run(&["backup-workspace", archive], 0);

    fs::rename(&games, &original).unwrap();
    fs::create_dir(&games).unwrap();
    let replacement = run(&["reconcile"], 3);
    assert_eq!(replacement["failedRoots"], 1);
    assert_eq!(replacement["firstProblem"]["rootId"], root);
    assert_eq!(replacement["firstProblem"]["code"], "root_binding_changed");
    for args in [["refresh-root", root], ["scan", path]] {
        let refused = run(&args, 1);
        assert_eq!(refused["error"]["code"], "root_binding_changed");
    }
    assert_eq!(run(&["library-overview"], 0), overview);
    assert_eq!(run(&["library"], 0), inventory);
    assert_eq!(run(&["scan-jobs"], 0), history);

    // Explicit relocation can adopt a reviewed folder even at the former path.
    fs::write(&file, b"original").unwrap();
    let rebound = run(&["rebind", root, path], 0);
    assert_eq!(rebound["rootId"], root);
    assert_eq!(rebound["filesUnchanged"], 1);
    let after = run(&["library"], 0);
    assert_eq!(after["entries"][0]["id"], copy["id"]);
    assert_eq!(after["entries"][0]["sha256"], copy["sha256"]);
    assert_eq!(
        fs::read(original.join("cartridge.nes")).unwrap(),
        b"original"
    );

    let preserved = temp.path().join("preserved.sqlite3");
    let preserved = preserved.to_str().unwrap();
    run(&["backup-workspace", preserved], 0);
    let review = run(
        &[
            "preview-replace",
            archive,
            data.to_str().unwrap(),
            "--preserved-backup",
            preserved,
        ],
        0,
    );
    assert_eq!(review["inventoryComparison"]["roots"]["changed"], 1);
    assert_eq!(review["inventoryComparison"]["files"]["changed"], 0);

    // It is safe to publish missing files when the registered folder itself remains.
    fs::remove_file(&file).unwrap();
    assert_eq!(run(&["refresh-root", root], 0)["filesMissing"], 1);
    let after = run(&["library"], 0);
    assert_eq!(after["entries"][0]["id"], copy["id"]);
    assert_eq!(after["entries"][0]["availability"], "missing");
}

#[test]
fn reconciliation_checks_other_roots_after_an_unavailable_folder() {
    let temp = TempDir::new().unwrap();
    let data = temp.path().join("work");
    let run = |args: &[&str], expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .arg("--data-dir")
            .arg(&data)
            .arg("--json")
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected), "{output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let mut roots: Vec<_> = ["a", "b"]
        .into_iter()
        .map(|name| {
            let folder = temp.path().join(name);
            fs::create_dir(&folder).unwrap();
            fs::write(folder.join("local.bin"), b"old").unwrap();
            let scan = run(&["scan", folder.to_str().unwrap()], 0);
            (scan["rootId"].as_str().unwrap().to_owned(), folder)
        })
        .collect();
    roots.sort_by(|left, right| left.0.cmp(&right.0));
    let [(unavailable_id, unavailable), (available_id, available)] = roots.as_slice() else {
        unreachable!();
    };
    let disconnected = temp.path().join("disconnected");
    fs::rename(unavailable, &disconnected).unwrap();
    fs::write(available.join("local.bin"), b"new").unwrap();

    let report = run(&["reconcile"], 3);
    assert_eq!(report["completedRoots"], 1);
    assert_eq!(report["partialRoots"], 0);
    assert_eq!(report["failedRoots"], 1);
    assert_eq!(report["firstProblem"]["rootId"], unavailable_id.as_str());
    assert_eq!(report["firstProblem"]["code"], "filesystem_error");

    let inventory = run(&["library"], 0);
    let entries = inventory["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 2);
    assert!(
        entries
            .iter()
            .all(|entry| entry["availability"] == "present")
    );
    assert_ne!(entries[0]["sha256"], entries[1]["sha256"]);
    assert_eq!(inventory["lastScan"]["rootId"], available_id.as_str());
    assert_eq!(inventory["lastScan"]["filesUpdated"], 1);
    assert_eq!(fs::read(disconnected.join("local.bin")).unwrap(), b"old");
    assert_eq!(fs::read(available.join("local.bin")).unwrap(), b"new");

    fs::rename(disconnected, unavailable).unwrap();
    let report = run(&["reconcile"], 0);
    assert_eq!(report["completedRoots"], 2);
    assert!(report["firstProblem"].is_null());

    let before = run(&["scan-jobs"], 0);
    let lock = data.join("library.sqlite3-scan-lock");
    fs::remove_file(&lock).unwrap();
    fs::create_dir(lock).unwrap();
    let refusal = run(&["reconcile"], 1);
    assert_eq!(refusal["error"]["code"], "filesystem_error");
    assert_eq!(run(&["scan-jobs"], 0), before);
}

#[test]
fn workspace_backup_has_a_verified_receipt_and_keeps_existing_files() {
    let temp = TempDir::new().unwrap();
    let data = temp.path().join("work");
    let games = temp.path().join("games");
    fs::create_dir(&games).unwrap();
    let fixture = games.join("original.bin");
    fs::write(&fixture, b"test bytes").unwrap();
    let output = temp.path().join("local backup.sqlite3");
    let run = |workspace: &std::path::Path, args: &[&str], expected: i32| {
        let result = Command::new(env!("CARGO_BIN_EXE_raden"))
            .arg("--data-dir")
            .arg(workspace)
            .arg("--json")
            .args(args)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(expected), "{result:?}");
        serde_json::from_slice::<Value>(&result.stdout).unwrap()
    };
    run(&data, &["scan", games.to_str().unwrap()], 0);
    let previous = run(&data, &["library"], 0);
    let destination = output.to_str().unwrap();
    let receipt = run(&data, &["backup-workspace", destination], 0);
    assert_eq!(receipt["formatVersion"], 1);
    assert_eq!(receipt["roots"], 1);
    assert_eq!(receipt["files"], 1);
    assert_eq!(receipt["scanAttempts"], 1);
    assert!(receipt["sourceChannel"].is_null());
    assert_eq!(receipt["sourcePlatform"], std::env::consts::OS);

    let absent_workspace = temp.path().join("absent");
    let absent_output = temp.path().join("empty backup.sqlite3");
    run(
        &absent_workspace,
        &["backup-workspace", absent_output.to_str().unwrap()],
        1,
    );
    assert!(!absent_workspace.exists());
    assert!(!absent_output.exists());
    let inspection = run(&absent_workspace, &["inspect-backup", destination], 0);
    assert_eq!(inspection, receipt);
    assert!(!absent_workspace.exists());
    let saved_bytes = fs::read(&output).unwrap();
    let error = run(&data, &["backup-workspace", destination], 1);
    assert_eq!(error["error"]["code"], "backup_destination_in_use");
    assert_eq!(fs::read(&output).unwrap(), saved_bytes);
    let other_workspace = temp.path().join("other");
    run(&other_workspace, &["library"], 0);
    for name in [
        "library.sqlite3-journal",
        "library.sqlite3-wal",
        "custom.sqlite3-wal",
        "OTHER.SQLITE3-WAL",
        "custom.sqlite3-scan-lock",
    ] {
        let reserved = other_workspace.join(name);
        let before = match fs::read(&reserved) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => panic!("Could not read {reserved:?}: {error}"),
        };
        let error = run(&data, &["backup-workspace", reserved.to_str().unwrap()], 1);
        assert_eq!(error["error"]["code"], "backup_destination_in_use");
        if let Some(bytes) = before {
            assert_eq!(fs::read(&reserved).unwrap(), bytes);
        } else {
            assert!(!reserved.exists(), "{reserved:?}");
        }
    }

    let direct = temp.path().join("false-workspace");
    fs::create_dir(&direct).unwrap();
    fs::copy(&output, direct.join("library.sqlite3")).unwrap();
    let rejection = run(&direct, &["library"], 1);
    assert_eq!(rejection["error"]["code"], "workspace_is_backup");
    assert_eq!(
        fs::read(direct.join("library.sqlite3")).unwrap(),
        saved_bytes
    );
    assert!(!direct.join("library.sqlite3-wal").exists());
    assert!(!direct.join("library.sqlite3-schema-lock").exists());
    let not_backup = run(
        &absent_workspace,
        &["inspect-backup", fixture.to_str().unwrap()],
        1,
    );
    assert_eq!(not_backup["error"]["code"], "invalid_workspace_backup");

    let invalid_workspace = temp.path().join("non-file workspace");
    let database_directory = invalid_workspace.join("library.sqlite3");
    fs::create_dir_all(&database_directory).unwrap();
    let non_file = database_directory.to_str().unwrap();
    for args in [
        vec!["library"],
        vec!["inspect-backup", non_file],
        vec!["backup-workspace", absent_output.to_str().unwrap()],
    ] {
        let error = run(&invalid_workspace, &args, 1);
        assert_eq!(error["error"]["code"], "filesystem_error", "{args:?}");
    }
    let diagnostics = run(
        &invalid_workspace,
        &["diagnostics", "--include", "inventory"],
        0,
    );
    assert_eq!(
        diagnostics["report"]["inventory"]["workspaceError"],
        "filesystem_error"
    );
    assert!(!absent_output.exists());
    assert!(
        !invalid_workspace
            .join("library.sqlite3-schema-lock")
            .exists()
    );
    let malformed = temp.path().join("malformed sqlite archive");
    let mut unmarked = saved_bytes.clone();
    let pages = u32::from_be_bytes(unmarked[28..32].try_into().unwrap());
    unmarked[28..32].copy_from_slice(&(pages + 1).to_be_bytes());
    unmarked[68..72].fill(0);
    fs::write(&malformed, unmarked).unwrap();
    let refusal = run(
        &absent_workspace,
        &["inspect-backup", malformed.to_str().unwrap()],
        1,
    );
    assert_eq!(refusal["error"]["code"], "invalid_workspace_backup");

    let detached = temp.path().join("detached backup");
    fs::create_dir(&detached).unwrap();
    let detached_archive = detached.join("library.sqlite3");
    let mut wal_header = saved_bytes.clone();
    wal_header[18..20].copy_from_slice(&[2, 2]);
    fs::write(&detached_archive, wal_header).unwrap();
    let refusal = run(
        &absent_workspace,
        &["inspect-backup", detached_archive.to_str().unwrap()],
        1,
    );
    assert_eq!(refusal["error"]["code"], "invalid_workspace_backup");
    let refusal = run(&detached, &["library"], 1);
    assert_eq!(refusal["error"]["code"], "workspace_is_backup");
    let refusal = run(
        &detached,
        &["backup-workspace", absent_output.to_str().unwrap()],
        1,
    );
    assert_eq!(refusal["error"]["code"], "invalid_workspace_backup");
    let diagnostics = run(&detached, &["diagnostics", "--include", "inventory"], 0);
    assert_eq!(
        diagnostics["report"]["inventory"]["workspaceError"],
        "workspace_is_backup"
    );
    for name in [
        "library.sqlite3-wal",
        "library.sqlite3-shm",
        "library.sqlite3-schema-lock",
    ] {
        assert!(!detached.join(name).exists(), "{name}");
    }
    let unused = temp.path().join("unused restore");
    fs::create_dir(&unused).unwrap();
    for write_version in [2, 3] {
        let path = temp
            .path()
            .join(format!("write-version-{write_version}.sqlite3"));
        let mut unsupported = saved_bytes.clone();
        unsupported[18] = write_version;
        fs::write(&path, &unsupported).unwrap();
        let path = path.to_str().unwrap();
        let inspection = run(&absent_workspace, &["inspect-backup", path], 0);
        assert_eq!(inspection["formatVersion"], receipt["formatVersion"]);
        assert_eq!(inspection["files"], receipt["files"]);
        let refusal = run(
            &absent_workspace,
            &["preview-restore", path, unused.to_str().unwrap()],
            1,
        );
        assert_eq!(refusal["error"]["code"], "invalid_workspace_backup");
        assert_eq!(fs::read(path).unwrap(), unsupported);
    }
    assert!(!unused.join("library.sqlite3").exists());
    assert_eq!(run(&data, &["library"], 0), previous);
    assert_eq!(fs::read(&fixture).unwrap(), b"test bytes");
}

#[test]
fn occupied_restore_review_compares_logical_inventory_without_replacing_it() {
    let temp = TempDir::new().unwrap();
    let source = temp.path().join("source");
    let destination = temp.path().join("destination");
    fs::create_dir(&destination).unwrap();
    let run = |workspace: &std::path::Path, args: &[&str], expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .arg("--data-dir")
            .arg(workspace)
            .arg("--json")
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected), "{output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let folder = |name: &str, content: &[u8]| {
        let path = temp.path().join(name);
        fs::create_dir(&path).unwrap();
        fs::write(path.join("source.bin"), content).unwrap();
        path.to_str().unwrap().to_owned()
    };
    let original = folder("original", b"original bytes");
    let shared = run(&source, &["scan", &original], 0);
    let shared_id = shared["rootId"].as_str().unwrap();
    let destination_path = destination.to_str().unwrap();
    let seed = temp.path().join("seed.sqlite3");
    let seed = seed.to_str().unwrap();
    run(&source, &["backup-workspace", seed], 0);
    let preview = run(&source, &["preview-restore", seed, destination_path], 0);
    let fingerprint = preview["fingerprint"].as_str().unwrap();
    run(
        &source,
        &[
            "restore-workspace",
            seed,
            destination_path,
            "--fingerprint",
            fingerprint,
        ],
        0,
    );
    run(
        &source,
        &["scan", &folder("backup-only", b"unique backup")],
        0,
    );
    let backup = temp.path().join("current.sqlite3");
    let backup = backup.to_str().unwrap();
    run(&source, &["backup-workspace", backup], 0);
    run(
        &destination,
        &["rebind", shared_id, &folder("relocated", b"changed bytes")],
        0,
    );
    run(
        &destination,
        &["scan", &folder("destination-only", b"unique destination")],
        0,
    );

    let original_destination = run(&destination, &["library"], 0);
    let destination_bytes = fs::read(destination.join("library.sqlite3")).unwrap();
    let archive_bytes = fs::read(backup).unwrap();
    let comparison = run(&source, &["preview-restore", backup, destination_path], 0);
    assert_eq!(comparison["status"], "destination_in_use");
    assert!(comparison["fingerprint"].is_null());
    let counts = serde_json::json!({"onlyInBackup": 1, "onlyInDestination": 1, "changed": 1});
    assert_eq!(comparison["inventoryComparison"]["roots"], counts);
    assert_eq!(comparison["inventoryComparison"]["files"], counts);
    assert_eq!(
        fs::read(destination.join("library.sqlite3")).unwrap(),
        destination_bytes
    );
    assert_eq!(fs::read(backup).unwrap(), archive_bytes);
    assert_eq!(run(&destination, &["library"], 0), original_destination);

    let unreadable_destination = temp.path().join("unreadable destination");
    fs::create_dir(&unreadable_destination).unwrap();
    let unreadable_database = unreadable_destination.join("library.sqlite3");
    fs::write(&unreadable_database, b"not a workspace").unwrap();
    let blocked = run(
        &source,
        &[
            "preview-restore",
            backup,
            unreadable_destination.to_str().unwrap(),
        ],
        0,
    );
    assert_eq!(blocked["status"], "destination_in_use");
    assert!(blocked["fingerprint"].is_null());
    assert!(blocked["inventoryComparison"].is_null());
    assert_eq!(fs::read(unreadable_database).unwrap(), b"not a workspace");
}

#[test]
fn workspace_keep_both_restore_confirms_source_and_destination_before_publishing() {
    let temp = TempDir::new().unwrap();
    let source = temp.path().join("original workspace");
    let target = temp.path().join("recovered workspace");
    let other_target = temp.path().join("another workspace");
    let games = temp.path().join("games");
    for directory in [&target, &other_target, &games] {
        fs::create_dir(directory).unwrap();
    }
    let fixture = games.join("original.bin");
    fs::write(&fixture, b"original synthetic source").unwrap();
    let command = |workspace: &std::path::Path, args: &[&str], expected: i32| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .arg("--data-dir")
            .arg(workspace)
            .arg("--json")
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected), "{output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    command(&source, &["scan", games.to_str().unwrap()], 0);
    let inventory = command(&source, &["library"], 0);
    let jobs = command(&source, &["scan-jobs"], 0);
    let backup_path = temp.path().join("backup.sqlite3");
    let backup = backup_path.to_str().unwrap();
    command(&source, &["backup-workspace", backup], 0);
    let saved = fs::read(&backup_path).unwrap();

    let destination = target.to_str().unwrap();
    let preview = command(&source, &["preview-restore", backup, destination], 0);
    assert_eq!(preview["status"], "ready");
    assert_eq!(preview["backup"]["files"], 1);
    assert!(target.read_dir().unwrap().next().is_none());
    let fingerprint = preview["fingerprint"].as_str().unwrap();
    let apply = |directory, expected| {
        command(
            &source,
            &[
                "restore-workspace",
                backup,
                directory,
                "--fingerprint",
                fingerprint,
            ],
            expected,
        )
    };
    let mismatch = apply(other_target.to_str().unwrap(), 1);
    assert_eq!(mismatch["error"]["code"], "workspace_restore_changed");
    assert!(other_target.read_dir().unwrap().next().is_none());

    // A replacement directory at the same path is a different destination.
    let moved_target = temp.path().join("moved workspace");
    fs::rename(&target, &moved_target).unwrap();
    fs::create_dir(&target).unwrap();
    assert_eq!(
        apply(destination, 1)["error"]["code"],
        "workspace_restore_changed"
    );
    assert!(target.read_dir().unwrap().next().is_none());
    assert!(moved_target.read_dir().unwrap().next().is_none());
    fs::remove_dir(&target).unwrap();
    fs::rename(&moved_target, &target).unwrap();

    // A different, valid backup at the same path must invalidate the preview.
    let alternate_path = temp.path().join("alternate.sqlite3");
    let alternate = alternate_path.to_str().unwrap();
    let extra = games.join("extra.bin");
    fs::write(&extra, b"seen after the original backup").unwrap();
    command(&source, &["scan", games.to_str().unwrap()], 0);
    command(&source, &["backup-workspace", alternate], 0);
    fs::copy(alternate_path, &backup_path).unwrap();
    let mismatch = apply(destination, 1);
    assert_eq!(mismatch["error"]["code"], "workspace_restore_changed");
    assert!(target.read_dir().unwrap().next().is_none());
    fs::write(&backup_path, &saved).unwrap();

    let leftover = target.join("library.sqlite3-wal");
    fs::write(&leftover, b"existing WAL fixture").unwrap();
    let blocked = command(&source, &["preview-restore", backup, destination], 0);
    assert_eq!(blocked["status"], "destination_in_use");
    assert!(blocked["fingerprint"].is_null());
    assert_eq!(
        apply(destination, 1)["error"]["code"],
        "workspace_restore_unavailable"
    );
    assert_eq!(fs::read(&leftover).unwrap(), b"existing WAL fixture");
    fs::remove_file(leftover).unwrap();

    let restored = apply(destination, 0);
    assert_eq!(restored["status"], "restored");
    assert_eq!(command(&target, &["library"], 0), inventory);
    assert_eq!(command(&target, &["scan-jobs"], 0), jobs);
    assert_eq!(
        apply(destination, 1)["error"]["code"],
        "workspace_restore_unavailable"
    );
    assert_eq!(command(&target, &["library"], 0), inventory);
    assert_eq!(
        command(&source, &["library"], 0)["entries"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(fs::read(&backup_path).unwrap(), saved);
    assert_eq!(fs::read(&fixture).unwrap(), b"original synthetic source");
    assert_eq!(fs::read(&extra).unwrap(), b"seen after the original backup");
    let reopened_backup = temp.path().join("reopened.sqlite3");
    assert_eq!(
        command(
            &target,
            &["backup-workspace", reopened_backup.to_str().unwrap()],
            0
        )["files"],
        1
    );
}

#[cfg(target_os = "linux")]
#[test]
fn special_files_in_the_other_channel_do_not_block_startup() {
    use std::time::{Duration, Instant};

    let temp = TempDir::new().unwrap();
    let preview = temp
        .path()
        .join("io.github.boburning.rabbitden.preview/data");
    let command = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_raden"));
        command
            .env("XDG_DATA_HOME", temp.path())
            .env("XDG_CONFIG_HOME", temp.path().join("config"))
            .env("XDG_CACHE_HOME", temp.path().join("cache"))
            .args(["--channel", "stable", "--json", "library"])
            .stdout(Stdio::null());
        command
    };
    assert!(command().status().unwrap().success());
    fs::create_dir_all(&preview).unwrap();
    for path in [preview.join("library.sqlite3-wal"), preview.clone()] {
        assert!(
            Command::new("mkfifo")
                .arg(&path)
                .status()
                .unwrap()
                .success()
        );
        let mut reader = command().spawn().unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(status) = reader.try_wait().unwrap() {
                assert!(status.success(), "{path:?}: {status}");
                break;
            }
            if Instant::now() >= deadline {
                reader.kill().unwrap();
                reader.wait().unwrap();
                panic!("Stable startup blocked on {path:?}");
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        fs::remove_file(&path).unwrap();
        if path != preview {
            fs::remove_dir(&preview).unwrap();
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
fn reviewed_workspace_adoption_keeps_channel_and_bootstrap_sources_separate() {
    let temp = TempDir::new().unwrap();
    let data = temp.path().join("data");
    let bootstrap = data.join("rabbitden");
    let stable = data.join("io.github.boburning.rabbitden/data");
    let preview = data.join("io.github.boburning.rabbitden.preview/data");
    let games = temp.path().join("games");
    fs::create_dir(&games).unwrap();
    let game = games.join("sample.bin");
    fs::write(&game, b"synthetic source bytes").unwrap();
    let run = |args: &[&str], success| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .env("HOME", temp.path())
            .env("XDG_DATA_HOME", &data)
            .env("XDG_CONFIG_HOME", temp.path().join("config"))
            .env("XDG_CACHE_HOME", temp.path().join("cache"))
            .arg("--json")
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.success(), success, "{output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let check_target =
        |backup, channel| run(&["preview-restore", backup, "--to-channel", channel], true);
    let adopt = |backup, channel, fingerprint, success| {
        run(
            &[
                "restore-workspace",
                backup,
                "--to-channel",
                channel,
                "--fingerprint",
                fingerprint,
            ],
            success,
        )
    };
    let bootstrap_path = bootstrap.to_str().unwrap();
    run(&["--data-dir", bootstrap_path, "scan", "games"], true);
    let original = run(&["--data-dir", bootstrap_path, "library"], true);
    run(
        &[
            "--data-dir",
            bootstrap_path,
            "backup-workspace",
            "bootstrap.sqlite3",
        ],
        true,
    );
    let bootstrap_bytes = fs::read(bootstrap.join("library.sqlite3")).unwrap();
    let first = check_target("bootstrap.sqlite3", "stable");
    assert_eq!(first["status"], "ready");
    assert_eq!(first["destinationChannel"], "stable");
    assert!(first["backup"]["sourceChannel"].is_null());
    assert_eq!(
        first["databasePath"],
        stable.join("library.sqlite3").to_str().unwrap()
    );
    assert!(!stable.exists(), "preview must leave the channel absent");
    let reviewed = first["fingerprint"].as_str().unwrap();
    let wrong_channel = adopt("bootstrap.sqlite3", "preview", reviewed, false);
    assert_eq!(wrong_channel["error"]["code"], "workspace_restore_changed");
    assert!(!preview.exists());

    fs::create_dir_all(&stable).unwrap();
    let changed_directory = adopt("bootstrap.sqlite3", "stable", reviewed, false);
    assert_eq!(
        changed_directory["error"]["code"],
        "workspace_restore_changed"
    );
    assert!(!stable.join("library.sqlite3").exists());
    let first = check_target("bootstrap.sqlite3", "stable");
    adopt(
        "bootstrap.sqlite3",
        "stable",
        first["fingerprint"].as_str().unwrap(),
        true,
    );
    assert_eq!(run(&["--channel", "stable", "library"], true), original);
    run(
        &["--channel", "stable", "backup-workspace", "stable.sqlite3"],
        true,
    );
    let stable_bytes = fs::read(stable.join("library.sqlite3")).unwrap();
    let stable_archive = fs::read(temp.path().join("stable.sqlite3")).unwrap();
    let occupied = check_target("stable.sqlite3", "stable");
    assert_eq!(occupied["status"], "destination_in_use");
    assert!(occupied["fingerprint"].is_null());
    let transfer = check_target("stable.sqlite3", "preview");
    assert_eq!(transfer["backup"]["sourceChannel"], "stable");
    assert_eq!(transfer["destinationChannel"], "preview");
    assert!(!preview.exists());
    let restored = adopt(
        "stable.sqlite3",
        "preview",
        transfer["fingerprint"].as_str().unwrap(),
        true,
    );
    assert_eq!(restored["status"], "restored");
    assert_eq!(run(&["--channel", "preview", "library"], true), original);
    assert_eq!(
        fs::read(bootstrap.join("library.sqlite3")).unwrap(),
        bootstrap_bytes
    );
    assert_eq!(
        fs::read(stable.join("library.sqlite3")).unwrap(),
        stable_bytes
    );
    assert_eq!(
        fs::read(temp.path().join("stable.sqlite3")).unwrap(),
        stable_archive
    );
    assert_eq!(fs::read(game).unwrap(), b"synthetic source bytes");
}

#[test]
fn diagnostic_export_only_writes_the_reviewed_redacted_sections() {
    let temp = TempDir::new().unwrap();
    let workspace = temp.path().join("private workspace name");
    let games = temp.path().join("private folder name");
    fs::create_dir(&games).unwrap();
    let personal = games.join("private entry name.bin");
    fs::write(&personal, b"private fixture contents").unwrap();
    let run = |args: &[&str], expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .arg("--data-dir")
            .arg(&workspace)
            .env("RA_API_KEY", "synthetic diagnostic secret")
            .arg("--json")
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected), "{output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let runtime = run(&["diagnostics"], 0);
    assert_eq!(
        runtime["report"]["runtime"]["operatingSystem"],
        std::env::consts::OS
    );
    assert!(runtime["report"].get("inventory").is_none());
    assert!(runtime["report"].get("scanJobs").is_none());
    let counts = ["diagnostics", "--include", "inventory,scan-jobs"];
    let no_workspace = run(&counts, 0);
    assert_eq!(
        no_workspace["report"]["inventory"]["workspaceAvailable"],
        false
    );
    assert_eq!(
        no_workspace["report"]["scanJobs"]["workspaceAvailable"],
        false
    );
    assert!(!workspace.exists());

    fs::create_dir(&workspace).unwrap();
    let database = workspace.join("library.sqlite3");
    fs::write(
        &database,
        b"synthetic corrupt workspace contains private text",
    )
    .unwrap();
    let unavailable = run(&counts, 0);
    assert_eq!(
        unavailable["report"]["inventory"]["workspaceAvailable"],
        false
    );
    assert_eq!(
        unavailable["report"]["inventory"]["workspaceError"],
        "database_error"
    );
    assert_eq!(
        fs::read(&database).unwrap(),
        b"synthetic corrupt workspace contains private text"
    );
    assert!(!unavailable.to_string().contains("private text"));
    fs::remove_file(&database).unwrap();

    run(&["scan", games.to_str().unwrap()], 0);
    let previous_database = fs::read(&database).unwrap();
    let preview = run(&counts, 0);
    assert_eq!(fs::read(&database).unwrap(), previous_database);
    assert!(preview["report"].get("runtime").is_none());
    assert_eq!(preview["report"]["inventory"]["counts"]["present"], 1);
    assert_eq!(preview["report"]["scanJobs"]["completed"], 1);
    let new_file = temp.path().join("support.json");
    let save = |destination: &std::path::Path, fingerprint: &str, expected| {
        run(
            &[
                "diagnostics",
                "--include",
                "inventory,scan-jobs",
                "--output",
                destination.to_str().unwrap(),
                "--fingerprint",
                fingerprint,
            ],
            expected,
        )
    };
    fs::write(games.join("another.bin"), b"second source").unwrap();
    run(&["scan", games.to_str().unwrap()], 0);
    let changed = save(&new_file, preview["fingerprint"].as_str().unwrap(), 1);
    assert_eq!(changed["error"]["code"], "diagnostic_preview_changed");
    assert!(!new_file.exists());

    let previous_database = fs::read(&database).unwrap();
    let preview = run(&counts, 0);
    let fingerprint = preview["fingerprint"].as_str().unwrap();
    let reserved = temp.path().join("LIBRARY.SQLITE3");
    let rejection = save(&reserved, fingerprint, 1);
    assert_eq!(rejection["error"]["code"], "diagnostic_destination_in_use");
    assert!(!reserved.exists());
    assert_eq!(save(&new_file, fingerprint, 0), preview);
    assert_eq!(fs::read(&database).unwrap(), previous_database);
    let bytes = fs::read(&new_file).unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&bytes).unwrap(),
        preview["report"]
    );
    let report = String::from_utf8(bytes.clone()).unwrap();
    for private in [
        "private workspace name",
        "private folder name",
        "private entry name",
        "private fixture contents",
        "synthetic diagnostic secret",
        "another.bin",
    ] {
        assert!(!report.contains(private), "leaked {private:?}");
    }
    let refusal = save(&new_file, fingerprint, 1);
    assert_eq!(refusal["error"]["code"], "diagnostic_destination_in_use");
    assert_eq!(fs::read(&new_file).unwrap(), bytes);
    assert_eq!(fs::read(personal).unwrap(), b"private fixture contents");
}

#[test]
fn indexed_pages_keep_duplicate_paths_distinct_and_reject_stale_cursors() {
    let temp = TempDir::new().unwrap();
    let workspace = temp.path().join("workspace");
    let root = temp.path().join("files");
    let nested = root.join("nested");
    fs::create_dir_all(&nested).unwrap();
    fs::write(root.join("first.bin"), b"first").unwrap();
    fs::write(nested.join("missing.bin"), b"fixture will be removed").unwrap();
    fs::write(
        nested.join("present.bin"),
        b"same file under overlapping roots",
    )
    .unwrap();
    let run = |args: &[&str], expected_exit: i32| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .arg("--data-dir")
            .arg(&workspace)
            .arg("--json")
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected_exit), "{output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let parent_scan = ["scan", root.to_str().unwrap()];
    let child_scan = ["scan", nested.to_str().unwrap()];
    let empty_folder = root.join("empty");
    fs::create_dir(&empty_folder).unwrap();
    assert_eq!(
        run(&["library-overview"], 0)["counts"],
        serde_json::json!({"files": 0, "present": 0, "missing": 0})
    );
    let empty_root = run(&["scan", empty_folder.to_str().unwrap()], 0);
    run(&parent_scan, 0);
    let child = run(&child_scan, 0);
    let child_id = child["rootId"].as_str().unwrap();
    fs::remove_file(nested.join("missing.bin")).unwrap();
    run(&parent_scan, 0);
    run(&child_scan, 0);

    let first = run(&["library-page", "--page-size", "1"], 0);
    let overview = run(&["library-overview"], 0);
    assert_eq!(overview["revision"], first["revision"]);
    assert_eq!(
        overview["counts"],
        serde_json::json!({"files": 5, "present": 3, "missing": 2})
    );
    let roots = overview["roots"].as_array().unwrap();
    let root_counts =
        |id: &Value| &roots.iter().find(|item| item["root"]["id"] == *id).unwrap()["counts"];
    assert_eq!(
        root_counts(&child["rootId"]),
        &serde_json::json!({"files": 2, "present": 1, "missing": 1})
    );
    assert_eq!(
        root_counts(&empty_root["rootId"]),
        &serde_json::json!({"files": 0, "present": 0, "missing": 0})
    );
    assert!(overview.get("entries").is_none());
    assert!(overview["lastScan"]["jobId"].is_string());
    assert!(overview["lastScan"].get("issues").is_none());
    let first_cursor = first["nextCursor"].as_str().unwrap();
    let different_filter = run(
        &["library-page", "--cursor", first_cursor, "--root", child_id],
        1,
    );
    assert_eq!(different_filter["error"]["code"], "invalid_library_page");
    let mut page = first.clone();
    let mut actual = Vec::new();
    loop {
        let entries = page["entries"].as_array().unwrap();
        assert_eq!(page["revision"], overview["revision"]);
        assert_eq!(entries.len(), 1);
        actual.push(entries[0].clone());
        assert!(actual.len() <= 5, "cursor did not advance");
        let Some(cursor) = page["nextCursor"].as_str() else {
            break;
        };
        page = run(&["library-page", "--page-size", "1", "--cursor", cursor], 0);
    }
    let snapshot = run(&["library"], 0);
    let mut expected = snapshot["entries"].as_array().unwrap().clone();
    expected.sort_by(|a, b| {
        (a["path"].as_str(), a["id"].as_str()).cmp(&(b["path"].as_str(), b["id"].as_str()))
    });
    assert_eq!(actual, expected);
    assert_eq!(actual.len(), 5);

    let all_missing = run(&["library-page", "--availability", "missing"], 0);
    assert_eq!(all_missing["entries"].as_array().unwrap().len(), 2);
    let child_missing = run(
        &[
            "library-page",
            "--root",
            child_id,
            "--availability",
            "missing",
        ],
        0,
    );
    let entries = child_missing["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["rootId"], child_id);
    assert_eq!(entries[0]["fileName"], "missing.bin");

    run(&child_scan, 0);
    let changed_overview = run(&["library-overview"], 0);
    assert_ne!(changed_overview["revision"], overview["revision"]);
    assert_eq!(changed_overview["counts"], overview["counts"]);
    let stale = run(&["library-page", "--cursor", first_cursor], 1);
    assert_eq!(stale["error"]["code"], "library_changed");
    let invalid_size = run(&["library-page", "--page-size", "201"], 1);
    assert_eq!(invalid_size["error"]["code"], "invalid_library_page");
}

#[test]
fn paged_search_matches_literal_unicode_across_candidate_batches() {
    let temp = TempDir::new().unwrap();
    let workspace = temp.path().join("workspace");
    let root = temp.path().join("files");
    let late_folder = root.join("z-Café%");
    fs::create_dir_all(&late_folder).unwrap();
    let first_path = root.join("a-Café%.bin");
    fs::write(&first_path, b"first").unwrap();
    for index in 0..170 {
        fs::write(root.join(format!("m{index:03}.bin")), b"unrelated").unwrap();
    }
    fs::write(late_folder.join("late.bin"), b"late path match").unwrap();
    let run = |args: &[&str], code| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .arg("--data-dir")
            .arg(&workspace)
            .arg("--json")
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(code), "{output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    run(&["scan", root.to_str().unwrap()], 0);
    let page = run(
        &["library-page", "--query", "  CAFÉ% ", "--page-size", "1"],
        0,
    );
    assert_eq!(page["entries"][0]["fileName"], "a-Café%.bin");
    let cursor = page["nextCursor"].as_str().unwrap();
    let next = run(
        &[
            "library-page",
            "--query",
            "café%",
            "--page-size",
            "1",
            "--cursor",
            cursor,
        ],
        0,
    );
    assert_eq!(next["entries"][0]["fileName"], "late.bin");
    assert!(next["nextCursor"].is_null());
    assert_eq!(page["revision"], next["revision"]);
    let wrong = run(&["library-page", "--query", "café", "--cursor", cursor], 1);
    assert_eq!(wrong["error"]["code"], "invalid_library_page");
    let unrelated = run(&["library-page", "--query", "m000.bin"], 0);
    let mut forged: Value = serde_json::from_str(cursor).unwrap();
    forged["entry_id"] = unrelated["entries"][0]["id"].clone();
    let wrong = run(
        &[
            "library-page",
            "--query",
            "café%",
            "--cursor",
            &forged.to_string(),
        ],
        1,
    );
    assert_eq!(wrong["error"]["code"], "invalid_library_page");
    assert!(
        run(&["library-page", "--query", "m%000"], 0)["entries"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(
        run(&["library-page", "--query", "late.bin z-Café%"], 0)["entries"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let dense = run(
        &["library-page", "--query", ".bin", "--page-size", "150"],
        0,
    );
    let next_dense = run(
        &[
            "library-page",
            "--query",
            ".bin",
            "--page-size",
            "150",
            "--cursor",
            dense["nextCursor"].as_str().unwrap(),
        ],
        0,
    );
    let earlier = dense["entries"].as_array().unwrap();
    let later = next_dense["entries"].as_array().unwrap();
    assert_eq!(earlier.len(), 150);
    assert_eq!(later.len(), 22);
    assert!(earlier.last().unwrap()["path"].as_str() < later.first().unwrap()["path"].as_str());
    assert!(next_dense["nextCursor"].is_null());

    fs::remove_file(first_path).unwrap();
    run(&["scan", root.to_str().unwrap()], 0);
    let stale = run(&["library-page", "--query", "café%", "--cursor", cursor], 1);
    assert_eq!(stale["error"]["code"], "library_changed");
    let missing = run(
        &[
            "library-page",
            "--query",
            "café%",
            "--availability",
            "missing",
        ],
        0,
    );
    let matches = missing["entries"].as_array().unwrap();
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0]["fileName"], "a-Café%.bin");
}

#[test]
fn scan_history_reaches_old_attempts_and_backup_rejects_old_invalid_rows() {
    use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};

    let temp = TempDir::new().unwrap();
    let data = temp.path().join("work");
    let games = temp.path().join("games");
    fs::create_dir(&games).unwrap();
    fs::write(games.join("fixture.bin"), b"unchanged source").unwrap();
    let games = fs::canonicalize(games).unwrap();
    let run = |args: &[&str], expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .arg("--data-dir")
            .arg(&data)
            .arg("--json")
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected), "{output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let root = games.to_str().unwrap();
    run(&["scan", root], 0);
    run(&["scan", root], 0);

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let database = data.join("library.sqlite3");
    runtime.block_on(async {
        let mut connection =
            SqliteConnection::connect_with(&SqliteConnectOptions::new().filename(&database))
                .await
                .unwrap();
        sqlx::query(
            "WITH RECURSIVE n(i) AS (VALUES(-203) UNION ALL SELECT i + 1 FROM n WHERE i < 0)
             INSERT INTO scan_jobs (sequence, id, root_path, state, started_at, updated_at)
             SELECT i, 'fixture-' || i, ?, 'interrupted', '2026-12-01T00:00:00Z',
                    '2026-12-01T00:00:00Z' FROM n",
        )
        .bind(root)
        .execute(&mut connection)
        .await
        .unwrap();
        connection.close().await.unwrap();
    });

    let first = run(&["scan-jobs", "--page-size", "200"], 0);
    assert_eq!(first["jobs"].as_array().unwrap().len(), 200);
    let cursor = first["nextCursor"].as_str().unwrap();
    let invalid = run(&["scan-jobs", "--cursor", "bogus"], 1);
    assert_eq!(invalid["error"]["code"], "invalid_scan_job_page");
    let older = run(&["scan-jobs", "--cursor", cursor], 0);
    assert_eq!(older["jobs"].as_array().unwrap().len(), 6);
    assert!(older["nextCursor"].is_null());
    assert_eq!(older["jobs"][5]["id"], "fixture--203");
    let retried = run(&["retry-scan", "fixture--203"], 0);
    assert_eq!(retried["filesUnchanged"], 1);
    assert_eq!(run(&["scan-jobs", "--cursor", cursor], 0), older);
    assert_eq!(
        run(&["scan-jobs", "--page-size", "1"], 0)["jobs"][0]["retryOf"],
        "fixture--203"
    );

    let archive = temp.path().join("archive.sqlite3");
    let archive_arg = archive.to_str().unwrap();
    assert_eq!(
        run(&["backup-workspace", archive_arg], 0)["scanAttempts"],
        207
    );
    let change_archive = |sql: &'static str| {
        runtime.block_on(async {
            let mut connection =
                SqliteConnection::connect_with(&SqliteConnectOptions::new().filename(&archive))
                    .await
                    .unwrap();
            sqlx::query(sql).execute(&mut connection).await.unwrap();
            connection.close().await.unwrap();
        });
    };
    change_archive("UPDATE scan_jobs SET error_code = 'unknown' WHERE sequence = -203");
    let invalid = run(&["inspect-backup", archive_arg], 1);
    assert_eq!(invalid["error"]["code"], "invalid_workspace_backup");

    change_archive("UPDATE scan_jobs SET error_code = NULL WHERE sequence = -203");
    change_archive(
        "UPDATE scan_history SET report_json = '{}' WHERE id = (SELECT min(id) FROM scan_history)",
    );
    let invalid = run(&["inspect-backup", archive_arg], 1);
    assert_eq!(invalid["error"]["code"], "invalid_workspace_backup");
    assert_eq!(
        fs::read(games.join("fixture.bin")).unwrap(),
        b"unchanged source"
    );
}

#[test]
fn concurrent_first_open_migrates_one_workspace() {
    let temp = TempDir::new().unwrap();
    let workspace = temp.path().join("new");
    let processes: Vec<_> = (0..6)
        .map(|_| {
            Command::new(env!("CARGO_BIN_EXE_raden"))
                .arg("--data-dir")
                .arg(&workspace)
                .args(["--json", "scan-jobs"])
                .stdout(Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    let outputs: Vec<_> = processes
        .into_iter()
        .map(|process| process.wait_with_output().unwrap())
        .collect();
    for output in outputs {
        assert!(output.status.success(), "{output:?}");
        let jobs: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(jobs, serde_json::json!({"jobs": [], "nextCursor": null}));
    }
}

#[test]
fn abrupt_scan_process_death_preserves_publication_and_recovers_for_retry() {
    verify_abrupt_scan_retry(false);
}

#[cfg(windows)]
#[test]
fn interrupted_ntfs_first_import_cannot_retry_against_a_substitute() {
    verify_abrupt_scan_retry(true);
}

#[expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "This helper is shared by process-death tests and must fail on fixture errors"
)]
fn verify_abrupt_scan_retry(first_import: bool) {
    use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};
    use std::time::{Duration, Instant};

    const CHILD_FIXTURE: &str = "RABBITDEN_TEST_SCAN_CRASH_FIXTURE";
    if let Some(fixture) = std::env::var_os(CHILD_FIXTURE) {
        let fixture = std::path::PathBuf::from(fixture);
        let database = fixture.join("workspace/library.sqlite3");
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async {
            let library = rabbitden_core::Library::open(&database).await.unwrap();
            let options = SqliteConnectOptions::new().filename(&database);
            let mut connection = SqliteConnection::connect_with(&options).await.unwrap();
            // Add the fault after normal startup has validated the real schema.
            // The scan can stage rows, but only process death ends publication.
            sqlx::query(
                "CREATE TRIGGER hold_scan_publication BEFORE UPDATE OF state ON scan_jobs
                 WHEN OLD.state = 'running' AND NEW.state = 'completed'
                 BEGIN
                   SELECT count(*) FROM (
                     WITH RECURSIVE waiting(value) AS (
                       VALUES(1) UNION ALL SELECT value FROM waiting
                     ) SELECT value FROM waiting
                   );
                 END",
            )
            .execute(&mut connection)
            .await
            .unwrap();
            connection.close().await.unwrap();
            library.scan(fixture.join("files")).await.unwrap();
        });
        panic!("The test child returned from the publication barrier");
    }

    // Reap a failed fixture as well as the intentionally killed process.
    struct ScanProcess(std::process::Child);
    impl Drop for ScanProcess {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    let temp = TempDir::new().unwrap();
    let workspace = temp.path().join("workspace");
    let root = temp.path().join("files");
    fs::create_dir(&root).unwrap();
    let original = root.join("original.bin");
    fs::write(&original, b"original source bytes").unwrap();
    let run_with_status = |args: &[&str], expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .arg("--data-dir")
            .arg(&workspace)
            .arg("--json")
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected), "{args:?} {output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let run = |args: &[&str]| run_with_status(args, 0);
    if !first_import {
        run(&["scan", root.to_str().unwrap()]);
    }
    let published = run(&["library"]);
    let overview = run(&["library-overview"]);

    const NEW_FILES: u64 = 256;
    for index in 0..NEW_FILES {
        fs::write(
            root.join(format!("new-{index:04}.bin")),
            b"new synthetic file",
        )
        .unwrap();
    }
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let database = workspace.join("library.sqlite3");
    let mut inspection = runtime.block_on(async {
        let options = SqliteConnectOptions::new()
            .filename(&database)
            .busy_timeout(Duration::from_secs(5));
        SqliteConnection::connect_with(&options).await.unwrap()
    });
    let mut process = ScanProcess(
        Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "abrupt_scan_process_death_preserves_publication_and_recovers_for_retry",
            ])
            .env(CHILD_FIXTURE, temp.path())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let (abandoned, checkpointed) = runtime.block_on(async {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            assert!(
                process.0.try_wait().unwrap().is_none(),
                "scan finished before a committed staging batch was observed"
            );
            // WAL reads can observe committed batches even if the child already
            // holds the publication writer. Its barrier cannot commit past us.
            let staged = sqlx::query_scalar::<_, String>(
                "SELECT id FROM scan_jobs WHERE state = 'running' AND EXISTS (SELECT 1 FROM scan_staged_files WHERE job_id = scan_jobs.id)",
            )
            .fetch_optional(&mut inspection)
            .await
            .unwrap();
            if let Some(job_id) = staged {
                process.0.kill().unwrap();
                assert!(!process.0.wait().unwrap().success());
                let (examined, durable): (i64, i64) = sqlx::query_as(
                    r#"SELECT files_examined,
                              (SELECT count(*) FROM scan_staged_files WHERE job_id = scan_jobs.id)
                       FROM scan_jobs WHERE id = ?"#,
                )
                .bind(&job_id)
                .fetch_one(&mut inspection)
                .await
                .unwrap();
                assert!(durable > 0);
                assert_eq!(examined, durable, "job progress must match the committed observations");
                break (job_id, durable);
            }
            assert!(Instant::now() < deadline, "no committed staging batch");
            std::thread::sleep(Duration::from_millis(2));
        }
    });

    runtime.block_on(async {
        // Remove the fault fixture before another process validates the schema.
        sqlx::query("DROP TRIGGER hold_scan_publication")
            .execute(&mut inspection)
            .await
            .unwrap();
        inspection.close().await.unwrap();
    });

    // These are new CLI processes, acquiring the released OS lock and reopening
    // the real WAL-backed workspace rather than sharing the killed runtime.
    assert_eq!(run(&["library"]), published);
    assert_eq!(run(&["library-overview"]), overview);
    let recovered = run(&["scan-jobs"]);
    assert_eq!(recovered["jobs"][0]["id"], abandoned);
    assert_eq!(recovered["jobs"][0]["state"], "interrupted");
    assert_eq!(recovered["jobs"][0]["filesExamined"], checkpointed);
    let staged: i64 = runtime.block_on(async {
        let options = SqliteConnectOptions::new()
            .filename(&database)
            .read_only(true);
        let mut inspection = SqliteConnection::connect_with(&options).await.unwrap();
        sqlx::query_scalar("SELECT count(*) FROM scan_staged_files")
            .fetch_one(&mut inspection)
            .await
            .unwrap()
    });
    assert_eq!(staged, 0, "abandoned staged rows are removed on recovery");
    assert_eq!(run(&["library"]), published);
    if first_import {
        let moved = temp.path().join("original");
        let substitute = temp.path().join("substitute");
        fs::rename(&root, &moved).unwrap();
        fs::create_dir(&root).unwrap();
        fs::write(root.join("unrelated.bin"), b"substitute source").unwrap();
        let refusal = run_with_status(&["retry-scan", &abandoned], 1);
        assert_eq!(refusal["error"]["code"], "root_binding_changed");
        assert_eq!(run(&["library-overview"]), overview);
        assert_eq!(run(&["library"]), published);
        assert_eq!(run(&["scan-jobs"]), recovered);
        fs::rename(&root, &substitute).unwrap();
        fs::rename(&moved, &root).unwrap();
        assert_eq!(
            fs::read(substitute.join("unrelated.bin")).unwrap(),
            b"substitute source"
        );
    }
    let retried = run(&["retry-scan", &abandoned]);
    assert_eq!(retried["complete"], true);
    assert_eq!(retried["filesAdded"], NEW_FILES + u64::from(first_import));
    assert_eq!(retried["filesUnchanged"], u64::from(!first_import));
    let attempts = run(&["scan-jobs"]);
    assert_eq!(attempts["jobs"][0]["retryOf"], abandoned);
    assert_eq!(attempts["jobs"][0]["state"], "completed");
    assert_eq!(attempts["jobs"][1]["state"], "interrupted");
    assert_eq!(run(&["library-overview"])["counts"]["files"], NEW_FILES + 1);
    assert_eq!(fs::read(&original).unwrap(), b"original source bytes");
}

#[cfg(unix)]
#[test]
fn an_explicit_database_alias_uses_the_resolved_workspace_or_fails_before_creation() {
    let temp = TempDir::new().unwrap();
    let alias = temp.path().join("alias");
    let real = temp.path().join("real");
    let files = temp.path().join("files");
    for directory in [&alias, &real, &files] {
        fs::create_dir(directory).unwrap();
    }
    fs::write(files.join("source.bin"), b"sample").unwrap();
    let database = real.join("library.sqlite3");
    std::os::unix::fs::symlink(&database, alias.join("library.sqlite3")).unwrap();
    let run = |workspace: &std::path::Path, args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_raden"))
            .arg("--data-dir")
            .arg(workspace)
            .arg("--json")
            .args(args)
            .output()
            .unwrap()
    };
    let scan = ["scan", files.to_str().unwrap()];
    let rejected = run(&alias, &scan);
    assert_eq!(rejected.status.code(), Some(1));
    let error: Value = serde_json::from_slice(&rejected.stdout).unwrap();
    assert_eq!(error["error"]["code"], "filesystem_error");
    assert!(!database.exists());
    assert_eq!(fs::read_dir(&alias).unwrap().count(), 1);
    assert_eq!(fs::read_dir(&real).unwrap().count(), 0);

    let accepted = run(&real, &scan);
    assert!(accepted.status.success(), "{accepted:?}");
    let linked_jobs = run(&alias, &["scan-jobs"]);
    assert!(linked_jobs.status.success(), "{linked_jobs:?}");
    assert_eq!(linked_jobs.stdout, run(&real, &["scan-jobs"]).stdout);
    assert_eq!(fs::read_dir(&alias).unwrap().count(), 1);
}

#[test]
fn doctor_reports_distinct_channel_namespaces() {
    let doctor = |channel: &str| {
        let result = Command::new(env!("CARGO_BIN_EXE_raden"))
            .args(["--channel", channel, "doctor", "--json"])
            .output()
            .unwrap();
        assert!(result.status.success());
        serde_json::from_slice::<Value>(&result.stdout).unwrap()
    };
    let stable = doctor("stable");
    let preview = doctor("preview");
    assert_eq!(stable["channel"], "stable");
    assert_eq!(preview["channel"], "preview");
    assert_eq!(stable["applicationId"], "io.github.boburning.rabbitden");
    assert_eq!(
        preview["applicationId"],
        "io.github.boburning.rabbitden.preview"
    );
    for key in ["dataDirectory", "configDirectory", "cacheDirectory"] {
        assert!(stable[key].is_string());
        assert!(preview[key].is_string());
        assert_ne!(stable[key], preview[key]);
    }
    for args in [
        ["--channel", "preview", "--data-dir", "workspace", "doctor"],
        ["doctor", "--channel", "preview", "--data-dir", "workspace"],
        ["--channel", "preview", "doctor", "--data-dir", "workspace"],
        ["--data-dir", "workspace", "doctor", "--channel", "preview"],
    ] {
        let ambiguous = Command::new(env!("CARGO_BIN_EXE_raden"))
            .args(args)
            .output()
            .unwrap();
        assert_eq!(ambiguous.status.code(), Some(2), "{args:?}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_default_preview_workspace_keeps_stable_and_bootstrap_inventories_untouched() {
    let temp = TempDir::new().unwrap();
    let data = temp.path().join("data");
    let stable_games = temp.path().join("stable-games");
    let preview_games = temp.path().join("preview-games");
    fs::create_dir(&stable_games).unwrap();
    fs::create_dir(&preview_games).unwrap();
    fs::write(stable_games.join("stable.bin"), b"stable source").unwrap();
    fs::write(preview_games.join("preview.bin"), b"preview source").unwrap();
    let invoke = |command: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_raden"))
            .env("HOME", temp.path())
            .env("XDG_DATA_HOME", &data)
            .env("XDG_CONFIG_HOME", temp.path().join("config"))
            .env("XDG_CACHE_HOME", temp.path().join("cache"))
            .args(command)
            .arg("--json")
            .output()
            .unwrap()
    };
    let run = |command: &[&str]| {
        let output = invoke(command);
        assert!(output.status.success(), "{:?}", output);
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let bootstrap = data.join("rabbitden");
    run(&[
        "--data-dir",
        bootstrap.to_str().unwrap(),
        "scan",
        stable_games.to_str().unwrap(),
    ]);
    let original_bootstrap = fs::read(bootstrap.join("library.sqlite3")).unwrap();

    run(&["scan", stable_games.to_str().unwrap()]);
    let stable = run(&["library"]);
    assert_eq!(stable["entries"][0]["relativePath"], "stable.bin");
    let stable_doctor = run(&["doctor"]);
    let stable_db = std::path::Path::new(stable_doctor["databasePath"].as_str().unwrap());
    let preview_doctor = run(&["--channel", "preview", "doctor"]);
    let preview_data = std::path::Path::new(preview_doctor["dataDirectory"].as_str().unwrap());
    let scan_preview = [
        "--channel",
        "preview",
        "scan",
        preview_games.to_str().unwrap(),
    ];
    let reject_preview = || {
        let output = invoke(&scan_preview);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(failure["error"]["code"], "filesystem_error");
    };
    let stable_bytes = fs::read(stable_db).unwrap();
    fs::create_dir_all(preview_data.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(stable_db.parent().unwrap(), preview_data).unwrap();
    reject_preview();
    fs::remove_file(preview_data).unwrap();
    fs::create_dir(preview_data).unwrap();
    for name in [
        "library.sqlite3",
        "library.sqlite3-wal",
        "library.sqlite3-shm",
    ] {
        let preview_file = preview_data.join(name);
        fs::hard_link(bootstrap.join("library.sqlite3"), &preview_file).unwrap();
        reject_preview();
        fs::remove_file(preview_file).unwrap();
    }
    assert_eq!(fs::read(stable_db).unwrap(), stable_bytes);
    let reserved_preview_database = preview_data.join("library.sqlite3");
    let refused = invoke(&[
        "backup-workspace",
        reserved_preview_database.to_str().unwrap(),
    ]);
    assert_eq!(refused.status.code(), Some(1));
    let error: Value = serde_json::from_slice(&refused.stdout).unwrap();
    assert_eq!(error["error"]["code"], "backup_destination_in_use");
    assert!(!reserved_preview_database.exists());
    assert_eq!(
        run(&["--channel", "preview", "library"])["entries"],
        serde_json::json!([])
    );
    run(&scan_preview);
    let preview = run(&["--channel", "preview", "library"]);
    assert_eq!(preview["entries"][0]["relativePath"], "preview.bin");
    let backup = temp.path().join("preview recovery.sqlite3");
    let receipt = run(&[
        "--channel",
        "preview",
        "backup-workspace",
        backup.to_str().unwrap(),
    ]);
    assert_eq!(receipt["sourceChannel"], "preview");
    assert_eq!(receipt["files"], 1);
    let mixed_case = data.join("IO.GITHUB.BOBURNING.RABBITDEN/DATA");
    for destination in [stable_db.parent().unwrap(), preview_data, &mixed_case] {
        if destination.is_dir() {
            let result = run(&[
                "preview-restore",
                backup.to_str().unwrap(),
                destination.to_str().unwrap(),
            ]);
            assert_eq!(result["status"], "reserved_destination");
            assert!(result["fingerprint"].is_null());
        }
    }
    assert_eq!(run(&["library"]), stable);
    assert_eq!(
        fs::read(bootstrap.join("library.sqlite3")).unwrap(),
        original_bootstrap
    );
}

#[test]
fn full_name_binary_uses_the_same_cli() {
    let output = Command::new(env!("CARGO_BIN_EXE_rabbitden"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        format!("raden {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn probes_one_scanned_ines_copy_with_official_hashing_and_tracks_changed_bytes() {
    use std::fs::{FileTimes, OpenOptions};

    let temp = TempDir::new().unwrap();
    let games = temp.path().join("games");
    fs::create_dir(&games).unwrap();

    let mut image = vec![0; 16 + 16_384];
    image[..4].copy_from_slice(b"NES\x1a");
    image[4] = 1;
    let first = games.join("fixture.bin");
    fs::write(&first, &image).unwrap();

    image[6] = 1;
    fs::write(games.join("other-header.nes"), &image).unwrap();
    fs::write(games.join("short.nes"), &image[..64]).unwrap();
    fs::write(games.join("unsupported.nes"), b"unrecognized image").unwrap();

    let run = |arguments: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args(["--data-dir", "workspace", "--json"])
            .args(arguments)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    run(&["scan", "games"]);
    let inventory = run(&["library"]);
    let copy_id = |file: &str| {
        inventory["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["fileName"] == file)
            .unwrap()["id"]
            .as_str()
            .unwrap()
    };
    let probe = |file, system| run(&["probe-ra-hash", copy_id(file), "--system-id", system]);

    let first_probe = probe("fixture.bin", "7");
    let variant = probe("other-header.nes", "7");
    for observed in [&first_probe, &variant] {
        assert_eq!(observed["result"]["state"], "computed");
        assert_eq!(
            observed["result"]["raHash"],
            "ce338fe6899778aacfc28414f2d9498b"
        );
    }
    assert_ne!(
        first_probe["result"]["fileSha256"],
        variant["result"]["fileSha256"]
    );
    assert_ne!(first_probe["copyId"], variant["copyId"]);
    assert_eq!(
        probe("fixture.bin", "9")["result"]["state"],
        "unsupported_system"
    );
    assert_eq!(
        probe("fixture.bin", "2")["result"]["state"],
        "unsupported_format"
    );
    assert_eq!(
        probe("fixture.bin", "5")["result"]["state"],
        "unsupported_format"
    );
    assert_eq!(
        probe("unsupported.nes", "7")["result"]["state"],
        "unsupported_format"
    );
    assert_eq!(probe("short.nes", "7")["result"]["state"], "rejected_image");

    let modified = fs::metadata(&first).unwrap().modified().unwrap();
    image[6] = 0;
    assert_eq!(fs::read(&first).unwrap(), image);
    image[16] = 4;
    fs::write(&first, &image).unwrap();
    OpenOptions::new()
        .write(true)
        .open(&first)
        .unwrap()
        .set_times(FileTimes::new().set_modified(modified))
        .unwrap();
    assert_eq!(probe("fixture.bin", "7")["result"]["state"], "copy_changed");
    assert_eq!(run(&["library"]), inventory);
    assert_eq!(fs::read(&first).unwrap(), image);
}

#[test]
fn identifies_game_boy_and_game_boy_color_copies_by_system() {
    const RA_HASH: &str = "8145426a211b5f84e9ee23fe2daade70";
    const COLOR_RA_HASH: &str = "ed9d4652370e70128c513e52754c7df1";
    let temp = TempDir::new().unwrap();
    let games = temp.path().join("games");
    fs::create_dir(&games).unwrap();
    let game = games.join("synthetic.bin");
    let mut image = vec![0_u8; 32_768];
    image[0x14d] = 0xe7;
    image[32_767] = 0x37;
    fs::write(&game, &image).unwrap();
    fs::write(games.join("truncated.gb"), &image[..0x150]).unwrap();
    // The header checksum remains valid after marking the image as CGB-only.
    let mut color = image.clone();
    color[0x143] = 0xc0;
    color[0x14d] = 0x27;
    fs::write(games.join("color.gb"), &color).unwrap();
    fs::write(games.join("truncated.gbc"), &color[..0x150]).unwrap();
    let mut dual_mode = color.clone();
    dual_mode[0x143] = 0x80;
    dual_mode[0x14d] = 0x67;
    fs::write(games.join("dual-mode.gbc"), &dual_mode).unwrap();
    let mut noncanonical = color.clone();
    noncanonical[0x143] = 0x81;
    noncanonical[0x14d] = 0x66;
    fs::write(games.join("noncanonical-color.gb"), noncanonical).unwrap();

    let run = |arguments: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args(["--data-dir", "workspace", "--json"])
            .args(arguments)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    run(&["scan", "games"]);
    let inventory = run(&["library"]);
    let entries = inventory["entries"].as_array().unwrap();
    let copy_id = |name| {
        entries
            .iter()
            .find(|entry| entry["fileName"] == name)
            .unwrap()["id"]
            .as_str()
            .unwrap()
    };
    for (name, expected) in [
        ("truncated.gb", "rejected_image"),
        ("color.gb", "unsupported_format"),
        ("noncanonical-color.gb", "unsupported_format"),
    ] {
        let rejected = run(&["identify-ra-copy", copy_id(name), "--system-id", "4"]);
        assert_eq!(rejected["probe"]["result"]["state"], expected);
        assert!(rejected["identity"].is_null());
    }

    let selected = copy_id("synthetic.bin");
    let result = run(&["identify-ra-copy", selected, "--system-id", "4"]);
    assert_eq!(result["probe"]["result"]["raHash"], RA_HASH);
    assert_eq!(result["identity"]["state"], "unknown");

    let capture_path = temp.path().join("hashes.json");
    let mut capture = serde_json::json!({
        "formatVersion": 1,
        "systemId": 7,
        "pageGameId": 100,
        "sourceUrl": "https://retroachievements.org/game/100/hashes",
        "title": "Synthetic listing",
        "capturedAt": "2026-01-01T00:00:00Z",
        "listedHashCount": 1,
        "hashes": [{"md5": RA_HASH, "labels": ["synthetic"]}],
    });
    let lookup = ["ra-identity", selected, "--system-id", "4"];
    fs::write(&capture_path, serde_json::to_vec(&capture).unwrap()).unwrap();
    run(&["import-ra-capture", "hashes.json"]);
    assert_eq!(run(&lookup)["state"], "unknown");

    capture["systemId"] = 4.into();
    fs::write(&capture_path, serde_json::to_vec(&capture).unwrap()).unwrap();
    run(&["import-ra-capture", "hashes.json"]);
    let matched = run(&lookup);
    assert_eq!(matched["state"], "listed_compatible");
    assert_eq!(matched["listing"]["pageGameId"], 100);
    assert_eq!(matched["observation"], result["identity"]["observation"]);

    for (name, expected) in [
        ("synthetic.bin", "unsupported_format"),
        ("truncated.gbc", "rejected_image"),
        ("noncanonical-color.gb", "unsupported_format"),
    ] {
        let rejected = run(&["identify-ra-copy", copy_id(name), "--system-id", "6"]);
        assert_eq!(rejected["probe"]["result"]["state"], expected);
        assert!(rejected["identity"].is_null());
    }
    let dual = run(&[
        "identify-ra-copy",
        copy_id("dual-mode.gbc"),
        "--system-id",
        "6",
    ]);
    assert_eq!(
        dual["probe"]["result"]["raHash"],
        "6d6655e177ba5571fe87bc9af2c80f44"
    );
    let selected_color = copy_id("color.gb");
    let result = run(&["identify-ra-copy", selected_color, "--system-id", "6"]);
    assert_eq!(result["probe"]["result"]["raHash"], COLOR_RA_HASH);
    assert_eq!(result["identity"]["state"], "unknown");

    capture["systemId"] = 6.into();
    capture["pageGameId"] = 101.into();
    capture["sourceUrl"] = "https://retroachievements.org/game/101/hashes".into();
    capture["hashes"][0]["md5"] = COLOR_RA_HASH.into();
    fs::write(&capture_path, serde_json::to_vec(&capture).unwrap()).unwrap();
    run(&["import-ra-capture", "hashes.json"]);
    let matched_color = run(&["ra-identity", selected_color, "--system-id", "6"]);
    assert_eq!(matched_color["state"], "listed_compatible");
    assert_eq!(matched_color["listing"]["pageGameId"], 101);
    assert_eq!(
        matched_color["observation"],
        result["identity"]["observation"]
    );
    assert_eq!(run(&lookup), matched);
    assert_eq!(run(&["library"]), inventory);
    assert_eq!(fs::read(game).unwrap(), image);
    assert_eq!(fs::read(games.join("color.gb")).unwrap(), color);
}

#[test]
fn rematches_saved_ra_observations_after_a_scoped_capture_refresh() {
    let temp = TempDir::new().unwrap();
    let games = temp.path().join("games");
    let game = games.join("fixture.nes");
    fs::create_dir(&games).unwrap();
    let mut image = vec![0; 16 + 16_384];
    image[..4].copy_from_slice(b"NES\x1a");
    image[4] = 1;
    fs::write(&game, &image).unwrap();
    let invoke = |workspace, arguments: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args(["--data-dir", workspace, "--json"])
            .args(arguments)
            .output()
            .unwrap()
    };
    let run = |arguments: &[&str]| {
        let output = invoke("workspace", arguments);
        assert!(output.status.success(), "{output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    run(&["scan", "games"]);
    let inventory = run(&["library"]);
    let copy_id = inventory["entries"][0]["id"].as_str().unwrap();
    let lookup = ["ra-identity", copy_id, "--system-id", "7"];
    assert_eq!(run(&lookup)["state"], "unobserved");
    let checked = run(&["identify-ra-copy", copy_id, "--system-id", "7"]);
    let saved = &checked["identity"]["observation"];
    let ra_hash = saved["raHash"].as_str().unwrap();
    let other_hash = "00112233445566778899aabbccddeeff";
    assert_eq!(checked["identity"]["state"], "unknown");

    let capture = temp.path().join("capture.json");
    let import = ["import-ra-capture", "capture.json"];
    let captures = |id, captured_at, hashes: &[(&str, &[&str])]| {
        serde_json::json!({
            "formatVersion": 1,
            "systemId": 7,
            "pageGameId": id,
            "sourceUrl": format!("https://retroachievements.org/game/{id}/hashes"),
            "title": format!("Fixture {id}"),
            "capturedAt": captured_at,
            "listedHashCount": hashes.len(),
            "hashes": hashes.iter().map(|(md5, labels)| {
                serde_json::json!({ "md5": md5, "labels": labels })
            }).collect::<Vec<_>>(),
        })
    };
    let save = |value: &Value| fs::write(&capture, serde_json::to_vec(value).unwrap()).unwrap();

    // Cached matching works after the source directory goes offline, without a new scan.
    let offline = temp.path().join("offline");
    fs::rename(&games, &offline).unwrap();
    let older = captures(10, "2026-01-01T00:00:00Z", &[(other_hash, &["main"])]);
    save(&older);
    run(&import);
    assert_eq!(run(&lookup)["state"], "unknown");

    let corrected = captures(
        10,
        "2026-01-02T00:00:00Z",
        &[(other_hash, &["main"]), (ra_hash, &[])],
    );
    save(&corrected);
    let receipt = run(&import);
    assert_eq!(receipt["updated"], true);
    assert_eq!(run(&import)["updated"], false);
    let matched = run(&lookup);
    assert_eq!(matched["state"], "listed_compatible");
    assert_eq!(matched["listing"]["pageGameId"], 10);
    assert_eq!(
        matched["listing"]["captureSha256"],
        receipt["captureSha256"]
    );
    assert_eq!(matched["observation"], *saved);

    let mut partial = captures(10, "2026-01-03T00:00:00Z", &[(other_hash, &["main"])]);
    partial["listedHashCount"] = 2.into();
    let mut subset = captures(10, "2026-01-03T00:00:00Z", &[]);
    subset["sourceUrl"] = "https://retroachievements.org/game/10/hashes?set=123".into();
    for invalid in [&older, &partial, &subset] {
        save(invalid);
        assert_eq!(invoke("workspace", &import).status.code(), Some(1));
        assert_eq!(run(&lookup), matched);
    }

    save(&captures(11, "2026-01-02T00:00:00Z", &[(ra_hash, &[])]));
    run(&import);
    assert_eq!(run(&lookup)["state"], "multiple_listings");
    save(&captures(10, "2026-01-03T00:00:00Z", &[]));
    run(&import);
    let remaining = run(&lookup);
    assert_eq!(remaining["state"], "listed_compatible");
    assert_eq!(remaining["listing"]["pageGameId"], 11);
    assert_eq!(remaining["observation"], *saved);
    assert_eq!(run(&["library"]), inventory);

    // Both inputs to the derived match survive the normal backup and restore commands.
    run(&["backup-workspace", "backup.sqlite3"]);
    fs::create_dir(temp.path().join("restore")).unwrap();
    let plan = run(&["preview-restore", "backup.sqlite3", "restore"]);
    let fingerprint = plan["fingerprint"].as_str().unwrap();
    run(&[
        "restore-workspace",
        "backup.sqlite3",
        "restore",
        "--fingerprint",
        fingerprint,
    ]);
    let restored = invoke("restore", &lookup);
    assert!(restored.status.success(), "{restored:?}");
    assert_eq!(
        serde_json::from_slice::<Value>(&restored.stdout).unwrap(),
        remaining
    );

    save(&captures(11, "2026-01-03T00:00:00Z", &[]));
    assert_eq!(run(&import)["hashCount"], 0);
    let withdrawn = run(&lookup);
    assert_eq!(withdrawn["state"], "unknown");
    assert_eq!(withdrawn["observation"], *saved);

    fs::rename(&offline, &games).unwrap();
    assert_eq!(fs::read(&game).unwrap(), image);
    image[16] = 1;
    fs::write(&game, &image).unwrap();
    run(&["scan", "games"]);
    let stale = run(&lookup);
    assert_eq!(stale["state"], "copy_changed");
    assert_eq!(stale["observation"], *saved);
}

#[test]
fn game_index_refresh_rejects_invalid_page_bounds_before_opening_a_workspace() {
    let temp = TempDir::new().unwrap();
    for (system, count) in [("7", "0"), ("7", "51"), ("0", "1")] {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .arg("--data-dir")
            .arg(temp.path())
            .args(["--json", "refresh-ra-game-index", system, "--count", count])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(failure["error"]["code"], "invalid_ra_index_page");
        assert!(!temp.path().join("library.sqlite3").exists());
    }
}

#[test]
fn rematches_game_index_ownership_without_reopening_the_copy() {
    let temp = TempDir::new().unwrap();
    let games = temp.path().join("games");
    fs::create_dir(&games).unwrap();
    let game_file = games.join("synthetic.nes");
    let mut image = vec![0; 16 + 16_384];
    image[..4].copy_from_slice(b"NES\x1a");
    image[4] = 1;
    fs::write(&game_file, &image).unwrap();
    let invoke = |workspace, arguments: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args(["--data-dir", workspace, "--json"])
            .args(arguments)
            .output()
            .unwrap()
    };
    let run = |arguments: &[&str]| {
        let output = invoke("workspace", arguments);
        assert!(output.status.success(), "{output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    run(&["scan", "games"]);
    let inventory = run(&["library"]);
    let copy_id = inventory["entries"][0]["id"].as_str().unwrap();
    let lookup = ["ra-game-ownership", copy_id, "--system-id", "7"];
    let sets_lookup = ["ra-copy-game-sets", copy_id, "--system-id", "7"];
    assert_eq!(run(&lookup)["ownership"]["state"], "hash_unavailable");
    let no_hash = run(&sets_lookup);
    assert_eq!(no_hash["ownership"]["state"], "hash_unavailable");
    assert!(no_hash["catalog"].is_null());
    let checked = run(&["identify-ra-copy", copy_id, "--system-id", "7"]);
    let observation = &checked["identity"]["observation"];
    let hash = observation["raHash"].as_str().unwrap();
    assert_eq!(run(&lookup)["ownership"]["state"], "unknown");

    // Related-set hashes can appear on public listing pages with another game ID.
    fs::write(
        temp.path().join("listing.json"),
        serde_json::to_vec(&serde_json::json!({
            "formatVersion": 1,
            "systemId": 7,
            "pageGameId": 90,
            "sourceUrl": "https://retroachievements.org/game/90/hashes",
            "title": "Synthetic related listing",
            "capturedAt": "2026-01-02T00:00:00Z",
            "listedHashCount": 1,
            "hashes": [{ "md5": hash, "labels": [] }]
        }))
        .unwrap(),
    )
    .unwrap();
    let offline = temp.path().join("offline");
    fs::rename(&games, &offline).unwrap();
    let import = ["import-ra-game-index", "index.json"];
    let save = |value: &Value| {
        fs::write(
            temp.path().join("index.json"),
            serde_json::to_vec(value).unwrap(),
        )
        .unwrap();
    };
    let game = |id, hashes: &[&str]| {
        serde_json::json!({
            "ID": id,
            "Title": format!("Synthetic game {id}"),
            "ConsoleID": 7,
            "NumAchievements": 0,
            "DateModified": "2026-01-01 12:00:00",
            "ImageIcon": "/Images/020895.png",
            "Hashes": hashes
        })
    };
    let page = |captured_at, rows: Vec<Value>| {
        serde_json::json!({
            "formatVersion": 1, "systemId": 7, "offset": 0, "requestedCount": 2,
            "receivedCount": rows.len(), "statusCode": 200,
            "sourceUrl": "https://retroachievements.org/API/API_GetGameList.php?i=7&h=1&o=0&c=2",
            "capturedAt": captured_at, "response": rows
        })
    };
    let first = page("2026-01-02T00:00:00Z", vec![game(10, &[hash])]);
    save(&first);
    let receipt = run(&import);
    assert_eq!(receipt["updatedGames"], 1);
    assert_eq!(receipt["sourceKind"], "offline_capture");
    assert_eq!(run(&import)["updatedGames"], 0);
    let text = Command::new(env!("CARGO_BIN_EXE_raden"))
        .current_dir(temp.path())
        .args(["--data-dir", "workspace"])
        .args(lookup)
        .output()
        .unwrap();
    assert!(text.status.success());
    let text = std::str::from_utf8(&text.stdout).unwrap();
    assert!(text.contains("No imported public listing includes this hash."));
    assert!(text.contains("The saved game index links this hash to Synthetic game 10"));
    run(&["import-ra-capture", "listing.json"]);
    let owned = run(&lookup);
    assert_eq!(owned["ownership"]["state"], "matched");
    let owner = &owned["ownership"]["game"];
    assert_eq!(owner["gameId"], 10);
    assert_eq!(owner["sourceKind"], "offline_capture");
    assert_eq!(owner["publishedAchievements"], 0);
    assert_eq!(owner["captureSha256"], receipt["captureSha256"]);
    assert_eq!(owned["identity"]["listing"]["pageGameId"], 90);
    assert_eq!(owned["identity"]["observation"], *observation);

    let import_sets = |game_id, captured_at, sets: &[(u32, &str)]| {
        let links: Vec<_> = sets
            .iter()
            .map(|(id, _)| serde_json::json!({"type": "achievement-sets", "id": id.to_string()}))
            .collect();
        let included: Vec<_> = sets
            .iter()
            .map(|(id, kind)| {
                serde_json::json!({
                    "type": "achievement-sets",
                    "id": id.to_string(),
                    "attributes": {
                        "title": null,
                        "achievementsPublished": 3,
                        "updatedAt": null,
                        "types": [{"gameId": game_id, "type": kind}]
                    }
                })
            })
            .collect();
        let capture = serde_json::json!({
            "formatVersion": 1, "gameId": game_id, "statusCode": 200, "capturedAt": captured_at,
            "sourceUrl": format!("https://retroachievements.org/api/v2/games/{game_id}?include=achievementSets"),
            "response": {
                "data": {
                    "type": "games", "id": format!("{game_id}"),
                    "relationships": {"achievementSets": {"data": links}}
                },
                "included": included
            }
        });
        fs::write(
            temp.path().join("sets.json"),
            serde_json::to_vec(&capture).unwrap(),
        )
        .unwrap();
        run(&["import-ra-game-sets", "sets.json"])
    };
    import_sets(90, "2026-01-02T00:00:00Z", &[(901, "core")]);
    let unavailable = run(&sets_lookup);
    assert_eq!(unavailable["ownership"], owned["ownership"]);
    assert!(unavailable["catalog"].is_null());

    let empty = import_sets(10, "2026-01-02T00:00:00Z", &[]);
    assert_eq!(run(&sets_lookup)["catalog"], empty);
    assert_eq!(empty["sets"], serde_json::json!([]));
    let catalog = import_sets(
        10,
        "2026-01-03T00:00:00Z",
        &[(101, "core"), (102, "challenge")],
    );
    let copy_sets = run(&sets_lookup);
    assert_eq!(copy_sets["catalog"], catalog);
    assert_eq!(copy_sets["catalog"], run(&["ra-game-sets", "10"]));
    assert_eq!(copy_sets["identity"], owned["identity"]);

    let mut invalid = first.clone();
    invalid["statusCode"] = 403.into();
    save(&invalid);
    assert_eq!(invoke("workspace", &import).status.code(), Some(1));
    for field in ["DateModified", "ImageIcon"] {
        let mut incomplete = game(10, &[hash]);
        incomplete.as_object_mut().unwrap().remove(field);
        save(&page("2026-01-03T00:00:00Z", vec![incomplete]));
        assert_eq!(invoke("workspace", &import).status.code(), Some(1));
        assert_eq!(run(&lookup), owned);
    }
    let mut metadata_unavailable = game(13, &[]);
    metadata_unavailable["DateModified"] = Value::Null;
    metadata_unavailable["ImageIcon"] = Value::Null;
    let overlap = page(
        "2026-01-02T00:00:00Z",
        vec![game(10, &[hash]), metadata_unavailable],
    );
    save(&overlap);
    assert_eq!(run(&import)["updatedGames"], 1);
    assert_eq!(run(&lookup), owned);
    for captured_at in ["2026-01-01T00:00:00Z", "2026-01-02T00:00:00Z"] {
        save(&page(captured_at, vec![game(12, &[hash]), game(10, &[])]));
        assert_eq!(invoke("workspace", &import).status.code(), Some(1));
        assert_eq!(
            run(&lookup),
            owned,
            "an overlapping page with stale or conflicting data must roll back as a unit"
        );
    }

    let mut alternate_owner = game(11, &[hash]);
    alternate_owner["ID"] = "11".into();
    alternate_owner["ConsoleID"] = "7".into();
    save(&page("2026-01-03T00:00:00Z", vec![alternate_owner]));
    run(&import);
    assert_eq!(run(&lookup)["ownership"]["state"], "multiple_games");
    let ambiguous = run(&sets_lookup);
    assert_eq!(ambiguous["ownership"]["state"], "multiple_games");
    assert!(ambiguous["catalog"].is_null());
    save(&page("2026-01-04T00:00:00Z", vec![game(11, &[])]));
    run(&import);
    assert_eq!(
        run(&lookup),
        owned,
        "a capture for another game must preserve the owner"
    );
    assert_eq!(run(&["library"]), inventory);

    run(&["backup-workspace", "owner-backup.sqlite3"]);
    fs::create_dir(temp.path().join("restore")).unwrap();
    let preview = run(&["preview-restore", "owner-backup.sqlite3", "restore"]);
    let fingerprint = preview["fingerprint"].as_str().unwrap();
    run(&[
        "restore-workspace",
        "owner-backup.sqlite3",
        "restore",
        "--fingerprint",
        fingerprint,
    ]);
    let restored = invoke("restore", &lookup);
    assert!(restored.status.success(), "{restored:?}");
    assert_eq!(
        serde_json::from_slice::<Value>(&restored.stdout).unwrap(),
        owned
    );
    let restored_sets = invoke("restore", &sets_lookup);
    assert!(restored_sets.status.success(), "{restored_sets:?}");
    assert_eq!(
        serde_json::from_slice::<Value>(&restored_sets.stdout).unwrap(),
        copy_sets
    );

    save(&page("2026-01-04T00:00:00Z", vec![game(10, &[])]));
    run(&import);
    let withdrawn = run(&lookup);
    assert_eq!(withdrawn["ownership"]["state"], "unknown");
    assert_eq!(withdrawn["identity"], owned["identity"]);
    let owner_missing = run(&sets_lookup);
    assert_eq!(owner_missing["ownership"]["state"], "unknown");
    assert!(owner_missing["catalog"].is_null());
    fs::rename(&offline, &games).unwrap();
    assert_eq!(fs::read(game_file).unwrap(), image);
}

#[test]
fn imports_supported_files_with_qualified_patch_references_and_retains_them_on_restore() {
    use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};

    let temp = TempDir::new().unwrap();
    let invoke = |workspace, arguments: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args(["--data-dir", workspace, "--json"])
            .args(arguments)
            .output()
            .unwrap()
    };
    let run = |workspace, arguments: &[&str]| {
        let output = invoke(workspace, arguments);
        assert!(output.status.success(), "{output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let capture = |captured_at, results: Vec<Value>| {
        serde_json::json!({
            "formatVersion": 1,
            "gameId": 101,
            "sourceUrl": "https://retroachievements.org/API/API_GetGameHashes.php?i=101",
            "statusCode": 200,
            "receivedCount": results.len(),
            "capturedAt": captured_at,
            "response": { "Results": results }
        })
    };
    let file = |md5, patch_url: Option<&str>| {
        serde_json::json!({
            "MD5": md5,
            "Name": "Synthetic file",
            "Labels": ["nointro"],
            "PatchUrl": patch_url
        })
    };
    let save = |value: &Value| {
        fs::write(
            temp.path().join("supported.json"),
            serde_json::to_vec(value).unwrap(),
        )
        .unwrap();
    };
    let import = ["import-ra-supported-files", "supported.json"];
    let lookup = ["ra-supported-files", "101"];
    assert_eq!(run("workspace", &lookup), Value::Null);

    let archive =
        "https://github.com/RetroAchievements/RAPatches/raw/main/NES/Synthetic%20Patch.zip";
    let canonical = "https://github.com/RetroAchievements/RAPatches/raw/refs/heads/main/NES/Creator%27s%20Patch.7z";
    let first = capture(
        "2026-01-01T00:00:00Z",
        vec![
            file("A".repeat(32), Some(archive)),
            file("d".repeat(32), Some(canonical)),
            file(
                "e".repeat(32),
                Some(
                    "https://github.com/RetroAchievements/RAPatches/raw/main/NES/%2e%2e/Other.zip",
                ),
            ),
            file(
                "f".repeat(32),
                Some(
                    "https://github.com/RetroAchievements/RAPatches/raw/main/NES/Fake%2fOther.zip",
                ),
            ),
            file("b".repeat(32), None),
            file(
                "c".repeat(32),
                Some(
                    "https://github.com/RetroAchievements/RAPatches/raw/main/NES/Other.zip?x=fixture",
                ),
            ),
        ],
    );
    save(&first);
    let receipt = run("workspace", &import);
    assert_eq!(receipt["updated"], true);
    assert_eq!(receipt["receivedFiles"], 6);
    assert_eq!(run("workspace", &import)["updated"], false);
    let supported = run("workspace", &lookup);
    assert_eq!(supported["source"], receipt["source"]);
    assert_eq!(supported["files"][0]["raHash"], "a".repeat(32));
    assert_eq!(
        supported["files"][0]["labels"],
        serde_json::json!(["nointro"])
    );
    assert_eq!(supported["files"][0]["patch"]["archiveUrl"], archive);
    assert_eq!(
        supported["files"][1]["patch"],
        serde_json::json!({"state": "absent"})
    );
    assert_eq!(
        supported["files"][2]["patch"],
        serde_json::json!({"state": "unqualified"})
    );
    assert_eq!(supported["files"][3]["patch"]["archiveUrl"], canonical);
    for file in &supported["files"].as_array().unwrap()[4..] {
        assert_eq!(file["patch"], serde_json::json!({"state": "unqualified"}));
    }

    let mut invalid = capture("2026-01-02T00:00:00Z", vec![]);
    invalid["statusCode"] = 404.into();
    save(&invalid);
    assert!(!invoke("workspace", &import).status.success());
    let mut positional = capture("2026-01-02T00:00:00Z", vec![]);
    positional["response"] = serde_json::json!([[]]);
    save(&positional);
    assert!(!invoke("workspace", &import).status.success());
    positional["response"] = serde_json::json!({
        "Results": [["d".repeat(32), "Synthetic record", [], null]]
    });
    positional["receivedCount"] = 1.into();
    save(&positional);
    assert!(!invoke("workspace", &import).status.success());
    invalid["statusCode"] = 200.into();
    invalid["receivedCount"] = 1.into();
    save(&invalid);
    assert!(!invoke("workspace", &import).status.success());
    invalid["receivedCount"] = 0.into();
    invalid["sourceUrl"] =
        "https://retroachievements.org/API/API_GetGameHashes.php?i=101&y=fixture".into();
    save(&invalid);
    let rejected = invoke("workspace", &import);
    assert!(!rejected.status.success());
    assert!(!String::from_utf8_lossy(&rejected.stderr).contains("y=fixture"));
    for captured_at in ["2025-12-31T00:00:00Z", "2026-01-01T00:00:00Z"] {
        save(&capture(captured_at, vec![]));
        assert!(!invoke("workspace", &import).status.success());
    }
    assert_eq!(run("workspace", &lookup), supported);

    run(
        "workspace",
        &["backup-workspace", "supported-backup.sqlite3"],
    );
    fs::create_dir(temp.path().join("restore")).unwrap();
    let preview = run(
        "workspace",
        &["preview-restore", "supported-backup.sqlite3", "restore"],
    );
    run(
        "workspace",
        &[
            "restore-workspace",
            "supported-backup.sqlite3",
            "restore",
            "--fingerprint",
            preview["fingerprint"].as_str().unwrap(),
        ],
    );
    assert_eq!(run("restore", &lookup), supported);

    save(&capture("2026-01-02T00:00:00Z", vec![]));
    assert_eq!(run("workspace", &import)["updated"], true);
    let empty = run("workspace", &lookup);
    assert_eq!(empty["files"], serde_json::json!([]));
    assert_eq!(run("restore", &lookup), supported);
    run("workspace", &["backup-workspace", "preserved.sqlite3"]);

    let preview = run(
        "workspace",
        &[
            "preview-replace",
            "supported-backup.sqlite3",
            "workspace",
            "--preserved-backup",
            "preserved.sqlite3",
        ],
    );
    run(
        "workspace",
        &[
            "replace-workspace",
            "supported-backup.sqlite3",
            "workspace",
            "--preserved-backup",
            "preserved.sqlite3",
            "--fingerprint",
            preview["fingerprint"].as_str().unwrap(),
        ],
    );
    assert_eq!(run("workspace", &lookup), supported);
    let preview = run(
        "workspace",
        &[
            "preview-undo-replacement",
            "preserved.sqlite3",
            "workspace",
            "--installed-backup",
            "supported-backup.sqlite3",
        ],
    );
    run(
        "workspace",
        &[
            "undo-replacement",
            "preserved.sqlite3",
            "workspace",
            "--installed-backup",
            "supported-backup.sqlite3",
            "--fingerprint",
            preview["fingerprint"].as_str().unwrap(),
        ],
    );
    assert_eq!(run("workspace", &lookup), empty);

    // A valid backup schema alone does not prove that its archive URLs passed import.
    let forged = temp.path().join("forged.sqlite3");
    fs::copy(temp.path().join("supported-backup.sqlite3"), &forged).unwrap();
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let mut db = SqliteConnection::connect_with(&SqliteConnectOptions::new().filename(forged))
            .await
            .unwrap();
        sqlx::query("UPDATE ra_supported_files SET patch_url = ? WHERE patch_url IS NOT NULL")
            .bind("https://example.invalid/private.zip?token=fixture")
            .execute(&mut db)
            .await
            .unwrap();
        db.close().await.unwrap();
    });
    fs::create_dir(temp.path().join("forged-restore")).unwrap();
    let preview = run(
        "workspace",
        &["preview-restore", "forged.sqlite3", "forged-restore"],
    );
    run(
        "workspace",
        &[
            "restore-workspace",
            "forged.sqlite3",
            "forged-restore",
            "--fingerprint",
            preview["fingerprint"].as_str().unwrap(),
        ],
    );
    let readback = run("forged-restore", &lookup);
    assert_eq!(
        readback["files"][0]["patch"],
        serde_json::json!({"state": "unqualified"})
    );
    assert!(!readback.to_string().contains("token=fixture"));
}

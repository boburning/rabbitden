use serde_json::{Value, json};
use std::{fs, process::Command};

#[test]
fn compares_current_cartridge_with_saved_preparation_without_a_workspace() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    fs::create_dir(dir.join("games")).unwrap();
    let mut image = vec![0_u8; 16 + 16_384];
    image[..5].copy_from_slice(b"NES\x1a\x01");
    fs::write(dir.join("games/game.nes"), &image).unwrap();
    let ra_hash = "ce338fe6899778aacfc28414f2d9498b";
    let listing = json!({
        "formatVersion": 1, "systemId": 7, "pageGameId": 100,
        "sourceUrl": "https://retroachievements.org/game/100/hashes",
        "title": "Synthetic fixture", "capturedAt": "2026-01-01T00:00:00Z",
        "listedHashCount": 1, "hashes": [{"md5": ra_hash, "labels": ["synthetic"]}]
    });
    fs::write(dir.join("listing.json"), listing.to_string()).unwrap();
    let run = |workspace, args: &[&str], expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(dir)
            .args(["--data-dir", workspace, "--json"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected), "{args:?} {output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    run("data", &["scan", "games"], 0);
    run("data", &["import-ra-capture", "listing.json"], 0);
    let inventory = run("data", &["library"], 0);
    let id = inventory["entries"][0]["id"].as_str().unwrap();
    let receipt = run(
        "data",
        &[
            "prepare-ra-copy",
            id,
            "--system-id",
            "7",
            "--page-game-id",
            "100",
            "--output",
            "prepared.nes",
        ],
        0,
    );
    let receipt_path = dir.join("receipt.json");
    fs::write(&receipt_path, receipt.to_string()).unwrap();
    fs::rename(dir.join("prepared.nes"), dir.join("moved.nes")).unwrap();
    let verify = |candidate, code| {
        run(
            "unused",
            &["verify-prepared-copy", "receipt.json", candidate],
            code,
        )
    };
    let verified = verify("moved.nes", 0);
    assert_eq!(verified["state"], "verified");
    assert_eq!(verified["raHash"], ra_hash);
    assert_eq!(verified["expectedSha256"], receipt["copy"]["outputSha256"]);
    for field in ["readerVersion", "validatorVersion"] {
        assert!(!receipt["copy"][field].as_str().unwrap().is_empty());
    }
    assert_eq!(verify("prepared.nes", 1)["state"], "output_missing");
    assert_eq!(verify("missing/file.nes", 1)["state"], "output_missing");
    #[cfg(unix)]
    for directory_path in ["moved.nes/", "moved.nes/."] {
        assert_eq!(verify(directory_path, 1)["state"], "output_changed");
    }
    let mut changed = image.clone();
    changed[16] ^= 1;
    fs::write(dir.join("moved.nes"), &changed).unwrap();
    assert_eq!(verify("moved.nes", 1)["state"], "output_changed");
    assert_eq!(fs::read(dir.join("moved.nes")).unwrap(), changed);
    fs::write(dir.join("moved.nes"), &image).unwrap();

    let mut wrong_hash = receipt.clone();
    wrong_hash["copy"]["raHash"] = json!("00112233445566778899aabbccddeeff");
    fs::write(&receipt_path, wrong_hash.to_string()).unwrap();
    assert_eq!(verify("moved.nes", 1)["state"], "identity_mismatch");
    let mut old_engine = receipt.clone();
    old_engine["copy"]["engineVersion"] = json!("another engine");
    fs::write(&receipt_path, old_engine.to_string()).unwrap();
    assert_eq!(verify("moved.nes", 1)["state"], "engine_changed");
    for field in ["readerVersion", "validatorVersion"] {
        let mut stale = receipt.clone();
        stale["copy"][field] = json!("outdated");
        fs::write(&receipt_path, stale.to_string()).unwrap();
        assert_eq!(verify("moved.nes", 1)["state"], "reader_changed");
    }
    for field in ["readerVersion", "validatorVersion"] {
        let mut unversioned = receipt.clone();
        unversioned["copy"].as_object_mut().unwrap().remove(field);
        fs::write(&receipt_path, unversioned.to_string()).unwrap();
        assert_eq!(
            verify("moved.nes", 1)["error"]["code"],
            "invalid_stored_data"
        );
        assert_eq!(fs::read(dir.join("moved.nes")).unwrap(), image);
    }
    let mut too_large = receipt;
    let limit = rabbitden_core::ArchiveReadLimits::default().decoded_bytes;
    too_large["copy"]["outputBytes"] = json!(limit + 1);
    fs::write(&receipt_path, too_large.to_string()).unwrap();
    let over_budget = verify("moved.nes", 1);
    assert_eq!(over_budget["state"], "unsupported_cartridge");
    assert_eq!(over_budget["reason"]["state"], "archive_rejected");
    assert_eq!(
        over_budget["reason"]["reason"],
        json!({"kind": "resourceLimit", "resource": "decodedBytes", "limit": limit.to_string()})
    );
    assert_eq!(fs::read(dir.join("games/game.nes")).unwrap(), image);
    assert!(!dir.join("unused").exists());
}

use serde_json::Value;
use std::{fs, process::Command};

#[test]
fn inspects_every_pbp_disc_header_and_refuses_changed_or_incomplete_copies() {
    let temp = tempfile::tempdir().unwrap();
    let games = temp.path().join("games");
    fs::create_dir(&games).unwrap();
    let psar = 0x1000;
    let signature = b"PSISOIMG0000";
    let mut bytes = vec![0; 0x4000];
    bytes[..4].copy_from_slice(b"\0PBP");
    for offset in bytes[8..36].as_chunks_mut::<4>().0 {
        *offset = 40_u32.to_le_bytes();
    }
    bytes[36..40].copy_from_slice(&(psar as u32).to_le_bytes());
    bytes[psar..][..16].copy_from_slice(b"PSTITLEIMG000000");
    bytes[psar + 0x200..][..4].copy_from_slice(&0x1000_u32.to_le_bytes());
    bytes[psar + 0x204..][..4].copy_from_slice(&0x2000_u32.to_le_bytes());
    for offset in [0x2000, 0x3000] {
        bytes[offset..][..12].copy_from_slice(signature);
        let toc = offset + 0x800;
        bytes[toc + 2] = 0xa0;
        bytes[toc + 7] = 1;
        bytes[toc + 12] = 0xa1;
        bytes[toc + 17] = 1;
        bytes[toc + 22] = 0xa2;
        bytes[toc + 32] = 1;
    }
    let source = games.join("collection.pbp");
    fs::write(&source, &bytes).unwrap();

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
    let saved = run(&["library"], 0);
    let entry = &saved["entries"][0];
    let id = entry["id"].as_str().unwrap();
    let command = ["inspect-disc-pbp", id];
    let reviewed = run(&command, 0);
    assert_eq!(reviewed["sha256"], entry["sha256"]);
    assert_eq!(reviewed["storedBytes"], bytes.len());
    assert_eq!(reviewed["dataPsarOffset"], psar);
    assert_eq!(
        reviewed["discHeaderOffsets"],
        serde_json::json!([0x2000, 0x3000])
    );
    assert_eq!(run(&["library"], 0), saved);
    assert_eq!(fs::read(&source).unwrap(), bytes);

    bytes[0x3000] = b'X';
    fs::write(&source, &bytes).unwrap();
    assert_eq!(run(&command, 1)["error"]["code"], "library_changed");
    run(&["scan", "games"], 0);
    assert_eq!(
        run(&command, 1)["error"]["code"],
        "invalid_emulator_content"
    );
    assert_eq!(fs::read(&source).unwrap(), bytes);

    bytes[0x3000..][..12].copy_from_slice(signature);
    bytes[0x3811] = 2;
    bytes.truncate(0x3828);
    fs::write(&source, &bytes).unwrap();
    run(&["scan", "games"], 0);
    assert_eq!(
        run(&command, 1)["error"]["code"],
        "invalid_emulator_content"
    );
    assert_eq!(fs::read(&source).unwrap(), bytes);
}

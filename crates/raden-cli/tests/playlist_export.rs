use serde_json::Value;
use std::{fs, process::Command};
use tempfile::TempDir;

#[test]
fn exports_verified_disc_order_without_clobbering_files_or_updating_inventory() {
    let work = TempDir::new().unwrap();
    let root = work.path().join("games");
    let other_root = work.path().join("other");
    let game = root.join("Game");
    fs::create_dir_all(game.join("Disc one")).unwrap();
    fs::create_dir(&other_root).unwrap();
    let first = game.join("# first.chd");
    let second = game.join("Disc one/Second.toc");
    let save = game.join("original.srm");
    let occupied = game.join("occupied.m3u");
    fs::write(&first, b"first file").unwrap();
    fs::write(&second, b"CD_ROM\nTRACK MODE1\nDATAFILE \"Track.bin\"\n").unwrap();
    fs::write(game.join("Disc one/Track.bin"), b"second track").unwrap();
    fs::write(&save, b"existing save").unwrap();
    fs::write(&occupied, b"existing playlist").unwrap();
    fs::write(other_root.join("Outside.chd"), b"other disc").unwrap();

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
    run(&["scan", "other"], 0);
    let before = run(&["library"], 0);
    fn id(inventory: &Value, name: &str) -> String {
        inventory["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["fileName"] == name)
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned()
    }
    let first_id = id(&before, "# first.chd");
    let second_id = id(&before, "Second.toc");
    let outside_id = id(&before, "Outside.chd");
    let output = "games/Game/ordered.m3u";
    let args = [
        "export-disc-playlist",
        output,
        &second_id,
        &first_id,
        &second_id,
    ];
    let receipt = run(&args, 0);
    assert_eq!(receipt["members"][0]["copyId"], second_id);
    assert_eq!(receipt["members"][1]["copyId"], first_id);
    assert_eq!(receipt["members"][2], receipt["members"][0]);
    let playlist = b"#EXTM3U\n./Disc one/Second.toc\n./# first.chd\n./Disc one/Second.toc\n";
    assert_eq!(fs::read(work.path().join(output)).unwrap(), playlist);
    run(&args, 1);
    assert_eq!(fs::read(work.path().join(output)).unwrap(), playlist);
    run(
        &["export-disc-playlist", "games/Game/occupied.m3u", &first_id],
        1,
    );
    assert_eq!(fs::read(&occupied).unwrap(), b"existing playlist");

    for (path, member) in [
        ("games/Game/cross-root.m3u", outside_id.as_str()),
        ("games/Game/Disc one/sibling.m3u", first_id.as_str()),
    ] {
        run(&["export-disc-playlist", path, &second_id, member], 1);
        assert!(!work.path().join(path).exists());
    }
    assert_eq!(run(&["library"], 0), before);
    assert_eq!(fs::read(&save).unwrap(), b"existing save");

    run(&["scan", "games"], 0);
    let playlist_id = id(&run(&["library"], 0), "ordered.m3u");
    let review = run(
        &["inspect-disc-playlist", &playlist_id, "--verify-members"],
        0,
    );
    assert_eq!(review["sha256"], receipt["sha256"]);
    for (entry, source) in review["members"]
        .as_array()
        .unwrap()
        .iter()
        .zip(receipt["members"].as_array().unwrap())
    {
        assert_eq!(entry["reference"]["copyId"], source["copyId"]);
        assert_eq!(entry["reference"]["sha256"], source["sha256"]);
        assert_eq!(entry["verification"], "verified");
    }

    fs::write(&first, b"First file").unwrap();
    let failed = "games/Game/changed.m3u";
    run(&["export-disc-playlist", failed, &second_id, &first_id], 1);
    assert!(!work.path().join(failed).exists());
    assert_eq!(fs::read(work.path().join(output)).unwrap(), playlist);
    assert_eq!(fs::read(&save).unwrap(), b"existing save");
}

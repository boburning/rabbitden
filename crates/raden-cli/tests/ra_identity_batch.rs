use serde_json::{Value, json};
use std::{fs, process::Command};
use tempfile::TempDir;

#[test]
fn reviews_the_same_saved_cohort_after_a_catalog_changes() {
    let temp = TempDir::new().unwrap();
    let games = temp.path().join("games");
    fs::create_dir(&games).unwrap();
    let mut image = vec![0; 16 + 16_384];
    image[..4].copy_from_slice(b"NES\x1a");
    image[4] = 1;
    let fixtures: Vec<_> = ["first.nes", "second.nes", "unchecked.nes"]
        .into_iter()
        .enumerate()
        .map(|(index, name)| {
            image[16] = index as u8;
            fs::write(games.join(name), &image).unwrap();
            (name, image.clone())
        })
        .collect();
    let command = |arguments: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args(["--data-dir", "workspace", "--json"])
            .args(arguments)
            .output()
            .unwrap()
    };
    let run = |arguments: &[&str]| {
        let output = command(arguments);
        assert!(output.status.success(), "{arguments:?} {output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    fs::write(games.join("missing.nes"), &image).unwrap();
    run(&["scan", "games"]);
    let overview = run(&["library-overview"]);
    let root = overview["roots"][0]["root"]["id"].as_str().unwrap();
    fs::remove_file(games.join("missing.nes")).unwrap();
    run(&["refresh-root", root]);
    fs::create_dir(temp.path().join("other-folder")).unwrap();
    fs::write(temp.path().join("other-folder/first.nes"), &image).unwrap();
    run(&["scan", "other-folder"]);
    let before = run(&["library"]);
    let copy_id = |name| {
        before["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|copy| copy["rootId"] == root && copy["fileName"] == name)
            .unwrap()["id"]
            .as_str()
            .unwrap()
    };
    let first = copy_id("first.nes");
    let second = copy_id("second.nes");
    let unchecked = copy_id("unchecked.nes");
    let missing = "00000000000000000000000000000000";
    let identify = |copy| {
        let identified = run(&["identify-ra-copy", copy, "--system-id", "7"]);
        identified["identity"]["observation"]["raHash"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let first_hash = identify(first);
    let second_hash = identify(second);
    assert_ne!(first_hash, second_hash);
    let import = |hash, captured_at| {
        let capture = json!({
            "formatVersion": 1, "systemId": 7, "pageGameId": 42,
            "sourceUrl": "https://retroachievements.org/game/42/hashes",
            "title": "Synthetic listing", "capturedAt": captured_at,
            "listedHashCount": 1, "hashes": [{"md5": hash, "labels": []}]
        });
        fs::write(
            temp.path().join("listing.json"),
            serde_json::to_vec(&capture).unwrap(),
        )
        .unwrap();
        run(&["import-ra-capture", "listing.json"])
    };
    let review = || {
        run(&[
            "ra-identity-batch",
            "--system-id",
            "7",
            second,
            unchecked,
            first,
            missing,
        ])
    };
    let folder_page = |cursor: Option<&str>| {
        let mut arguments = vec![
            "ra-identity-folder",
            root,
            "--system-id",
            "7",
            "--page-size",
            "2",
        ];
        if let Some(cursor) = cursor {
            arguments.extend(["--cursor", cursor]);
        }
        run(&arguments)
    };
    let failure = |arguments: &[&str], code: &str| {
        let output = command(arguments);
        assert!(!output.status.success(), "{arguments:?}");
        let payload: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(payload["error"]["code"], code, "{arguments:?}");
    };
    import(&first_hash, "2026-01-01T00:00:00Z");
    let initial = review();
    assert_eq!(initial.as_array().unwrap().len(), 4);
    assert_eq!(initial[0]["state"], "unknown");
    assert_eq!(initial[1]["state"], "unobserved");
    assert_eq!(initial[2]["state"], "listed_compatible");
    assert_eq!(initial[3]["state"], "copy_unavailable");
    let first_page = folder_page(None);
    assert_eq!(first_page["rootId"], root);
    assert_eq!(first_page["systemId"], 7);
    assert_eq!(first_page["entries"].as_array().unwrap().len(), 2);
    assert_eq!(first_page["entries"][0]["relativePath"], "first.nes");
    assert_eq!(first_page["entries"][0]["availability"], "present");
    assert_eq!(first_page["entries"][0]["identity"], initial[2]);
    assert_eq!(first_page["entries"][1]["relativePath"], "missing.nes");
    assert_eq!(first_page["entries"][1]["availability"], "missing");
    assert_eq!(
        first_page["entries"][1]["identity"]["copyId"],
        copy_id("missing.nes")
    );
    assert_eq!(
        first_page["entries"][1]["identity"]["state"],
        "copy_unavailable"
    );

    let cursor = first_page["nextCursor"].as_str().unwrap();
    let second_page = folder_page(Some(cursor));
    assert_eq!(second_page["revision"], first_page["revision"]);
    assert_eq!(second_page["entries"].as_array().unwrap().len(), 2);
    assert_eq!(second_page["entries"][0]["relativePath"], "second.nes");
    assert_eq!(second_page["entries"][0]["identity"], initial[0]);
    assert_eq!(second_page["entries"][1]["relativePath"], "unchecked.nes");
    assert_eq!(second_page["entries"][1]["identity"], initial[1]);
    assert!(second_page["nextCursor"].is_null());
    failure(
        &[
            "ra-identity-folder",
            root,
            "--system-id",
            "4",
            "--cursor",
            cursor,
        ],
        "invalid_library_page",
    );

    let offline = temp.path().join("offline");
    let adjacent_save = b"saved player data";
    fs::write(games.join("first.sav"), adjacent_save).unwrap();
    fs::rename(&games, &offline).unwrap();
    let capture = import(&second_hash, "2026-01-02T00:00:00Z");
    let updated = review();
    assert_eq!(updated.as_array().unwrap().len(), 4);
    assert_eq!(updated[0]["state"], "listed_compatible");
    assert_eq!(
        updated[0]["listing"]["captureSha256"],
        capture["captureSha256"]
    );
    assert_eq!(updated[1], initial[1]);
    assert_eq!(updated[2]["state"], "unknown");
    assert_eq!(updated[3], initial[3]);
    let revised_first = folder_page(None);
    let revised_second = folder_page(revised_first["nextCursor"].as_str());
    assert_ne!(revised_first["revision"], first_page["revision"]);
    assert_eq!(revised_second["revision"], revised_first["revision"]);
    failure(
        &[
            "ra-identity-folder",
            root,
            "--system-id",
            "7",
            "--cursor",
            cursor,
        ],
        "library_changed",
    );
    assert_eq!(revised_first["entries"][0]["identity"], updated[2]);
    assert_eq!(revised_first["entries"][1], first_page["entries"][1]);
    assert_eq!(revised_second["entries"][0]["identity"], updated[0]);
    assert_eq!(revised_second["entries"][1], second_page["entries"][1]);
    for (index, id) in [second, unchecked, first, missing].into_iter().enumerate() {
        assert_eq!(updated[index]["copyId"], id);
        assert_eq!(updated[index]["observation"], initial[index]["observation"]);
        assert_eq!(
            updated[index],
            run(&["ra-identity", id, "--system-id", "7"])
        );
    }
    assert_eq!(run(&["library"]), before);
    for (name, original) in fixtures {
        assert_eq!(fs::read(offline.join(name)).unwrap(), original);
    }
    assert_eq!(fs::read(offline.join("first.sav")).unwrap(), adjacent_save);
    fs::rename(offline, games).unwrap();
    run(&["refresh-root", root]);
    failure(
        &[
            "ra-identity-folder",
            root,
            "--system-id",
            "7",
            "--cursor",
            revised_first["nextCursor"].as_str().unwrap(),
        ],
        "library_changed",
    );
    failure(
        &["ra-identity-folder", "unknown-folder", "--system-id", "7"],
        "root_not_found",
    );
    failure(
        &[
            "ra-identity-folder",
            root,
            "--system-id",
            "7",
            "--page-size",
            "51",
        ],
        "invalid_library_page",
    );
    let mut excessive = vec!["ra-identity-batch", "--system-id", "7"];
    excessive.extend([first; 51]);
    assert!(!command(&excessive).status.success());
}

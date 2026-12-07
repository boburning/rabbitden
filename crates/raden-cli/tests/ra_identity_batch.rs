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
    let import_page = |system_id, game_id, hash, captured_at| {
        let capture = json!({
            "formatVersion": 1, "systemId": system_id, "pageGameId": game_id,
            "sourceUrl": format!("https://retroachievements.org/game/{game_id}/hashes"),
            "title": format!("Synthetic listing {game_id}"), "capturedAt": captured_at,
            "listedHashCount": 1, "hashes": [{"md5": hash, "labels": ["fixture"]}]
        });
        fs::write(
            temp.path().join("listing.json"),
            serde_json::to_vec(&capture).unwrap(),
        )
        .unwrap();
        run(&["import-ra-capture", "listing.json"])
    };
    let import = |hash, captured_at| import_page(7, 42, hash, captured_at);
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
    let first_conflict = import_page(7, 17, &second_hash, "2026-01-03T00:00:00Z");
    import_page(7, 104, &second_hash, "2026-01-03T00:00:00Z");
    import_page(4, 77, &second_hash, "2026-01-03T00:00:00Z");
    assert_eq!(
        run(&["ra-identity", second, "--system-id", "7"])["state"],
        "multiple_listings"
    );
    let args = [
        "ra-listing-matches",
        &second_hash,
        "--system-id",
        "7",
        "--page-size",
        "2",
    ];
    let revision = run(&["library-overview"])["revision"].clone();
    let page = run(&args);
    assert_eq!(page["revision"], revision);
    assert_eq!(page["listings"][0]["pageGameId"], 17);
    assert_eq!(page["listings"][0]["title"], "Synthetic listing 17");
    assert_eq!(
        page["listings"][0]["sourceUrl"],
        "https://retroachievements.org/game/17/hashes"
    );
    assert_eq!(
        page["listings"][0]["captureSha256"],
        first_conflict["captureSha256"]
    );
    assert_eq!(page["listings"][0]["labels"], json!(["fixture"]));
    assert_eq!(page["listings"][1]["pageGameId"], 42);
    let match_cursor = page["nextCursor"].as_str().unwrap();
    let next = [&args[..], &["--cursor", match_cursor]].concat();
    let following = run(&next);
    assert_eq!(following["listings"].as_array().unwrap().len(), 1);
    assert_eq!(following["listings"][0]["pageGameId"], 104);
    assert!(following["nextCursor"].is_null());
    assert_eq!(
        run(&["ra-listing-matches", &second_hash, "--system-id", "4"])["listings"][0]["pageGameId"],
        77
    );
    failure(
        &[
            "ra-listing-matches",
            &second_hash,
            "--system-id",
            "4",
            "--cursor",
            match_cursor,
        ],
        "invalid_library_page",
    );
    let output = temp.path().join("games/prepared.nes");
    let prepare = [
        "prepare-ra-copy",
        second,
        "--system-id",
        "7",
        "--page-game-id",
        "42",
        "--output",
        output.to_str().unwrap(),
    ];
    let refused = command(&prepare);
    assert_eq!(refused.status.code(), Some(1));
    let refused: Value = serde_json::from_slice(&refused.stdout).unwrap();
    assert_eq!(refused["state"], "listing_unverified");
    assert!(!output.exists());
    assert_eq!(run(&["library-overview"])["revision"], revision);

    let different_hash = "0".repeat(32);
    import_page(7, 17, &different_hash, "2026-01-04T00:00:00Z");
    import_page(7, 104, &different_hash, "2026-01-04T00:00:00Z");
    failure(&next, "library_changed");
    let unique = run(&args);
    assert_eq!(unique["listings"].as_array().unwrap().len(), 1);
    assert_eq!(unique["listings"][0]["pageGameId"], 42);
    assert_eq!(
        run(&["ra-identity", second, "--system-id", "7"])["state"],
        "listed_compatible"
    );
    assert_eq!(run(&prepare)["state"], "prepared");
    assert!(output.is_file());

    let mut excessive = vec!["ra-identity-batch", "--system-id", "7"];
    excessive.extend([first; 51]);
    assert!(!command(&excessive).status.success());
}

#[test]
fn pages_the_exact_saved_raw_matches_behind_a_hash_review() {
    let temp = TempDir::new().unwrap();
    let games = temp.path().join("games");
    fs::create_dir(&games).unwrap();
    let mut image = vec![0; 16 + 16_384];
    image[..5].copy_from_slice(b"NES\x1a\x01");
    for name in [
        "first.nes",
        "second.nes",
        "changed.nes",
        "missing.nes",
        "unchecked.nes",
    ] {
        fs::write(games.join(name), &image).unwrap();
    }
    let run = |workspace: &str, args: &[&str], code| {
        let result = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args(["--data-dir", workspace, "--json"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(code), "{args:?} {result:?}");
        serde_json::from_slice::<Value>(&result.stdout).unwrap()
    };
    run("workspace", &["scan", "games"], 0);
    let library = run("workspace", &["library"], 0);
    let copy = |name| {
        library["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|copy| copy["fileName"] == name)
            .unwrap()["id"]
            .as_str()
            .unwrap()
    };
    let mut hash = String::new();
    for name in ["first.nes", "second.nes", "changed.nes", "missing.nes"] {
        let checked = run(
            "workspace",
            &["identify-ra-copy", copy(name), "--system-id", "7"],
            0,
        );
        hash = checked["identity"]["observation"]["raHash"]
            .as_str()
            .unwrap()
            .to_owned();
    }
    let mut changed = image.clone();
    changed[16] = 9;
    fs::write(games.join("changed.nes"), &changed).unwrap();
    fs::remove_file(games.join("missing.nes")).unwrap();
    run("workspace", &["scan", "games"], 0);
    let before = run("workspace", &["library-overview"], 0);
    let args = [
        "ra-raw-copy-matches",
        &hash,
        "--system-id",
        "7",
        "--page-size",
        "1",
    ];
    run("absent", &args, 1);
    assert!(!temp.path().join("absent").exists());

    let first = run("workspace", &args, 0);
    assert_eq!(first["raHash"], hash);
    assert_eq!(first["revision"], before["revision"]);
    assert_eq!(first["entries"].as_array().unwrap().len(), 1);
    let cursor = first["nextCursor"].as_str().unwrap();
    let second = run("workspace", &[&args[..], &["--cursor", cursor]].concat(), 0);
    assert!(second["nextCursor"].is_null());
    assert_eq!(second["entries"].as_array().unwrap().len(), 1);
    let mut ids = [copy("first.nes"), copy("second.nes")];
    ids.sort_unstable();
    assert_eq!(first["entries"][0]["copyId"], ids[0]);
    assert_eq!(second["entries"][0]["copyId"], ids[1]);

    let wrong = run(
        "workspace",
        &[
            "ra-raw-copy-matches",
            &"0".repeat(32),
            "--system-id",
            "7",
            "--cursor",
            cursor,
        ],
        1,
    );
    assert_eq!(wrong["error"]["code"], "invalid_library_page");
    assert_eq!(
        run("workspace", &["library-overview"], 0)["revision"],
        before["revision"]
    );

    let page_url = "https://retroachievements.org/game/212/hashes";
    let page = json!({
        "component": "game/[game]/hashes",
        "url": "/game/212/hashes",
        "props": {
            "game": {"id": 212, "title": "Synthetic cartridge", "system": {"id": 7}},
            "hashes": [{"md5": hash, "labels": []}]
        }
    });
    fs::write(
        temp.path().join("hashes.html"),
        format!(
            r#"<!doctype html><html><head>
<link rel="canonical" href="{page_url}">
<meta name="description" content="View the 1 supported game hash registered for Synthetic cartridge achievements.">
</head><body><script type="application/json" data-page="app">{page}</script></body></html>"#
        ),
    )
    .unwrap();
    let review = run(
        "workspace",
        &[
            "review-ra-hash-page",
            "hashes.html",
            "--captured-at",
            "2026-01-01T00:00:00Z",
        ],
        0,
    );
    assert_eq!(review["rawCopyMatches"]["countsByHash"][&hash], 2);
    run(
        "workspace",
        &[
            "import-ra-hash-page",
            "hashes.html",
            "--captured-at",
            "2026-01-01T00:00:00Z",
        ],
        0,
    );
    let stale = run("workspace", &[&args[..], &["--cursor", cursor]].concat(), 1);
    assert_eq!(stale["error"]["code"], "library_changed");
    assert_eq!(fs::read(games.join("first.nes")).unwrap(), image);
    assert_eq!(fs::read(games.join("changed.nes")).unwrap(), changed);
}

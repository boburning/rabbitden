use rabbitden_core::{
    Error, Library, LibraryLocation, RaLibraryShelfGameMove, RaLibraryShelfMoveDirection,
    RaLibraryShelfNoteSave, RaLibraryShelfRename,
};
use serde_json::{Value, json};
use std::{fs, num::NonZeroU32, process::Command};
use tempfile::TempDir;

fn raden_json(
    temp: &TempDir,
    args: &[&str],
    expected: i32,
) -> Result<Value, Box<dyn std::error::Error>> {
    raden_json_at(temp, "isolated workspace", args, expected)
}

fn raden_json_at(
    temp: &TempDir,
    data_dir: &str,
    args: &[&str],
    expected: i32,
) -> Result<Value, Box<dyn std::error::Error>> {
    let output = Command::new(env!("CARGO_BIN_EXE_raden"))
        .current_dir(temp.path())
        .args(["--data-dir", data_dir, "--json"])
        .args(args)
        .output()?;
    assert_eq!(output.status.code(), Some(expected), "{args:?} {output:?}");
    Ok(serde_json::from_slice(&output.stdout)?)
}

#[tokio::test]
async fn adopts_a_reviewed_revision_without_overwriting_personal_shelf_edits() {
    let temp = TempDir::new().unwrap();
    let run = |args: &[&str], expected| raden_json(&temp, args, expected).unwrap();
    let shelf =
        |args: &[&str], expected| run(&[&["ra-library-shelf"][..], args].concat(), expected);
    let original = "https://retroachievements.org/user/Player/game-checklist?list=Start:81,82,83";
    let proposal =
        "https://retroachievements.org/user/Player/game-checklist?list=Next:84,82,86,85%7C85,999";
    let alternative = "https://retroachievements.org/user/Player/game-checklist?list=Other:81,84";
    let next = "https://retroachievements.org/user/Player/game-checklist?list=Later:86,85";
    let id = "33333333333333333333333333333333";
    let missing = shelf(
        &["adopt-revision", id, proposal, "--from", &"0".repeat(64)],
        1,
    );
    assert_eq!(missing["error"]["code"], "filesystem_error");
    assert!(!temp.path().join("isolated workspace").exists());
    for game_id in ["81", "82", "83", "84", "85", "86"] {
        write_game_fixture(&temp, "game.html", game_id.parse().unwrap(), "Saved game").unwrap();
        run(
            &[
                "ra-library-game",
                game_id,
                "save",
                "game.html",
                "--captured-at",
                "2026-01-01T00:00:00Z",
            ],
            0,
        );
    }
    let adopted = shelf(&["adopt-checklist", "Original shelf", original], 0);
    let id = adopted["shelf"]["shelfId"].as_str().unwrap();
    assert_eq!(adopted["revision"], 1);
    shelf(&["rename", id, "Personal shelf name"], 0);
    fs::write(temp.path().join("notes.txt"), "Private note").unwrap();
    shelf(&["notes", id, "set", "notes.txt"], 0);
    shelf(&["remove", id, "82"], 0);
    shelf(&["move", id, "83", "earlier"], 0);
    shelf(&["add", id, "84"], 0);
    let revision_one = shelf(&["checklist-source", id], 0);
    run(&["backup-workspace", "revision-one.sqlite3"], 0);

    let compared = shelf(&["compare-checklist", id, proposal], 0);
    assert_eq!(compared["pinnedRevision"], 1);
    let token = compared["pinnedRevisionToken"].as_str().unwrap();
    let location =
        LibraryLocation::Explicit(temp.path().join("isolated workspace/library.sqlite3"));
    let desktop_review = location
        .compare_active_ra_library_shelf_checklist(id, proposal)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(desktop_review.pinned_revision_token, token);
    shelf(&["archive", id], 0);
    assert!(matches!(
        location
            .compare_active_ra_library_shelf_checklist(id, proposal)
            .await,
        Err(Error::InvalidRaLibraryShelf(_))
    ));
    assert!(matches!(
        location
            .adopt_active_ra_game_checklist_revision(id, proposal, token)
            .await,
        Err(Error::InvalidRaLibraryShelf(_))
    ));
    assert_eq!(shelf(&["checklist-source", id], 0), revision_one);
    shelf(&["restore", id], 0);
    let revised = shelf(&["adopt-revision", id, proposal, "--from", token], 0);
    assert_eq!(revised["updated"], true);
    assert_eq!(revised["revision"], 2);
    assert_eq!(revised["addedGames"], 2);
    assert_eq!(revised["shelf"]["name"], "Personal shelf name");
    let plain = Command::new(env!("CARGO_BIN_EXE_raden"))
        .current_dir(temp.path())
        .args([
            "--data-dir",
            "isolated workspace",
            "ra-library-shelf",
            "checklist-source",
            id,
        ])
        .output()
        .unwrap();
    assert!(plain.status.success(), "{plain:?}");
    let plain = String::from_utf8(plain.stdout).unwrap();
    assert!(plain.contains("Game 82 (ineligible for checklist adoption)"));
    assert_eq!(
        revised["contents"]["groups"][0]["entries"][1]["initialShelfGameId"],
        Value::Null
    );
    assert_eq!(
        revised["contents"]["groups"][1]["entries"][1]["initialShelfGameId"],
        Value::Null
    );
    assert_eq!(shelf(&["notes", id], 0), json!({"notes":"Private note"}));
    let games = shelf(&["show", id], 0);
    let ids: Vec<_> = games["games"]
        .as_array()
        .unwrap()
        .iter()
        .map(|game| game["gameId"].as_u64().unwrap())
        .collect();
    assert_eq!(ids, [83, 81, 84, 86, 85]);
    assert_eq!(
        shelf(&["checklist-source", id, "--revision", "1"], 0),
        revision_one
    );
    assert!(shelf(&["checklist-source", id, "--revision", "3"], 0).is_null());
    let current = shelf(&["checklist-source", id], 0);
    assert_eq!(current["sourceUrl"], proposal);
    assert_eq!(current["revision"], 2);
    assert_eq!(
        shelf(&["adopt-checklist", "Original shelf", original], 0),
        revision_one
    );
    assert!(
        !location
            .adopt_active_ra_game_checklist_revision(id, proposal, token)
            .await
            .unwrap()
            .updated
    );
    assert!(matches!(
        location
            .adopt_active_ra_game_checklist_revision(id, alternative, token)
            .await,
        Err(Error::InvalidRaLibraryShelf(_))
    ));
    let retry = shelf(&["adopt-revision", id, proposal, "--from", token], 0);
    assert_eq!(retry["updated"], false);
    assert_eq!(retry["addedGames"], 0);
    let stale = shelf(&["adopt-revision", id, next, "--from", token], 1);
    assert_eq!(stale["error"]["code"], "invalid_ra_library_shelf");
    assert_eq!(shelf(&["show", id], 0), games);
    let compared = shelf(&["compare-checklist", id, next], 0);
    assert_eq!(compared["pinnedRevision"], 2);
    let revision_two_token = compared["pinnedRevisionToken"].as_str().unwrap();
    assert_ne!(revision_two_token, token);
    run(&["backup-workspace", "revision-two.sqlite3"], 0);

    let restore = |archive: &str, destination: &str| {
        fs::create_dir(temp.path().join(destination)).unwrap();
        let preview = run(&["preview-restore", archive, destination], 0);
        run(
            &[
                "restore-workspace",
                archive,
                destination,
                "--fingerprint",
                preview["fingerprint"].as_str().unwrap(),
            ],
            0,
        );
    };
    restore("revision-two.sqlite3", "restored");
    let separate = |name: &str, args: &[&str], expected| {
        raden_json_at(
            &temp,
            name,
            &[&["ra-library-shelf"][..], args].concat(),
            expected,
        )
        .unwrap()
    };
    assert_eq!(separate("restored", &["checklist-source", id], 0), current);
    assert_eq!(
        separate("restored", &["checklist-source", id, "--revision", "1"], 0),
        revision_one
    );
    assert_eq!(separate("restored", &["show", id], 0), games);

    let replace = [
        "revision-one.sqlite3",
        "isolated workspace",
        "--preserved-backup",
        "revision-two.sqlite3",
    ];
    let preview = run(&[&["preview-replace"][..], &replace].concat(), 0);
    run(
        &[
            &["replace-workspace"][..],
            &replace,
            &["--fingerprint", preview["fingerprint"].as_str().unwrap()],
        ]
        .concat(),
        0,
    );
    assert_eq!(shelf(&["checklist-source", id], 0), revision_one);
    let undo = [
        "revision-two.sqlite3",
        "isolated workspace",
        "--installed-backup",
        "revision-one.sqlite3",
    ];
    let preview = run(&[&["preview-undo-replacement"][..], &undo].concat(), 0);
    run(
        &[
            &["undo-replacement"][..],
            &undo,
            &["--fingerprint", preview["fingerprint"].as_str().unwrap()],
        ]
        .concat(),
        0,
    );
    assert_eq!(shelf(&["checklist-source", id], 0), current);
    assert_eq!(shelf(&["show", id], 0), games);

    restore("revision-one.sqlite3", "divergent");
    let fork = separate(
        "divergent",
        &["adopt-revision", id, alternative, "--from", token],
        0,
    );
    assert_eq!(fork["revision"], 2);
    let stale_fork = separate(
        "divergent",
        &["adopt-revision", id, next, "--from", revision_two_token],
        1,
    );
    assert_eq!(stale_fork["error"]["code"], "invalid_ra_library_shelf");
    assert_eq!(
        separate("divergent", &["checklist-source", id], 0)["sourceUrl"],
        alternative
    );
}

fn write_game_fixture(temp: &TempDir, file: &str, id: u32, title: &str) -> std::io::Result<()> {
    write_system_game_fixture(temp, file, id, title, (4, "Game Boy"))
}

fn write_system_game_fixture(
    temp: &TempDir,
    file: &str,
    id: u32,
    title: &str,
    system: (u32, &str),
) -> std::io::Result<()> {
    let route = format!("/game/{id}");
    let page = json!({
        "component": "game/[game]", "url": route,
        "props": {
            "game": {
                "id": id, "title": title, "system": {"id": system.0, "name": system.1},
                "achievementsPublished": 0, "releases": []
            },
            "backingGame": {"id": id}, "initialView": "achievements",
            "isViewingPublishedAchievements": true, "selectableGameAchievementSets": []
        }
    });
    fs::write(
        temp.path().join(file),
        format!(
            r#"<html><head><link rel="canonical" href="https://retroachievements.org{route}"></head>
               <body><script data-page="app" type="application/json">{page}</script></body></html>"#
        ),
    )
}

#[test]
fn exports_saved_checklist_references_offline_with_private_notes_opt_in() {
    let temp = TempDir::new().unwrap();
    let shelf = |args: &[&str], expected| {
        raden_json(&temp, &[&["ra-library-shelf"][..], args].concat(), expected).unwrap()
    };
    let file = |name: &str| temp.path().join(name);
    let missing_id = "33333333333333333333333333333333";
    let missing = shelf(&["export-reading-reference", missing_id, "missing.html"], 1);
    assert_eq!(missing["error"]["code"], "filesystem_error");
    assert!(!file("isolated workspace").exists());
    assert!(!file("missing.html").exists());

    let first = "https://retroachievements.org/user/Player%3C%26/game-checklist?list=Private%20heading:81,82-19%7CSecond:81,83";
    let next = "https://retroachievements.org/user/Other/game-checklist?list=Next:33";
    let adopted = shelf(&["adopt-checklist", "Personal title", first], 0);
    let id = adopted["shelf"]["shelfId"].as_str().unwrap();
    let compared = shelf(&["compare-checklist", id, next], 0);
    let token = compared["pinnedRevisionToken"].as_str().unwrap();
    shelf(&["adopt-revision", id, next, "--from", token], 0);

    let note = "Private route & timing\n</pre><script>secret</script>";
    fs::write(file("notes.txt"), note).unwrap();
    shelf(&["notes", id, "set", "notes.txt"], 0);
    shelf(&["archive", id], 0);
    let before = fs::read(file("isolated workspace/library.sqlite3")).unwrap();

    let current = shelf(&["export-reading-reference", id, "current.html"], 0);
    assert_eq!(current["revision"], 2);
    assert_eq!(current["referenceCount"], 1);
    assert_eq!(current["includesPrivateNote"], false);
    assert!(
        fs::read_to_string(file("current.html"))
            .unwrap()
            .contains("<li>Game 33</li>")
    );

    let old_command = [
        "export-reading-reference",
        id,
        "older.html",
        "--revision",
        "1",
    ];
    let older = shelf(&old_command, 0);
    assert_eq!(older["revision"], 1);
    assert_eq!(older["referenceCount"], 4);
    assert_eq!(older["includesPrivateNote"], false);
    assert!(older["directorySyncError"].is_null());
    let html = fs::read_to_string(file("older.html")).unwrap();
    assert!(html.contains("Draft offline reference"));
    assert!(!html.contains(adopted["adoptedAt"].as_str().unwrap()));
    assert!(html.contains("Player&lt;&amp;</bdi>"));
    assert!(html.contains(
        "<li>Game 81</li>\n<li>Game 82 · Set 19</li>\n</ol>\n<h2>Group 2</h2><ol>\n<li>Game 81</li>\n<li>Game 83</li>"
    ));
    for private in [
        "Private heading",
        "Second",
        "Personal title",
        "Private route",
        id,
        first,
    ] {
        assert!(!html.contains(private), "{private}");
    }
    for remote in ["https://", "<script", "<link", "<img", "href=", "src="] {
        assert!(!html.contains(remote), "{remote}");
    }

    let with_note = shelf(
        &[
            "export-reading-reference",
            id,
            "personal.html",
            "--include-private-note",
        ],
        0,
    );
    assert_eq!(with_note["includesPrivateNote"], true);
    let personal = fs::read_to_string(file("personal.html")).unwrap();
    assert!(personal.contains(
        "<pre>Private route &amp; timing\n&lt;/pre&gt;&lt;script&gt;secret&lt;/script&gt;</pre>"
    ));
    assert!(!personal.contains("<script>"));
    assert!(!with_note.to_string().contains("Private route"));

    let collision = shelf(&old_command, 1);
    assert_eq!(collision["error"]["code"], "backup_destination_in_use");
    assert_eq!(fs::read_to_string(file("older.html")).unwrap(), html);
    let unknown = shelf(
        &[
            "export-reading-reference",
            id,
            "unknown.html",
            "--revision",
            "3",
        ],
        1,
    );
    assert_eq!(unknown["error"]["code"], "invalid_ra_library_shelf");
    assert!(!file("unknown.html").exists());

    #[cfg(unix)]
    {
        use std::{ffi::OsStr, os::unix::ffi::OsStrExt};

        let name = OsStr::from_bytes(b"private-\xff.html");
        let result = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args([
                "--data-dir",
                "isolated workspace",
                "--json",
                "ra-library-shelf",
                "export-reading-reference",
                id,
                "--include-private-note",
            ])
            .arg(name)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(1));
        let error: Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(error["error"]["code"], "unsupported_path");
        assert!(!temp.path().join(name).exists());
    }
    assert_eq!(
        fs::read(file("isolated workspace/library.sqlite3")).unwrap(),
        before
    );
}

#[tokio::test]
async fn archives_and_restores_the_same_adopted_shelf_with_scoped_paging() {
    let temp = TempDir::new().unwrap();
    let run = |args: &[&str], expected| raden_json(&temp, args, expected).unwrap();
    let shelf =
        |args: &[&str], expected| run(&[&["ra-library-shelf"][..], args].concat(), expected);
    let original = "https://retroachievements.org/user/Example/game-checklist?list=Pinned:81";
    write_game_fixture(&temp, "game.html", 81, "Saved game").unwrap();
    run(
        &[
            "ra-library-game",
            "81",
            "save",
            "game.html",
            "--captured-at",
            "2026-01-01T00:00:00Z",
        ],
        0,
    );
    let adopted = shelf(&["adopt-checklist", "Pinned shelf", original], 0);
    let id = adopted["shelf"]["shelfId"].as_str().unwrap();
    let second = shelf(&["create", "Other archived shelf"], 0);
    let second_id = second["shelfId"].as_str().unwrap();
    let active = shelf(&["create", "Active shelf"], 0);
    let before = shelf(&["show", id], 0);
    fs::write(temp.path().join("notes.txt"), "Private shelf note").unwrap();
    shelf(&["notes", id, "set", "notes.txt"], 0);

    assert_eq!(shelf(&["list", "--archived"], 0)["shelves"], json!([]));
    assert_eq!(shelf(&["archive", id], 0), json!({"updated":true}));
    assert_eq!(shelf(&["archive", id], 0), json!({"updated":false}));
    shelf(&["archive", second_id], 0);
    assert_eq!(shelf(&["list"], 0)["shelves"], json!([active]));
    let archived = shelf(&["list", "--archived"], 0);
    assert_eq!(archived["shelves"].as_array().unwrap().len(), 2);
    let first = shelf(&["list", "--archived", "--limit", "1"], 0);
    assert_eq!(first["shelves"], json!([archived["shelves"][0]]));
    let after = first["nextAfterShelfId"].as_str().unwrap();
    let last = shelf(&["list", "--archived", "--limit", "1", "--after", after], 0);
    assert_eq!(last["shelves"], json!([archived["shelves"][1]]));
    assert!(last["nextAfterShelfId"].is_null());
    assert_eq!(shelf(&["show", id], 0), before);
    assert_eq!(
        shelf(&["notes", id], 0),
        json!({"notes":"Private shelf note"})
    );
    assert_eq!(shelf(&["checklist-source", id], 0), adopted);

    write_game_fixture(&temp, "second.html", 82, "Another saved game").unwrap();
    run(
        &[
            "ra-library-game",
            "82",
            "save",
            "second.html",
            "--captured-at",
            "2026-01-01T00:00:00Z",
        ],
        0,
    );
    let library = Library::open(temp.path().join("isolated workspace/library.sqlite3"))
        .await
        .unwrap();
    let another_game = NonZeroU32::new(82).unwrap();
    assert!(matches!(
        library
            .add_ra_library_game_to_active_shelf(id, another_game)
            .await,
        Err(Error::InvalidRaLibraryShelf(
            "This shelf could not be found in the selected workspace"
        ))
    ));
    assert_eq!(shelf(&["show", id], 0), before);

    assert_eq!(shelf(&["restore", id], 0), json!({"updated":true}));
    assert_eq!(shelf(&["restore", id], 0), json!({"updated":false}));
    assert_eq!(shelf(&["show", id], 0), before);
    assert_eq!(
        shelf(&["list", "--archived"], 0)["shelves"],
        json!([second])
    );
    assert!(
        shelf(&["list"], 0)["shelves"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["shelfId"] == id)
    );
    assert_eq!(
        shelf(&["restore", "33333333333333333333333333333333"], 1)["error"]["code"],
        "invalid_ra_library_shelf"
    );

    assert!(
        library
            .add_ra_library_game_to_active_shelf(id, another_game)
            .await
            .unwrap()
    );
    assert!(
        !library
            .add_ra_library_game_to_active_shelf(id, another_game)
            .await
            .unwrap()
    );
    run(&["ra-library-game", "82", "remove"], 0);
    assert!(matches!(
        library
            .add_ra_library_game_to_active_shelf(id, another_game)
            .await,
        Err(Error::InvalidRaLibraryShelf(
            "Save this game to Library before adding it to a shelf"
        ))
    ));
    let updated = shelf(&["show", id], 0);
    assert_eq!(updated["games"].as_array().unwrap().len(), 2);
    assert_eq!(updated["games"][0], before["games"][0]);
    assert_eq!(updated["games"][1]["gameId"], 82);
    assert_eq!(updated["games"][1]["inLibrary"], false);
    assert_eq!(shelf(&["checklist-source", id], 0), adopted);
    assert_eq!(
        shelf(&["notes", id], 0),
        json!({"notes":"Private shelf note"})
    );
}

#[test]
fn previews_active_library_members_in_one_system_before_paging() {
    let temp = TempDir::new().unwrap();
    let run = |args: &[&str], expected| raden_json(&temp, args, expected).unwrap();
    let preview = |args: &[&str]| {
        run(
            &[&["ra-library-games", "--system-id", "4"][..], args].concat(),
            0,
        )
    };
    assert_eq!(
        run(&["ra-library-games", "--system-id", "4"], 1)["error"]["code"],
        "filesystem_error"
    );
    assert!(!temp.path().join("isolated workspace").exists());

    for (id, title, system) in [
        (80, "Fixture 100%_finish", (7, "NES/Famicom")),
        (81, "Fixture 100%_finish", (4, "Game Boy")),
        (82, "Fixture second", (4, "Game Boy")),
        (83, "Other title", (4, "Game Boy")),
    ] {
        write_system_game_fixture(&temp, "game.html", id, title, system).unwrap();
        run(
            &[
                "ra-library-game",
                &id.to_string(),
                "save",
                "game.html",
                "--captured-at",
                "2026-01-01T00:00:00Z",
            ],
            0,
        );
    }
    let removed = run(&["ra-library-game", "81", "remove"], 0);
    let database = temp.path().join("isolated workspace/library.sqlite3");
    let before = fs::read(&database).unwrap();
    assert_eq!(preview(&["--query", "%_"])["games"], json!([]));
    assert_eq!(preview(&["--query", "80"])["games"], json!([]));
    let first_active = preview(&["--query", "fixture", "--limit", "1"]);
    assert_eq!(first_active["games"][0]["gameId"], 82);
    assert!(first_active["nextAfterGameId"].is_null());
    assert_eq!(fs::read(&database).unwrap(), before);

    run(
        &[
            "ra-library-game",
            "81",
            "undo",
            removed["removalId"].as_str().unwrap(),
        ],
        0,
    );
    let first = preview(&["--query", "  FiXtUrE  ", "--limit", "1"]);
    assert_eq!(first["games"][0]["gameId"], 81);
    assert_eq!(first["nextAfterGameId"], 81);
    let next = preview(&["--query", "fixture", "--limit", "1", "--after", "81"]);
    assert_eq!(next["games"][0]["gameId"], 82);
    assert!(next["nextAfterGameId"].is_null());
    assert_eq!(preview(&["--query", "%_"])["games"], first["games"]);
    assert_eq!(preview(&["--query", "83"])["games"][0]["gameId"], 83);
}

#[test]
fn saves_smart_shelf_rules_with_scoped_paging_and_revision_checks() {
    let temp = TempDir::new().unwrap();
    let run = |args: &[&str], expected| raden_json(&temp, args, expected).unwrap();
    let smart =
        |args: &[&str], expected| run(&[&["ra-smart-library-shelf"][..], args].concat(), expected);
    let manual =
        |args: &[&str], expected| run(&[&["ra-library-shelf"][..], args].concat(), expected);
    assert_eq!(smart(&["list"], 1)["error"]["code"], "filesystem_error");
    assert_eq!(
        smart(&["create", " "], 1)["error"]["code"],
        "invalid_ra_library_shelf"
    );
    assert!(!temp.path().join("isolated workspace").exists());

    for (id, title, system) in [
        (80, "Fixture quest", (7, "NES/Famicom")),
        (81, "Fixture quest", (4, "Game Boy")),
        (82, "Fixture quest II", (4, "Game Boy")),
        (83, "Different title", (4, "Game Boy")),
    ] {
        write_system_game_fixture(&temp, "game.html", id, title, system).unwrap();
        run(
            &[
                "ra-library-game",
                &id.to_string(),
                "save",
                "game.html",
                "--captured-at",
                "2026-01-01T00:00:00Z",
            ],
            0,
        );
    }
    let manual_shelf = manual(&["create", "Weekend games"], 0);
    let manual_id = manual_shelf["shelfId"].as_str().unwrap();
    manual(&["add", manual_id, "83"], 0);
    let manual_games = manual(&["show", manual_id], 0);
    assert_eq!(manual_games["games"][0]["gameId"], 83);

    let saved = smart(
        &[
            "create",
            "  Weekend games  ",
            "--system-id",
            "4",
            "--query",
            "  quest  ",
        ],
        0,
    );
    let id = saved["shelfId"].as_str().unwrap();
    let revision = saved["revision"].as_str().unwrap();
    assert_eq!(saved["name"], "Weekend games");
    assert_eq!(saved["query"], "quest");
    assert_ne!(id, manual_id);
    let other = smart(&["create", "Every game"], 0);
    let other_id = other["shelfId"].as_str().unwrap();
    let listed = smart(&["list", "--limit", "1"], 0);
    let after = listed["nextAfterShelfId"].as_str().unwrap();
    let rest = smart(&["list", "--limit", "1", "--after", after], 0);
    assert_ne!(
        listed["shelves"][0]["shelfId"],
        rest["shelves"][0]["shelfId"]
    );
    assert!(rest["nextAfterShelfId"].is_null());

    let first = smart(&["matches", id, "--limit", "1"], 0);
    assert_eq!(first["shelf"], saved);
    assert_eq!(first["games"][0]["gameId"], 81);
    let cursor = first["nextCursor"].as_str().unwrap();
    let second = smart(&["matches", id, "--limit", "1", "--cursor", cursor], 0);
    assert_eq!(second["games"][0]["gameId"], 82);
    assert!(second["nextCursor"].is_null());
    assert_eq!(
        smart(&["matches", other_id, "--cursor", cursor], 1)["error"]["code"],
        "invalid_library_page"
    );
    assert_eq!(
        smart(&["matches", manual_id], 1)["error"]["code"],
        "invalid_ra_library_shelf"
    );

    let malformed = smart(
        &["edit", id, "--from", "bogus", "--name", "Weekend games"],
        1,
    );
    assert!(
        malformed["error"]["message"]
            .as_str()
            .unwrap()
            .contains("current smart shelf revision")
    );

    let edit = |name: &str| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args([
                "--data-dir",
                "isolated workspace",
                "--json",
                "ra-smart-library-shelf",
                "edit",
                id,
                "--from",
                revision,
                "--name",
                name,
                "--system-id",
                "4",
                "--query",
                "81",
            ])
            .output()
            .unwrap();
        (
            output.status.code().unwrap(),
            serde_json::from_slice::<Value>(&output.stdout).unwrap(),
        )
    };
    let (a, b) = std::thread::scope(|scope| {
        let a = scope.spawn(|| edit("Saturday"));
        let b = scope.spawn(|| edit("Sunday"));
        (a.join().unwrap(), b.join().unwrap())
    });
    let (saved_edit, pending_edit) = if a.0 == 0 { (a, b) } else { (b, a) };
    assert_eq!(saved_edit.0, 0);
    assert_eq!(pending_edit.0, 1);
    assert_eq!(saved_edit.1["state"], "saved");
    assert_eq!(pending_edit.1["state"], "changed");
    let new = &saved_edit.1["shelf"];
    assert_eq!(pending_edit.1["shelf"], *new);
    assert_ne!(new["revision"], revision);
    assert_eq!(
        smart(&["matches", id, "--cursor", cursor], 1)["error"]["code"],
        "invalid_library_page"
    );
    let current = smart(&["matches", id], 0);
    assert_eq!(current["games"][0]["gameId"], 81);
    assert!(current["nextCursor"].is_null());

    let unchanged = smart(
        &[
            "edit",
            id,
            "--from",
            new["revision"].as_str().unwrap(),
            "--name",
            new["name"].as_str().unwrap(),
            "--system-id",
            "4",
            "--query",
            "81",
        ],
        0,
    );
    assert_eq!(unchanged["shelf"], *new);
    let removal = run(&["ra-library-game", "81", "remove"], 0);
    let removed = smart(&["matches", id], 0);
    assert_eq!(removed["shelf"], *new);
    assert_eq!(removed["games"], json!([]));
    run(
        &[
            "ra-library-game",
            "81",
            "undo",
            removal["removalId"].as_str().unwrap(),
        ],
        0,
    );
    assert_eq!(smart(&["matches", id], 0), current);
    assert_eq!(manual(&["show", manual_id], 0), manual_games);

    run(&["backup-workspace", "smart-shelves.sqlite3"], 0);
    fs::create_dir(temp.path().join("restored")).unwrap();
    let plan = run(&["preview-restore", "smart-shelves.sqlite3", "restored"], 0);
    run(
        &[
            "restore-workspace",
            "smart-shelves.sqlite3",
            "restored",
            "--fingerprint",
            plan["fingerprint"].as_str().unwrap(),
        ],
        0,
    );
    assert_eq!(
        raden_json_at(
            &temp,
            "restored",
            &["ra-smart-library-shelf", "matches", id],
            0
        )
        .unwrap(),
        current
    );
    assert_eq!(
        raden_json_at(
            &temp,
            "restored",
            &["ra-library-shelf", "show", manual_id],
            0
        )
        .unwrap(),
        manual_games
    );

    smart(&["create", "Replacement receipt test"], 0);
    run(&["backup-workspace", "smart-shelves-preserved.sqlite3"], 0);
    let replace = [
        "smart-shelves.sqlite3",
        "isolated workspace",
        "--preserved-backup",
        "smart-shelves-preserved.sqlite3",
    ];
    let review = run(&[&["preview-replace"][..], &replace].concat(), 0);
    run(
        &[
            &["replace-workspace"][..],
            &replace,
            &["--fingerprint", review["fingerprint"].as_str().unwrap()],
        ]
        .concat(),
        0,
    );
    assert_eq!(smart(&["matches", id], 0), current);
    assert_eq!(smart(&["list"], 0)["shelves"].as_array().unwrap().len(), 2);
    assert_eq!(manual(&["show", manual_id], 0), manual_games);
}

#[test]
fn stores_membership_before_local_files_and_undoes_only_the_exact_removal() {
    let temp = TempDir::new().unwrap();
    let run = |args: &[&str], expected| raden_json(&temp, args, expected).unwrap();
    let game =
        |args: &[&str], expected| run(&[&["ra-library-game", "81"][..], args].concat(), expected);
    write_game_fixture(&temp, "game.html", 81, "Fixture").unwrap();
    let save = ["save", "game.html", "--captured-at", "2026-01-01T00:00:00Z"];
    let launch = ["launch-mode", "--game-id", "81"];

    assert!(game(&[], 0).is_null());
    assert_eq!(
        run(&["ra-library-games"], 0),
        json!({"games": [], "nextAfterGameId": null})
    );
    assert!(game(&["remove"], 0).is_null());
    assert!(
        run(&["library"], 0)["entries"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    run(&["set-launch-mode", "hardcore", "--game-id", "81"], 0);
    let stored_launch = run(&launch, 0);
    run(&[&["ra-library-game", "82"][..], &save].concat(), 1);
    assert!(game(&[], 0).is_null());
    let saved = game(&save, 0);
    assert_eq!(saved["gameId"], 81);
    assert_eq!(saved["systemId"], 4);
    assert_eq!(saved["inLibrary"], true);
    assert_eq!(saved["sourceUrl"], "https://retroachievements.org/game/81");
    assert_eq!(saved["pageSha256"].as_str().unwrap().len(), 64);
    assert_eq!(game(&save, 0), saved);
    assert_eq!(game(&[], 0), saved);

    write_game_fixture(
        &temp,
        "second.html",
        82,
        "Fixture second game 100%_complete",
    )
    .unwrap();
    let second = run(
        &[
            "ra-library-game",
            "82",
            "save",
            "second.html",
            "--captured-at",
            "2026-01-01T00:00:00Z",
        ],
        0,
    );
    let first_page = run(&["ra-library-games", "--limit", "1"], 0);
    assert_eq!(first_page["games"], json!([saved]));
    let continuation = first_page["nextAfterGameId"].as_u64().unwrap().to_string();
    assert_eq!(
        run(&["ra-library-games", "--after", &continuation], 0),
        json!({"games": [second], "nextAfterGameId": null})
    );
    for query in ["  SECOND  ", "82", "%_"] {
        assert_eq!(
            run(&["ra-library-games", "--limit", "1", "--query", query], 0),
            json!({"games": [second], "nextAfterGameId": null})
        );
    }
    assert_eq!(
        run(&["ra-library-games", "--query", "8"], 0)["games"],
        json!([])
    );
    let search = run(
        &["ra-library-games", "--limit", "1", "--query", "fixture"],
        0,
    );
    assert_eq!(search, first_page);
    assert_eq!(
        run(
            &[
                "ra-library-games",
                "--query",
                "fixture",
                "--after",
                &continuation
            ],
            0
        )["games"],
        json!([second])
    );
    assert!(
        run(&["library"], 0)["entries"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    fs::create_dir(temp.path().join("media")).unwrap();
    let source = temp.path().join("media/local.gb");
    let original_bytes = b"fixture game";
    fs::write(&source, original_bytes).unwrap();
    run(&["scan", "media"], 0);
    let copies = run(&["library"], 0);
    run(&["backup-workspace", "saved.sqlite3"], 0);
    let removed = game(&["remove"], 0);
    let first_id = removed["removalId"].as_str().unwrap();
    assert_eq!(removed["inLibrary"], false);
    assert_eq!(run(&["ra-library-games"], 0)["games"], json!([second]));
    assert_eq!(
        run(&["ra-library-games", "--query", "81"], 0)["games"],
        json!([])
    );
    assert_eq!(game(&["remove"], 0), removed);
    let human = Command::new(env!("CARGO_BIN_EXE_raden"))
        .current_dir(temp.path())
        .args([
            "--data-dir",
            "isolated workspace",
            "ra-library-game",
            "81",
            "remove",
        ])
        .output()
        .unwrap();
    assert!(human.status.success(), "{human:?}");
    let human = String::from_utf8(human.stdout).unwrap();
    assert!(human.contains(&format!(
        "With the same workspace options, run the ra-library-game 81 undo {first_id} subcommand."
    )));
    assert_eq!(run(&launch, 0), stored_launch);
    assert_eq!(run(&["library"], 0), copies);
    assert_eq!(fs::read(&source).unwrap(), original_bytes);

    let restored = game(&["undo", first_id], 0);
    assert_eq!(restored["state"], "restored");
    assert_eq!(restored["membership"], saved);
    assert_eq!(
        run(&["ra-library-games"], 0)["games"],
        json!([saved, second])
    );
    let removed_again = game(&["remove"], 0);
    let second_id = removed_again["removalId"].as_str().unwrap();
    assert_ne!(first_id, second_id);
    assert_eq!(game(&["undo", first_id], 1)["state"], "unavailable");
    assert_eq!(game(&[], 0), removed_again);
    game(&save, 0);
    assert_eq!(game(&["undo", second_id], 1)["state"], "unavailable");
    let final_removal = game(&["remove"], 0);
    run(&["backup-workspace", "preserved.sqlite3"], 0);

    let replace = [
        "saved.sqlite3",
        "isolated workspace",
        "--preserved-backup",
        "preserved.sqlite3",
    ];
    let preview = run(&[&["preview-replace"][..], &replace].concat(), 0);
    run(
        &[
            &["replace-workspace"][..],
            &replace,
            &["--fingerprint", preview["fingerprint"].as_str().unwrap()],
        ]
        .concat(),
        0,
    );
    assert_eq!(game(&[], 0), saved);
    let undo = [
        "preserved.sqlite3",
        "isolated workspace",
        "--installed-backup",
        "saved.sqlite3",
    ];
    let preview = run(&[&["preview-undo-replacement"][..], &undo].concat(), 0);
    run(
        &[
            &["undo-replacement"][..],
            &undo,
            &["--fingerprint", preview["fingerprint"].as_str().unwrap()],
        ]
        .concat(),
        0,
    );
    assert_eq!(game(&[], 0), final_removal);
    assert_eq!(run(&launch, 0), stored_launch);
    assert_eq!(run(&["library"], 0), copies);
    assert_eq!(fs::read(&source).unwrap(), original_bytes);
}

#[test]
fn preserves_manual_shelf_order_across_library_and_shelf_removals() {
    let temp = TempDir::new().unwrap();
    let run = |args: &[&str], expected| raden_json(&temp, args, expected).unwrap();
    let shelf =
        |args: &[&str], expected| run(&[&["ra-library-shelf"][..], args].concat(), expected);
    let saved_shelf = shelf(&["create", "Weekend games"], 0);
    let id = saved_shelf["shelfId"].as_str().unwrap();
    let other = shelf(&["create", "Favorites"], 0);
    assert_ne!(other["shelfId"], id);
    let first = shelf(&["list", "--limit", "1"], 0);
    let cursor = first["nextAfterShelfId"].as_str().unwrap();
    let second = shelf(&["list", "--limit", "1", "--after", cursor], 0);
    assert_ne!(first["shelves"][0], second["shelves"][0]);
    assert!(second["nextAfterShelfId"].is_null());
    assert_eq!(
        shelf(&["add", id, "81"], 1)["error"]["code"],
        "invalid_ra_library_shelf"
    );
    assert!(
        shelf(&["show", id], 0)["games"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    for (game_id, id, title) in [("81", 81, "First fixture"), ("82", 82, "Second fixture")] {
        write_game_fixture(&temp, "game.html", id, title).unwrap();
        run(
            &[
                "ra-library-game",
                game_id,
                "save",
                "game.html",
                "--captured-at",
                "2026-01-01T00:00:00Z",
            ],
            0,
        );
    }

    assert_eq!(shelf(&["add", id, "82"], 0)["updated"], true);
    assert_eq!(shelf(&["add", id, "81"], 0)["updated"], true);
    assert_eq!(shelf(&["add", id, "82"], 0)["updated"], false);
    let first = shelf(&["show", id, "--limit", "1"], 0);
    assert_eq!(first["shelf"], saved_shelf);
    assert_eq!(first["games"][0]["gameId"], 82);
    let position = first["nextAfterPosition"].as_i64().unwrap().to_string();
    let second = shelf(&["show", id, "--limit", "1", "--after", &position], 0);
    assert_eq!(second["games"][0]["gameId"], 81);
    assert!(second["nextAfterPosition"].is_null());
    run(&["backup-workspace", "shelf-before.sqlite3"], 0);

    let checked = run(&["ra-library-game", "82", "remove"], 0);
    let remaining = shelf(&["show", id], 0);
    assert_eq!(remaining["games"][0]["gameId"], 82);
    assert_eq!(remaining["games"][0]["inLibrary"], false);
    assert_eq!(shelf(&["remove", id, "82"], 0)["updated"], true);
    assert_eq!(shelf(&["remove", id, "82"], 0)["updated"], false);
    let visible = shelf(&["show", id], 0);
    assert_eq!(visible["games"], second["games"]);

    run(&["backup-workspace", "shelf-after.sqlite3"], 0);
    let replace = [
        "shelf-before.sqlite3",
        "isolated workspace",
        "--preserved-backup",
        "shelf-after.sqlite3",
    ];
    let preview = run(&[&["preview-replace"][..], &replace].concat(), 0);
    run(
        &[
            &["replace-workspace"][..],
            &replace,
            &["--fingerprint", preview["fingerprint"].as_str().unwrap()],
        ]
        .concat(),
        0,
    );
    assert_eq!(
        shelf(&["show", id], 0)["games"],
        json!([first["games"][0], second["games"][0]])
    );
    let undo = [
        "shelf-after.sqlite3",
        "isolated workspace",
        "--installed-backup",
        "shelf-before.sqlite3",
    ];
    let preview = run(&[&["preview-undo-replacement"][..], &undo].concat(), 0);
    run(
        &[
            &["undo-replacement"][..],
            &undo,
            &["--fingerprint", preview["fingerprint"].as_str().unwrap()],
        ]
        .concat(),
        0,
    );
    assert_eq!(shelf(&["show", id], 0), visible);

    let receipt = checked["removalId"].as_str().unwrap();
    run(&["ra-library-game", "82", "undo", receipt], 0);
    assert_eq!(shelf(&["show", id], 0)["games"], second["games"]);
    assert_eq!(shelf(&["add", id, "82"], 0)["updated"], true);
    let restored = shelf(&["show", id], 0);
    assert_eq!(
        restored["games"],
        json!([first["games"][0], second["games"][0]])
    );
    assert!(
        run(&["library"], 0)["entries"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn edits_private_shelf_details_without_changing_the_adopted_source() {
    let temp = TempDir::new().unwrap();
    let run = |args: &[&str], expected| raden_json(&temp, args, expected).unwrap();
    let shelf =
        |args: &[&str], expected| run(&[&["ra-library-shelf"][..], args].concat(), expected);
    write_game_fixture(&temp, "game.html", 81, "Saved game").unwrap();
    run(
        &[
            "ra-library-game",
            "81",
            "save",
            "game.html",
            "--captured-at",
            "2026-01-01T00:00:00Z",
        ],
        0,
    );
    let link = "https://retroachievements.org/user/Player/game-checklist?list=Start:81,82";
    let adopted = shelf(&["adopt-checklist", "Weekend games", link], 0);
    let id = adopted["shelf"]["shelfId"].as_str().unwrap();
    let original_games = shelf(&["show", id], 0)["games"].clone();
    assert_eq!(original_games[0]["gameId"], 81);
    assert_eq!(shelf(&["notes", id], 0), json!({"notes":""}));

    let file = temp.path().join("notes.txt");
    let private = "Private reminder\r\nRésumé after the weekend.\n";
    fs::write(&file, private).unwrap();
    assert_eq!(
        shelf(&["notes", id, "set", "notes.txt"], 0),
        json!({"saved":true})
    );
    assert_eq!(shelf(&["notes", id], 0), json!({"notes":private}));
    assert_eq!(fs::read_to_string(&file).unwrap(), private);
    assert_eq!(
        shelf(&["rename", id, " Weekend favorites "], 0),
        json!({"shelfId":id,"name":"Weekend favorites"})
    );
    let library = Library::open(temp.path().join("isolated workspace/library.sqlite3"))
        .await
        .unwrap();
    assert_eq!(
        library.active_ra_library_shelf_notes(id).await.unwrap(),
        private
    );
    assert!(matches!(
        library
            .save_active_ra_library_shelf_notes(id, "", "Stale note")
            .await,
        Ok(RaLibraryShelfNoteSave::NotesChanged)
    ));
    assert!(matches!(
        library
            .save_active_ra_library_shelf_notes(id, private, &"é".repeat(32_769))
            .await,
        Err(Error::InvalidRaLibraryShelf(_))
    ));
    assert_eq!(
        library.active_ra_library_shelf_notes(id).await.unwrap(),
        private
    );
    assert!(matches!(
        library
            .save_active_ra_library_shelf_notes(id, private, "")
            .await,
        Ok(RaLibraryShelfNoteSave::Saved)
    ));
    assert_eq!(shelf(&["notes", id], 0), json!({"notes":""}));
    assert!(matches!(
        library
            .save_active_ra_library_shelf_notes(id, "", private)
            .await,
        Ok(RaLibraryShelfNoteSave::Saved)
    ));
    let conflict = library
        .rename_active_ra_library_shelf(id, "Weekend games", "Stale editor name")
        .await
        .unwrap();
    assert!(matches!(
        conflict,
        RaLibraryShelfRename::NameChanged { shelf }
            if shelf.shelf_id == id && shelf.name == "Weekend favorites"
    ));

    shelf(&["archive", id], 0);
    assert!(matches!(
        library.active_ra_library_shelf_notes(id).await,
        Err(Error::InvalidRaLibraryShelf(_))
    ));
    assert!(matches!(
        library
            .save_active_ra_library_shelf_notes(id, private, "Archived write")
            .await,
        Err(Error::InvalidRaLibraryShelf(_))
    ));
    assert_eq!(shelf(&["notes", id], 0), json!({"notes":private}));

    assert!(matches!(
        library
            .rename_active_ra_library_shelf(id, "Weekend favorites", "Archived write")
            .await,
        Err(Error::InvalidRaLibraryShelf(
            "This shelf could not be found in the selected workspace"
        ))
    ));
    assert_eq!(
        shelf(&["show", id], 0)["shelf"]["name"],
        "Weekend favorites"
    );
    shelf(&["restore", id], 0);
    assert!(matches!(
        library
            .rename_active_ra_library_shelf(id, "Weekend favorites", "   ")
            .await,
        Err(Error::InvalidRaLibraryShelf(_))
    ));
    let valid = library
        .rename_active_ra_library_shelf(id, "Weekend favorites", "  Weekend plans  ")
        .await
        .unwrap();
    assert!(matches!(
        valid,
        RaLibraryShelfRename::Renamed { shelf }
            if shelf.shelf_id == id && shelf.name == "Weekend plans"
    ));
    drop(library);
    let current = shelf(&["checklist-source", id], 0);
    assert_eq!(current["shelf"]["shelfId"], id);
    assert_eq!(current["shelf"]["name"], "Weekend plans");
    for field in ["sourceUrl", "adoptedAt", "contents"] {
        assert_eq!(current[field], adopted[field]);
    }
    assert!(!current.to_string().contains("Private reminder"));
    assert_eq!(
        shelf(&["adopt-checklist", "Weekend games", link], 0),
        current
    );
    assert_eq!(shelf(&["show", id], 0)["games"], original_games);
    assert_eq!(shelf(&["notes", id], 0), json!({"notes":private}));

    for invalid in [vec![0xff], vec![b'a'; 65537]] {
        fs::write(&file, &invalid).unwrap();
        let error = shelf(&["notes", id, "set", "notes.txt"], 1);
        assert_eq!(error["error"]["code"], "invalid_ra_library_shelf");
        assert_eq!(shelf(&["notes", id], 0), json!({"notes":private}));
        assert_eq!(fs::read(&file).unwrap(), invalid);
    }
    let missing = "missing-\u{1b}[2J\u{202e}.txt";
    let plain = Command::new(env!("CARGO_BIN_EXE_raden"))
        .current_dir(temp.path())
        .args([
            "--data-dir",
            "isolated workspace",
            "ra-library-shelf",
            "notes",
            id,
            "set",
            missing,
        ])
        .output()
        .unwrap();
    assert_eq!(plain.status.code(), Some(1));
    let diagnostic = String::from_utf8(plain.stderr).unwrap();
    assert!(diagnostic.contains(r"missing-\u{1b}[2J\u{202e}.txt"));
    assert!(!diagnostic.contains(['\u{1b}', '\u{202e}']));
    assert_eq!(shelf(&["notes", id, "clear"], 0), json!({"saved":true}));
    assert_eq!(shelf(&["notes", id], 0), json!({"notes":""}));
    assert_eq!(shelf(&["checklist-source", id], 0), current);
}

#[tokio::test]
async fn moves_visible_shelf_games_while_removed_positions_stay_reserved() {
    let temp = TempDir::new().unwrap();
    let run = |args: &[&str], expected| raden_json(&temp, args, expected).unwrap();
    let shelf =
        |args: &[&str], expected| run(&[&["ra-library-shelf"][..], args].concat(), expected);
    let created = shelf(&["create", "Reorder"], 0);
    let id = created["shelfId"].as_str().unwrap();
    for game_id in ["81", "82", "83"] {
        write_game_fixture(&temp, "game.html", game_id.parse().unwrap(), "Saved game").unwrap();
        run(
            &[
                "ra-library-game",
                game_id,
                "save",
                "game.html",
                "--captured-at",
                "2026-01-01T00:00:00Z",
            ],
            0,
        );
        shelf(&["add", id, game_id], 0);
    }
    assert_eq!(shelf(&["remove", id, "82"], 0)["updated"], true);
    assert_eq!(shelf(&["move", id, "83", "earlier"], 0)["updated"], true);
    let first = shelf(&["show", id, "--limit", "1"], 0);
    assert_eq!(first["games"][0]["gameId"], 83);
    let after = first["nextAfterPosition"].as_i64().unwrap().to_string();
    let next = shelf(&["show", id, "--limit", "1", "--after", &after], 0);
    assert_eq!(next["games"][0]["gameId"], 81);
    assert!(next["nextAfterPosition"].is_null());
    assert_eq!(shelf(&["move", id, "83", "earlier"], 0)["updated"], false);
    assert_eq!(
        shelf(&["move", id, "82", "later"], 1)["error"]["code"],
        "invalid_ra_library_shelf"
    );
    assert_eq!(shelf(&["add", id, "82"], 0)["updated"], true);
    let reordered = shelf(&["show", id], 0);
    assert_eq!(reordered["games"][0]["gameId"], 83);
    assert_eq!(reordered["games"][1]["gameId"], 82);
    assert_eq!(reordered["games"][1]["position"], 2);
    assert_eq!(reordered["games"][2]["gameId"], 81);
    assert_eq!(shelf(&["move", id, "83", "later"], 0)["updated"], true);
    let later = shelf(&["show", id], 0);
    assert_eq!(later["games"][0]["gameId"], 82);
    assert_eq!(later["games"][1]["gameId"], 83);
    assert_eq!(later["games"][2]["gameId"], 81);

    let library = Library::open(temp.path().join("isolated workspace/library.sqlite3"))
        .await
        .unwrap();
    let game_id = NonZeroU32::new(82).unwrap();
    shelf(&["archive", id], 0);
    assert!(matches!(
        library
            .remove_ra_library_game_from_active_shelf(id, game_id)
            .await,
        Err(Error::InvalidRaLibraryShelf(_))
    ));
    assert!(matches!(
        library
            .move_active_ra_library_shelf_game(id, game_id, RaLibraryShelfMoveDirection::Later)
            .await,
        Err(Error::InvalidRaLibraryShelf(_))
    ));
    assert_eq!(shelf(&["show", id], 0)["games"], later["games"]);
    shelf(&["restore", id], 0);
    assert!(matches!(
        library
            .move_active_ra_library_shelf_game(id, game_id, RaLibraryShelfMoveDirection::Earlier)
            .await,
        Ok(RaLibraryShelfGameMove::Boundary)
    ));
    assert!(matches!(
        library
            .move_active_ra_library_shelf_game(id, game_id, RaLibraryShelfMoveDirection::Later)
            .await,
        Ok(RaLibraryShelfGameMove::Moved)
    ));
    assert_eq!(shelf(&["show", id], 0)["games"][1]["gameId"], 82);
    assert!(matches!(
        library
            .move_active_ra_library_shelf_game(id, game_id, RaLibraryShelfMoveDirection::Earlier)
            .await,
        Ok(RaLibraryShelfGameMove::Moved)
    ));

    let first_removal = library
        .remove_ra_library_game_from_active_shelf(id, game_id)
        .await
        .unwrap()
        .unwrap();
    assert!(
        library
            .remove_ra_library_game_from_active_shelf(id, game_id)
            .await
            .unwrap()
            .is_none()
    );
    assert!(matches!(
        library
            .move_active_ra_library_shelf_game(id, game_id, RaLibraryShelfMoveDirection::Earlier)
            .await,
        Ok(RaLibraryShelfGameMove::GameMissing)
    ));
    assert_eq!(
        shelf(&["show", id], 0)["games"].as_array().unwrap().len(),
        2
    );
    assert_eq!(run(&["ra-library-game", "82"], 0)["inLibrary"], true);
    shelf(&["archive", id], 0);
    assert!(matches!(
        library
            .undo_ra_library_game_removal_from_active_shelf(id, game_id, &first_removal)
            .await,
        Err(Error::InvalidRaLibraryShelf(_))
    ));
    shelf(&["restore", id], 0);
    assert!(
        library
            .undo_ra_library_game_removal_from_active_shelf(id, game_id, &first_removal)
            .await
            .unwrap()
    );
    assert_eq!(shelf(&["show", id], 0)["games"], later["games"]);

    let second_removal = library
        .remove_ra_library_game_from_active_shelf(id, game_id)
        .await
        .unwrap()
        .unwrap();
    assert_ne!(first_removal, second_removal);
    assert!(
        !library
            .undo_ra_library_game_removal_from_active_shelf(id, game_id, &first_removal)
            .await
            .unwrap()
    );
    run(&["ra-library-game", "82", "remove"], 0);
    assert!(
        library
            .undo_ra_library_game_removal_from_active_shelf(id, game_id, &second_removal)
            .await
            .unwrap()
    );
    let page = shelf(&["show", id], 0);
    assert_eq!(page["games"][0]["gameId"], 82);
    assert_eq!(page["games"][0]["position"], later["games"][0]["position"]);
    assert_eq!(page["games"][0]["inLibrary"], false);
    assert!(
        !library
            .undo_ra_library_game_removal_from_active_shelf(id, game_id, &second_removal)
            .await
            .unwrap()
    );
}

use rabbitden_core::{Error, Library, RaWorkingOnMoveDirection, RaWorkingOnNoteSave};
use serde_json::{Value, json};
use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};
use std::{fs, num::NonZeroU32, process::Command};
use tempfile::TempDir;

#[tokio::test]
async fn isolates_ordered_objectives_and_restores_them_when_source_membership_is_missing() {
    const PLAYER: &str = "01ARZ3NDEKTSV4RRFFQ69G5FAV";
    const OTHER: &str = "01ARZ3NDEKTSV4RRFFQ69G5FAW";
    let temp = TempDir::new().unwrap();
    let run_in = |directory: &str, args: &[&str], expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args(["--data-dir", directory, "--json"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected), "{args:?} {output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let run = |args: &[&str], expected| run_in("workspace", args, expected);
    let list = ["ra-working-on", "42", "102", "list"];
    assert_eq!(run(&list, 1)["error"]["code"], "filesystem_error");
    assert!(!temp.path().join("workspace").exists());
    let mode = run(&["set-launch-mode", "hardcore", "--game-id", "42"], 0);
    let path = temp.path().join("workspace/library.sqlite3");
    let mut db = SqliteConnection::connect_with(&SqliteConnectOptions::new().filename(&path))
        .await
        .unwrap();
    for (account, name) in [(PLAYER, "Player"), (OTHER, "Other player")] {
        sqlx::query("INSERT INTO ra_account_profiles VALUES (?, ?, 1, 2, 0, ?, ?, ?)")
            .bind(account)
            .bind(name)
            .bind(format!(
                "https://retroachievements.org/API/API_GetUserProfile.php?u={account}"
            ))
            .bind("2026-01-01T00:00:00Z")
            .bind("a".repeat(64))
            .execute(&mut db)
            .await
            .unwrap();
    }
    for (set, ids) in [(102, json!([11, 12, 13, 14])), (103, json!([]))] {
        let memberships = json!([{
            "relationshipId": set + 100, "setId": set, "sourceType": "bonus",
            "title": "Bonus", "publishedAchievements": ids.as_array().unwrap().len()
        }]);
        sqlx::query(
            "INSERT INTO ra_public_set_routes (
                game_id, set_id, backing_game_id, system_id, game_title, source_url, captured_at,
                page_sha256, memberships, published_achievement_ids
            ) VALUES (
                42, ?, 43, 4, 'Game', 'https://retroachievements.org/game/42',
                '2026-01-01T00:00:00Z', ?, ?, ?
            )",
        )
        .bind(set)
        .bind("b".repeat(64))
        .bind(memberships.to_string())
        .bind(ids.to_string())
        .execute(&mut db)
        .await
        .unwrap();
    }
    assert_eq!(
        run(&list, 1)["error"]["code"],
        "invalid_ra_account_identifier"
    );
    run(&["ra-account", "select", PLAYER], 0);
    assert_eq!(
        run(&["ra-working-on", "42", "103", "add", "11"], 1),
        "achievement_not_published"
    );
    assert_eq!(
        run(&["ra-working-on", "43", "102", "add", "11"], 1),
        "membership_unavailable"
    );
    let note = ["ra-working-on", "42", "102", "notes", "13"];
    let set_note = [&note[..], &["set", "note.txt"]].concat();
    let text = "Private objective draft\r\nUnicode café\n";
    let revised = "Revised retained note\n";
    fs::write(temp.path().join("note.txt"), text).unwrap();
    assert_eq!(run(&set_note, 1), "objective_unavailable");
    for id in ["13", "11", "12"] {
        assert_eq!(run(&["ra-working-on", "42", "102", "add", id], 0), "added");
    }
    assert_eq!(
        run(&["ra-working-on", "42", "102", "add", "13"], 0),
        "already_added"
    );
    assert_eq!(
        run(
            &["ra-working-on", "42", "102", "--account", OTHER, "list"],
            0
        )["entries"],
        json!([])
    );
    assert_eq!(
        run(
            &[
                "ra-working-on",
                "42",
                "102",
                "--account",
                OTHER,
                "add",
                "11"
            ],
            0
        ),
        "added"
    );
    assert_eq!(run(&["ra-account", "show"], 0)["accountUlid"], PLAYER);

    assert_eq!(run(&set_note, 0), "saved");
    assert_eq!(run(&note, 0), json!({"notes":text}));
    run(&["backup-workspace", "older.sqlite3"], 0);
    assert_eq!(
        run(&["ra-working-on", "42", "102", "add", "14"], 0),
        "added"
    );
    assert_eq!(
        run(&["ra-working-on", "42", "102", "remove", "14"], 0),
        true
    );
    let high_water: i64 =
        sqlx::query_scalar("SELECT seq FROM sqlite_sequence WHERE name = 'ra_working_on'")
            .fetch_one(&mut db)
            .await
            .unwrap();

    let before_read = fs::read(&path).unwrap();
    let page = run(&["ra-working-on", "42", "102", "list", "--limit", "1"], 0);
    assert_eq!(
        page["entries"],
        json!([{"achievementId": 13, "publishedInSavedSet": true}])
    );
    let cursor = page["nextCursor"].as_str().unwrap();
    assert_eq!(
        run(
            &[
                "ra-working-on",
                "42",
                "102",
                "--account",
                OTHER,
                "list",
                "--cursor",
                cursor
            ],
            1
        )["error"]["code"],
        "invalid_library_page"
    );
    assert_eq!(
        run(
            &["ra-working-on", "42", "103", "list", "--cursor", cursor],
            1
        )["error"]["code"],
        "invalid_library_page"
    );
    assert_eq!(
        run(
            &[
                "ra-working-on",
                "42",
                "102",
                "--account",
                OTHER,
                "notes",
                "13"
            ],
            0
        ),
        json!({"notes":null})
    );
    assert_eq!(
        run(&["ra-working-on", "42", "103", "notes", "13"], 0),
        json!({"notes":null})
    );
    assert_eq!(fs::read(&path).unwrap(), before_read);

    assert_eq!(
        run(&["ra-working-on", "42", "102", "move", "13", "earlier"], 0),
        "at_boundary"
    );
    assert_eq!(
        run(&["ra-working-on", "42", "102", "move", "999", "later"], 0),
        "objective_not_found"
    );
    assert_eq!(
        run(&["ra-working-on", "42", "102", "move", "11", "earlier"], 0),
        "moved"
    );
    assert_eq!(
        run(
            &["ra-working-on", "42", "102", "list", "--cursor", cursor],
            1
        )["error"]["code"],
        "invalid_library_page"
    );
    assert_eq!(
        run(&list, 0)["entries"],
        json!([
            {"achievementId": 11, "publishedInSavedSet": true},
            {"achievementId": 13, "publishedInSavedSet": true},
            {"achievementId": 12, "publishedInSavedSet": true}
        ])
    );
    assert_eq!(run(&note, 0), json!({"notes":text}));
    assert_eq!(
        run(&["ra-working-on", "42", "102", "move", "11", "later"], 0),
        "moved"
    );
    fs::write(temp.path().join("note.txt"), [0xff]).unwrap();
    assert_eq!(run(&set_note, 1)["error"]["code"], "filesystem_error");
    fs::write(temp.path().join("note.txt"), "").unwrap();
    assert_eq!(run(&set_note, 1), "invalid_note_length");
    assert_eq!(run(&note, 0), json!({"notes":text}));

    let game = NonZeroU32::new(42).unwrap();
    let set = NonZeroU32::new(102).unwrap();
    let achievement = NonZeroU32::new(13).unwrap();
    let objectives = run(&list, 0);
    let library = Library::open(&path).await.unwrap();
    assert!(matches!(
        library
            .save_selected_ra_working_on_note(PLAYER, game, set, achievement, Some("Old note"), "")
            .await
            .unwrap(),
        RaWorkingOnNoteSave::NoteChanged
    ));
    run(&["ra-account", "select", OTHER], 0);

    assert!(matches!(
        library
            .move_selected_ra_working_on(
                PLAYER,
                game,
                set,
                achievement,
                RaWorkingOnMoveDirection::Later
            )
            .await,
        Err(Error::InvalidRaAccountIdentifier(_))
    ));
    assert!(matches!(
        library
            .save_selected_ra_working_on_note(PLAYER, game, set, achievement, Some(text), "")
            .await,
        Err(Error::InvalidRaAccountIdentifier(_))
    ));
    run(&["ra-account", "select", PLAYER], 0);
    assert_eq!(run(&note, 0), json!({"notes":text}));
    assert!(matches!(
        library
            .save_selected_ra_working_on_note(PLAYER, game, set, achievement, Some(text), "")
            .await
            .unwrap(),
        RaWorkingOnNoteSave::Saved
    ));
    drop(library);
    assert_eq!(run(&note, 0), json!({"notes":null}));
    assert_eq!(run(&list, 0), objectives);
    fs::write(temp.path().join("note.txt"), text).unwrap();
    assert_eq!(run(&set_note, 0), "saved");

    sqlx::query(
        "UPDATE ra_public_set_routes SET published_achievement_ids = NULL WHERE set_id = 102",
    )
    .execute(&mut db)
    .await
    .unwrap();
    db.close().await.unwrap();

    assert_eq!(
        run(&["ra-working-on", "42", "102", "move", "12", "earlier"], 0),
        "moved"
    );
    assert_eq!(
        run(&["ra-working-on", "42", "102", "move", "12", "later"], 0),
        "moved"
    );
    assert_eq!(
        run(&["ra-working-on", "42", "102", "add", "13"], 0),
        "already_added"
    );
    let before_removal = run(&["ra-working-on", "42", "102", "list", "--limit", "1"], 0);
    let cursor = before_removal["nextCursor"].as_str().unwrap();
    assert_eq!(
        run(&["ra-working-on", "42", "102", "remove", "13"], 0),
        true
    );
    assert_eq!(
        run(&["ra-working-on", "42", "102", "add", "13"], 1),
        "membership_unavailable"
    );
    assert_eq!(
        run(
            &["ra-working-on", "42", "102", "list", "--cursor", cursor],
            0
        )["entries"],
        json!([
            {"achievementId": 11, "publishedInSavedSet": null},
            {"achievementId": 12, "publishedInSavedSet": null}
        ])
    );
    assert_eq!(
        run(&["ra-working-on", "42", "102", "move", "12", "earlier"], 0),
        "moved"
    );
    assert_eq!(
        run(
            &["ra-working-on", "42", "102", "list", "--cursor", cursor],
            1
        )["error"]["code"],
        "invalid_library_page"
    );
    assert_eq!(run(&note, 0), json!({"notes":text}));
    fs::write(temp.path().join("note.txt"), revised).unwrap();
    assert_eq!(run(&set_note, 0), "saved");
    assert_eq!(run(&note, 0), json!({"notes":revised}));
    assert_eq!(run(&["launch-mode", "--game-id", "42"], 0), mode);
    let remaining = run(&list, 0);
    let others = run(
        &["ra-working-on", "42", "102", "--account", OTHER, "list"],
        0,
    );
    run(&["backup-workspace", "incoming.sqlite3"], 0);
    let older = ["older.sqlite3", "destination"];
    fs::create_dir(temp.path().join("destination")).unwrap();
    let restore = run(&[&["preview-restore"][..], &older].concat(), 0);
    run(
        &[
            &["restore-workspace"][..],
            &older,
            &["--fingerprint", restore["fingerprint"].as_str().unwrap()],
        ]
        .concat(),
        0,
    );
    let destination = |args: &[&str], expected| run_in("destination", args, expected);
    destination(&["backup-workspace", "preserved.sqlite3"], 0);
    let replacement = [
        "incoming.sqlite3",
        "destination",
        "--preserved-backup",
        "preserved.sqlite3",
    ];
    let preview = run(&[&["preview-replace"][..], &replacement].concat(), 0);
    run(
        &[
            &["replace-workspace"][..],
            &replacement,
            &["--fingerprint", preview["fingerprint"].as_str().unwrap()],
        ]
        .concat(),
        0,
    );
    assert_eq!(destination(&list, 0), remaining);
    assert_eq!(destination(&note, 0), json!({"notes":revised}));
    let clear_note = [&note[..], &["clear"]].concat();
    assert_eq!(destination(&clear_note, 0), true);
    assert_eq!(destination(&clear_note, 0), false);
    assert_eq!(destination(&note, 0), json!({"notes":null}));
    assert_eq!(run(&note, 0), json!({"notes":revised}));
    let ordered_page = run(&["ra-working-on", "42", "102", "list", "--limit", "1"], 0);
    assert_eq!(
        destination(&["ra-working-on", "42", "102", "list", "--limit", "1"], 0),
        ordered_page
    );
    let mut restored = SqliteConnection::connect_with(
        &SqliteConnectOptions::new()
            .filename(temp.path().join("destination/library.sqlite3"))
            .read_only(true),
    )
    .await
    .unwrap();
    let (restored_sequence, last_position): (i64, i64) = sqlx::query_as(
        "SELECT seq, (SELECT max(position) FROM ra_working_on)
         FROM sqlite_sequence WHERE name = 'ra_working_on'",
    )
    .fetch_one(&mut restored)
    .await
    .unwrap();
    assert_eq!(restored_sequence, high_water);
    assert!(restored_sequence > last_position);
    assert_eq!(
        destination(
            &["ra-working-on", "42", "102", "--account", OTHER, "list"],
            0
        ),
        others
    );
}

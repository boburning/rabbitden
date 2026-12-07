use rabbitden_core::{Error, LibraryLocation};
use serde_json::{Value, json};
use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};
use std::{
    fs,
    num::NonZeroU32,
    process::{Command, Output, Stdio},
};
use tempfile::TempDir;

const PLAYER: &str = "01ARZ3NDEKTSV4RRFFQ69G5FAV";
const OTHER: &str = "01ARZ3NDEKTSV4RRFFQ69G5FAW";
const FIRST_ID: &str = "a1234567890abcdef1234567890abcde";

fn raden(temp: &TempDir, workspace: &str, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_raden"));
    command
        .current_dir(temp.path())
        .args(["--data-dir", workspace, "--json"])
        .args(args);
    command
}

fn report(result: Output, expected: i32) -> serde_json::Result<Value> {
    assert_eq!(result.status.code(), Some(expected), "{result:?}");
    serde_json::from_slice(&result.stdout)
}

#[tokio::test]
async fn saves_wrap_ups_once_for_the_exact_profile_and_game() {
    let temp = TempDir::new().unwrap();
    let run = |args: &[&str], expected| {
        report(raden(&temp, "workspace", args).output().unwrap(), expected).unwrap()
    };
    let file = |name: &str| temp.path().join(name);
    let list = ["ra-game-wrap-ups", "762", "list"];
    assert_eq!(run(&list, 1)["error"]["code"], "filesystem_error");
    assert!(!file("workspace").exists());

    fs::write(file("left.txt"), " \n ").unwrap();
    let blank = ["ra-game-wrap-ups", "762", "save", "--left-off", "left.txt"];
    assert_eq!(run(&blank, 1)["error"]["code"], "invalid_ra_game_wrap_up");
    assert!(!file("workspace").exists());
    run(&["library-overview"], 0);
    let database = file("workspace/library.sqlite3");
    let mut connection =
        SqliteConnection::connect_with(&SqliteConnectOptions::new().filename(&database))
            .await
            .unwrap();
    for (id, name) in [
        (PLAYER, "Fixture player"),
        (OTHER, "Second fixture profile"),
    ] {
        sqlx::query("INSERT INTO ra_account_profiles VALUES (?, ?, 1, 2, 0, ?, ?, ?)")
            .bind(id)
            .bind(name)
            .bind(format!(
                "https://retroachievements.org/API/API_GetUserProfile.php?u={id}"
            ))
            .bind("2026-12-07T00:00:00Z")
            .bind("e".repeat(64))
            .execute(&mut connection)
            .await
            .unwrap();
    }
    sqlx::query("INSERT INTO ra_player_goals VALUES (?, 762, 633, 'complete', 'casual')")
        .bind(PLAYER)
        .execute(&mut connection)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO ra_working_on (account_ulid, game_id, set_id, achievement_id)
         VALUES (?, 762, 633, 5274)",
    )
    .bind(PLAYER)
    .execute(&mut connection)
    .await
    .unwrap();

    for invalid_id in [
        format!("{FIRST_ID}\0suffix"),
        format!("{}\0", &FIRST_ID[..31]),
    ] {
        let error = sqlx::query(
            "INSERT INTO ra_game_wrap_ups (account_ulid, game_id, entry_id, saved_at, left_off, next_step)
             VALUES (?, 762, ?, '2026-12-07T00:00:00Z', 'Fixture draft', '')",
        )
        .bind(PLAYER)
        .bind(invalid_id)
        .execute(&mut connection)
        .await
        .unwrap_err();
        assert_eq!(
            error
                .as_database_error()
                .and_then(|error| error.code())
                .as_deref(),
            Some("275")
        );
    }
    connection.close().await.unwrap();
    run(&["ra-account", "select", PLAYER], 0);
    let goal_before = run(&["ra-goal", "762"], 0);
    let working_on_before = run(&["ra-working-on", "762", "633", "list"], 0);

    let left = "Private café route\r\nPast the blank door.\n";
    let next = "Write down the timing.";
    fs::write(file("left.txt"), left).unwrap();
    fs::write(file("next.txt"), next).unwrap();
    let save = [
        "ra-game-wrap-ups",
        "762",
        "save",
        "--left-off",
        "left.txt",
        "--next-step",
        "next.txt",
        "--entry-id",
        FIRST_ID,
    ];
    let spawn = || {
        raden(&temp, "workspace", &save)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let first = spawn();
    let retry = spawn();
    let first = report(first.wait_with_output().unwrap(), 0).unwrap();
    let retry = report(retry.wait_with_output().unwrap(), 0).unwrap();
    assert_ne!(first["added"], retry["added"]);
    assert_eq!(first["entryId"], FIRST_ID);
    assert_eq!(first["entryId"], retry["entryId"]);
    assert_eq!(first["savedAt"], retry["savedAt"]);

    fs::write(file("left.txt"), "Different intended text").unwrap();
    assert_eq!(run(&save, 1)["error"]["code"], "invalid_ra_game_wrap_up");
    let show = ["ra-game-wrap-ups", "762", "show", FIRST_ID];
    let entry = run(&show, 0);
    assert_eq!(
        entry,
        json!({"entryId": FIRST_ID, "savedAt": first["savedAt"], "leftOff": left, "nextStep": next})
    );
    assert_eq!(
        run(&["ra-game-wrap-ups", "366", "show", FIRST_ID], 0),
        Value::Null
    );
    assert_eq!(
        run(
            &[
                "ra-game-wrap-ups",
                "762",
                "--account",
                OTHER,
                "show",
                FIRST_ID
            ],
            0
        ),
        Value::Null
    );
    let different_profile = [&save[..2], &["--account", OTHER][..], &save[2..]].concat();
    assert_eq!(
        run(&different_profile, 1)["error"]["code"],
        "invalid_ra_game_wrap_up"
    );
    let second = run(
        &["ra-game-wrap-ups", "762", "save", "--next-step", "next.txt"],
        0,
    );
    let second = second["entryId"].as_str().unwrap();
    let first_page = run(&["ra-game-wrap-ups", "762", "list", "--limit", "1"], 0);
    assert_eq!(first_page["entries"][0]["entryId"], second);
    assert_eq!(first_page["nextAfterEntryId"], second);
    assert!(first_page["entries"][0].get("leftOff").is_none());
    assert!(first_page["entries"][0].get("nextStep").is_none());
    let after = ["ra-game-wrap-ups", "762", "list", "--after", second];
    assert_eq!(run(&after, 0)["entries"][0]["entryId"], FIRST_ID);
    assert_eq!(
        run(&["ra-game-wrap-ups", "366", "list", "--after", second], 1)["error"]["code"],
        "invalid_library_page"
    );
    assert_eq!(
        run(&["ra-game-wrap-ups", "762", "--account", OTHER, "list"], 0)["entries"],
        json!([])
    );
    assert_eq!(run(&["ra-goal", "762"], 0), goal_before);
    assert_eq!(
        run(&["ra-working-on", "762", "633", "list"], 0),
        working_on_before
    );

    let location = LibraryLocation::Explicit(database);
    let game = NonZeroU32::new(762).unwrap();
    let pending = "abc00000000000000000000000000000";
    run(&["ra-account", "select", OTHER], 0);
    assert!(matches!(
        location
            .ra_selected_game_wrap_up(PLAYER, game, FIRST_ID)
            .await,
        Err(Error::InvalidRaAccountIdentifier(_))
    ));
    assert!(matches!(
        location
            .ra_selected_game_wrap_ups(PLAYER, game, 10, None)
            .await,
        Err(Error::InvalidRaAccountIdentifier(_))
    ));
    assert!(matches!(
        location
            .save_selected_ra_game_wrap_up(PLAYER, game, pending, "Still private", "")
            .await,
        Err(Error::InvalidRaAccountIdentifier(_))
    ));
    assert!(
        location
            .ra_game_wrap_up(Some(PLAYER), game, pending)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        location
            .ra_game_wrap_up(Some(OTHER), game, pending)
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        location
            .ra_game_wrap_up(Some(PLAYER), game, FIRST_ID)
            .await
            .unwrap()
            .unwrap()
            .left_off,
        left
    );
    run(&["ra-account", "select", PLAYER], 0);
    let saved = location
        .save_selected_ra_game_wrap_up(PLAYER, game, pending, "Still private", "")
        .await
        .unwrap();
    assert!(saved.added);
    let repeated = location
        .save_selected_ra_game_wrap_up(PLAYER, game, pending, "Still private", "")
        .await
        .unwrap();
    assert!(!repeated.added);
    assert_eq!(saved.saved_at, repeated.saved_at);
    assert_eq!(
        location
            .ra_selected_game_wrap_ups(PLAYER, game, 10, None)
            .await
            .unwrap()
            .entries[0]
            .entry_id,
        pending
    );

    run(&["backup-workspace", "wrap-ups.sqlite3"], 0);
    fs::create_dir(file("restored")).unwrap();
    let preview = run(&["preview-restore", "wrap-ups.sqlite3", "restored"], 0);
    run(
        &[
            "restore-workspace",
            "wrap-ups.sqlite3",
            "restored",
            "--fingerprint",
            preview["fingerprint"].as_str().unwrap(),
        ],
        0,
    );
    let restored =
        |args: &[&str]| report(raden(&temp, "restored", args).output().unwrap(), 0).unwrap();
    assert_eq!(restored(&show), entry);
    assert_eq!(restored(&list), run(&list, 0));
    assert_eq!(restored(&["ra-goal", "762"]), goal_before);
    assert_eq!(
        restored(&["ra-working-on", "762", "633", "list"]),
        working_on_before
    );

    restored(&["backup-workspace", "preserved.sqlite3"]);
    run(
        &["ra-game-wrap-ups", "762", "save", "--left-off", "left.txt"],
        0,
    );
    run(&["backup-workspace", "incoming.sqlite3"], 0);
    let replacement = [
        "incoming.sqlite3",
        "restored",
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
    assert_eq!(restored(&list), run(&list, 0));
    assert_eq!(restored(&show), entry);
}

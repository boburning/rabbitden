use serde_json::{Value, json};
use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};
use std::process::Command;
use tempfile::TempDir;

#[tokio::test]
async fn pages_one_saved_capture_and_refuses_to_mix_captures() {
    const ACCOUNT: &str = "01ARZ3NDEKTSV4RRFFQ69G5FAV";
    const OTHER: &str = "01ARZ3NDEKTSV4RRFFQ69G5FAW";
    const CAPTURE: &str = "2026-01-01T00:00:00Z";
    const EARNED: &str = "2025-12-02 23:59:59";
    const HARDCORE: &str = "2025-12-03 10:00:00";
    let temp = TempDir::new().unwrap();
    let command = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args(["--data-dir", "live", "--json"])
            .args(args)
            .output()
            .unwrap()
    };
    let run = |args: &[&str]| {
        let output = command(args);
        assert!(output.status.success(), "{args:?} {output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    assert!(run(&["ra-game-progress", "42", "--account", ACCOUNT]).is_null());
    let options = SqliteConnectOptions::new().filename(temp.path().join("live/library.sqlite3"));
    let mut db = SqliteConnection::connect_with(&options).await.unwrap();
    let sha = "a".repeat(64);
    sqlx::query(
        "INSERT INTO ra_account_profiles VALUES
           (?, 'Player', 10, 20, 0, ?, ?, ?)",
    )
    .bind(ACCOUNT)
    .bind(format!(
        "https://retroachievements.org/API/API_GetUserProfile.php?u={ACCOUNT}"
    ))
    .bind(CAPTURE)
    .bind(&sha)
    .execute(&mut db)
    .await
    .unwrap();
    sqlx::query("INSERT INTO ra_account_selection VALUES (1, ?)")
        .bind(ACCOUNT)
        .execute(&mut db)
        .await
        .unwrap();
    for (account, game, details, published) in [
        (ACCOUNT, 42, 1, 3),
        (OTHER, 42, 1, 0),
        (ACCOUNT, 43, 1, 0),
        (ACCOUNT, 44, 0, 3),
    ] {
        sqlx::query(
            "INSERT INTO ra_account_game_progress VALUES
               (?, ?, 4, 'Fixture', ?, 0, 0, NULL, NULL, ?, ?, ?, ?)",
        )
        .bind(account)
        .bind(game)
        .bind(published)
        .bind(format!(
            "https://retroachievements.org/API/API_GetGameInfoAndUserProgress.php?g={game}&u={account}&a=1"
        ))
        .bind(CAPTURE)
        .bind(&sha)
        .bind(details)
        .execute(&mut db)
        .await
        .unwrap();
    }
    for (id, earned, hardcore) in [
        (40, Some(EARNED), Some(HARDCORE)),
        (10, None, None),
        (70, Some(EARNED), None),
    ] {
        sqlx::query(
            "INSERT INTO ra_account_achievement_progress
             (account_ulid, game_id, achievement_id, earned_at, hardcore_earned_at)
             VALUES (?, 42, ?, ?, ?)",
        )
        .bind(ACCOUNT)
        .bind(id)
        .bind(earned)
        .bind(hardcore)
        .execute(&mut db)
        .await
        .unwrap();
    }
    sqlx::query(
        "UPDATE ra_account_achievement_progress SET source_type = 'win_condition', source_title = 'The Last Gate'
         WHERE account_ulid = ? AND game_id = 42 AND achievement_id = 40",
    )
    .bind(ACCOUNT)
    .execute(&mut db)
    .await
    .unwrap();
    sqlx::query(
        "UPDATE ra_account_achievement_progress SET source_type = 'no_type'
         WHERE account_ulid = ? AND game_id = 42 AND achievement_id = 70",
    )
    .bind(ACCOUNT)
    .execute(&mut db)
    .await
    .unwrap();
    let typed = run(&["ra-achievement-progress", "42", "40"]);
    assert_eq!(typed["title"], "The Last Gate");
    assert_eq!(typed["achievementType"], "win_condition");
    assert_eq!(typed["earnedAt"], EARNED);
    assert_eq!(typed["hardcoreEarnedAt"], HARDCORE);
    let old = run(&["ra-achievement-progress", "42", "10"]);
    assert!(old["title"].is_null());
    assert!(old["achievementType"].is_null());

    let first = run(&["ra-achievement-progress-page", "42", "--page-size", "2"]);
    assert_eq!(first["state"], "captured");
    assert_eq!(first["accountUlid"], ACCOUNT);
    assert_eq!(first["source"]["fetchedAt"], CAPTURE);
    assert_eq!(first["source"]["responseSha256"], sha);
    assert_eq!(
        first["entries"],
        json!([
            {"achievementId": 10, "title": null, "earnedAt": null, "hardcoreEarnedAt": null, "achievementType": null},
            {"achievementId": 40, "title": "The Last Gate", "earnedAt": EARNED, "hardcoreEarnedAt": HARDCORE, "achievementType": "win_condition"}
        ])
    );
    let cursor = first["nextCursor"].as_str().unwrap();
    let second = run(&["ra-achievement-progress-page", "42", "--cursor", cursor]);
    assert_eq!(second["source"], first["source"]);
    assert_eq!(
        second["entries"],
        json!([{"achievementId": 70, "title": null, "earnedAt": EARNED, "hardcoreEarnedAt": null, "achievementType": "no_type"}])
    );
    assert!(second["nextCursor"].is_null());

    let empty = run(&["ra-achievement-progress-page", "43"]);
    assert_eq!(empty["state"], "captured");
    assert_eq!(empty["entries"], json!([]));
    assert!(empty["nextCursor"].is_null());
    assert_eq!(
        run(&["ra-achievement-progress-page", "44"])["state"],
        "snapshot_unavailable"
    );
    for different_scope in [
        vec!["ra-achievement-progress-page", "42", "--account", OTHER],
        vec!["ra-achievement-progress-page", "43"],
        vec!["ra-achievement-progress-page", "99"],
    ] {
        let changed = run(&[different_scope, vec!["--cursor", cursor]].concat());
        assert_eq!(changed["state"], "snapshot_changed");
        assert!(changed.get("entries").is_none());
    }
    sqlx::query("UPDATE ra_account_game_progress SET fetched_at = ? WHERE account_ulid = ?")
        .bind("2026-01-02T00:00:00Z")
        .bind(ACCOUNT)
        .execute(&mut db)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE ra_account_achievement_progress SET source_title = 'A Different Gate'
         WHERE account_ulid = ? AND game_id = 42 AND achievement_id = 40",
    )
    .bind(ACCOUNT)
    .execute(&mut db)
    .await
    .unwrap();
    let changed = run(&["ra-achievement-progress-page", "42", "--cursor", cursor]);
    assert_eq!(changed["state"], "snapshot_changed");
    assert!(changed.get("entries").is_none());
    let restarted = run(&["ra-achievement-progress-page", "42"]);
    assert_eq!(restarted["source"]["fetchedAt"], "2026-01-02T00:00:00Z");
    assert_eq!(restarted["entries"].as_array().unwrap().len(), 3);
    assert_eq!(restarted["entries"][1]["title"], "A Different Gate");
    assert_eq!(
        command(&["ra-achievement-progress-page", "42", "--cursor", "invalid"])
            .status
            .code(),
        Some(1)
    );
    assert!(
        !command(&["ra-achievement-progress-page", "42", "--page-size", "101"])
            .status
            .success()
    );
}

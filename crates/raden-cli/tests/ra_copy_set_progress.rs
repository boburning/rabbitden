use serde_json::{Value, json};
use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};
use std::{fs, process::Command};

#[tokio::test]
async fn reviews_only_the_indexed_owners_progress_for_the_chosen_saved_account() {
    const PLAYER: &str = "01ARZ3NDEKTSV4RRFFQ69G5FAV";
    const OTHER: &str = "01ARZ3NDEKTSV4RRFFQ69G5FAW";
    const STAMP: &str = "2026-01-01T00:00:00Z";
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let run = |arguments: &[&str], code| -> Value {
        let result = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(root)
            .args(["--data-dir", "workspace", "--json"])
            .args(arguments)
            .output()
            .unwrap();
        assert_eq!(
            result.status.code(),
            Some(code),
            "{arguments:?}: {result:?}"
        );
        serde_json::from_slice(&result.stdout).unwrap()
    };
    assert_eq!(
        run(&["ra-copy-set-progress", "unknown", "--system-id", "7"], 1)["error"]["code"],
        "filesystem_error"
    );
    assert!(!root.join("workspace").exists());

    let games = root.join("games");
    fs::create_dir(&games).unwrap();
    let source = games.join("synthetic.nes");
    let mut cartridge = vec![0; 16 + 16_384];
    cartridge[..5].copy_from_slice(b"NES\x1a\x01");
    fs::write(&source, &cartridge).unwrap();
    run(&["scan", "games"], 0);
    let inventory = run(&["library"], 0);
    let copy_id = inventory["entries"][0]["id"].as_str().unwrap();
    let report = ["ra-copy-set-progress", copy_id, "--system-id", "7"];
    let review = || run(&report, 0);
    assert_eq!(review()["state"], "ownership_unavailable");
    let identified = run(&["identify-ra-copy", copy_id, "--system-id", "7"], 0);
    let hash = identified["identity"]["observation"]["raHash"]
        .as_str()
        .unwrap();

    fs::write(
        root.join("listing.json"),
        json!({
            "formatVersion": 1, "systemId": 7, "pageGameId": 90,
            "sourceUrl": "https://retroachievements.org/game/90/hashes",
            "title": "Synthetic public listing page", "capturedAt": STAMP,
            "listedHashCount": 1, "hashes": [{"md5": hash, "labels": []}]
        })
        .to_string(),
    )
    .unwrap();
    run(&["import-ra-capture", "listing.json"], 0);
    let no_owner = review();
    assert_eq!(no_owner["state"], "ownership_unavailable");
    assert_eq!(no_owner["identity"]["listing"]["pageGameId"], 90);
    assert_eq!(no_owner["ownership"]["state"], "unknown");

    let owner = |id| {
        json!({
            "ID": id, "Title": "Synthetic indexed game", "ConsoleID": 7, "NumAchievements": 1,
            "DateModified": null, "ImageIcon": null, "Hashes": [hash]
        })
    };
    let import_index = |captured_at, response: Vec<Value>| {
        fs::write(
            root.join("index.json"),
            json!({
                "formatVersion": 1, "systemId": 7, "offset": 0, "requestedCount": 2,
                "receivedCount": response.len(), "statusCode": 200,
                "sourceUrl": "https://retroachievements.org/API/API_GetGameList.php?i=7&h=1&o=0&c=2",
                "capturedAt": captured_at, "response": response
            })
            .to_string(),
        )
        .unwrap();
        run(&["import-ra-game-index", "index.json"], 0)
    };
    import_index(STAMP, vec![owner(42)]);
    let signed_out = review();
    assert_eq!(signed_out["state"], "account_unavailable");
    assert_eq!(signed_out["identity"]["listing"]["pageGameId"], 90);
    assert_eq!(signed_out["ownership"]["game"]["gameId"], 42);
    assert!(signed_out.get("progress").is_none());

    let mut db = SqliteConnection::connect_with(
        &SqliteConnectOptions::new().filename(root.join("workspace/library.sqlite3")),
    )
    .await
    .unwrap();
    for account in [PLAYER, OTHER] {
        sqlx::query("INSERT INTO ra_account_profiles VALUES (?, 'Player', 1, 2, 0, ?, ?, ?)")
            .bind(account)
            .bind(format!(
                "https://retroachievements.org/API/API_GetUserProfile.php?u={account}"
            ))
            .bind(STAMP)
            .bind("a".repeat(64))
            .execute(&mut db)
            .await
            .unwrap();
    }
    run(&["ra-account", "select", PLAYER], 0);
    let no_catalog = review();
    assert_eq!(no_catalog["state"], "resolved");
    assert!(no_catalog["progress"]["catalog"].is_null());

    sqlx::query(
        "INSERT INTO ra_game_set_captures (game_id, captured_at, capture_sha256, set_count)
         VALUES (42, ?, ?, 1)",
    )
    .bind(STAMP)
    .bind("b".repeat(64))
    .execute(&mut db)
    .await
    .unwrap();
    sqlx::query("INSERT INTO ra_game_sets VALUES (42, 99, 'core', NULL, 1, NULL)")
        .execute(&mut db)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO ra_public_set_routes
         (game_id, set_id, backing_game_id, system_id, game_title, source_url, captured_at,
          page_sha256, memberships, published_achievement_ids)
         VALUES (42, 99, 42, 7, 'Synthetic game', ?, ?, ?, ?, '[1]')",
    )
    .bind("https://retroachievements.org/game/42?set=99")
    .bind(STAMP)
    .bind("c".repeat(64))
    .bind(
        json!([{"relationshipId": 1, "setId": 99, "sourceType": "core",
        "title": null, "publishedAchievements": 1}])
        .to_string(),
    )
    .execute(&mut db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO ra_account_game_progress
         (account_ulid, game_id, system_id, title, published_achievements, unlocked_achievements,
          hardcore_unlocks, award_kind, awarded_at, source_url, fetched_at, response_sha256,
          has_achievement_details)
         VALUES (?, 42, 7, 'Synthetic game', 1, 1, 0, 'beaten-softcore', ?, ?, ?, ?, 1)",
    )
    .bind(PLAYER)
    .bind(STAMP)
    .bind(format!(
        "https://retroachievements.org/API/API_GetGameInfoAndUserProgress.php?g=42&u={PLAYER}&a=1"
    ))
    .bind(STAMP)
    .bind("d".repeat(64))
    .execute(&mut db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO ra_account_achievement_progress
         (account_ulid, game_id, achievement_id, earned_at, source_title, source_type)
         VALUES (?, 42, 1, '2026-01-01 00:00:00', 'Synthetic achievement', 'win_condition')",
    )
    .bind(PLAYER)
    .execute(&mut db)
    .await
    .unwrap();
    db.close().await.unwrap();

    let revision = run(&["library-overview"], 0)["revision"].clone();
    let known = review();
    assert_eq!(known["state"], "resolved");
    assert_eq!(known["progress"], run(&["ra-game-set-progress", "42"], 0));
    assert_eq!(
        known["progress"]["catalog"]["sets"][0]["highestAward"],
        json!({"kind": "beaten_casual", "awardedAt": STAMP})
    );
    let explicit = run(&[report.as_slice(), &["--account", OTHER]].concat(), 0);
    assert_eq!(explicit["progress"]["accountUlid"], OTHER);
    assert_eq!(
        explicit["progress"]["catalog"]["sets"][0]["reason"],
        "progress_details_unavailable"
    );
    assert_eq!(review(), known);
    assert_eq!(run(&["library-overview"], 0)["revision"], revision);

    import_index("2026-01-02T00:00:00Z", vec![owner(42), owner(43)]);
    let competing = review();
    assert_eq!(competing["ownership"]["state"], "multiple_games");
    assert_eq!(competing["state"], "ownership_unavailable");
    assert!(competing.get("progress").is_none());

    cartridge[16] = 42;
    fs::write(&source, cartridge).unwrap();
    run(&["scan", "games"], 0);
    let changed = review();
    assert_eq!(changed["identity"]["state"], "copy_changed");
    assert_eq!(changed["state"], "ownership_unavailable");
    assert!(changed.get("progress").is_none());
}

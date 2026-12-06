use rabbitden_core::{Error, LibraryLocation, PlayMode, RaPlayerGoalKind, RaPlayerGoalSave};
use serde_json::{Value, json};
use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};
use std::{fs, num::NonZeroU32, process::Command};
use tempfile::TempDir;

#[tokio::test]
async fn retains_exact_goals_and_unavailable_targets_across_workspace_recovery() {
    const PLAYER: &str = "01ARZ3NDEKTSV4RRFFQ69G5FAV";
    const OTHER: &str = "01ARZ3NDEKTSV4RRFFQ69G5FAW";
    let temp = TempDir::new().unwrap();
    let run = |args: &[&str], expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args(["--data-dir", "workspace", "--json"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected), "{args:?} {output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    assert_eq!(run(&["ra-goals"], 1)["error"]["code"], "filesystem_error");
    assert!(!temp.path().join("workspace").exists());
    run(&["set-launch-mode", "hardcore", "--game-id", "42"], 0);
    let mut db = SqliteConnection::connect_with(
        &SqliteConnectOptions::new().filename(temp.path().join("workspace/library.sqlite3")),
    )
    .await
    .unwrap();
    for (account, name) in [(PLAYER, "Player"), (OTHER, "Different player")] {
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
    for (system, game, title) in [
        (4, 42, "Known Game"),
        (4, 43, "One Conflicting Title"),
        (5, 43, "Another Conflicting Title"),
    ] {
        sqlx::query(
            "INSERT INTO ra_game_index
              (system_id, game_id, title, published_achievements, source_url, captured_at, capture_sha256, row_sha256)
             VALUES (?, ?, ?, 2, 'https://retroachievements.org/', '2026-01-01T00:00:00Z', ?, ?)",
        )
        .bind(system)
        .bind(game)
        .bind(title)
        .bind("a".repeat(64))
        .bind("b".repeat(64))
        .execute(&mut db)
        .await
        .unwrap();
    }
    db.close().await.unwrap();
    assert_eq!(
        run(&["ra-goals"], 1)["error"]["code"],
        "invalid_ra_account_identifier"
    );
    assert_eq!(
        run(&["ra-goals", "--account", PLAYER], 0)["goals"],
        json!([])
    );
    let mut db = SqliteConnection::connect_with(
        &SqliteConnectOptions::new().filename(temp.path().join("workspace/library.sqlite3")),
    )
    .await
    .unwrap();
    for damaged in ["not-a-ulid", &PLAYER.to_ascii_lowercase()] {
        sqlx::query(
            "INSERT INTO ra_account_profiles VALUES (?, 'Invalid profile', 1, 2, 0, ?, ?, ?)",
        )
        .bind(damaged)
        .bind("https://retroachievements.org/API/API_GetUserProfile.php?u=Example")
        .bind("2026-01-01T00:00:00Z")
        .bind("a".repeat(64))
        .execute(&mut db)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO ra_account_selection VALUES (1, ?)
             ON CONFLICT(singleton) DO UPDATE SET account_ulid = excluded.account_ulid",
        )
        .bind(damaged)
        .execute(&mut db)
        .await
        .unwrap();
        assert_eq!(
            run(&["ra-goals"], 1)["error"]["code"],
            "invalid_stored_data"
        );
    }
    db.close().await.unwrap();
    run(&["ra-account", "select", PLAYER], 0);

    let import = |game, captured_at, sets: &[(u32, &str, u32)]| {
        let links: Vec<_> = sets
            .iter()
            .map(|(id, _, _)| json!({"type": "achievement-sets", "id": id.to_string()}))
            .collect();
        let rows: Vec<_> = sets.iter().map(|(id, kind, published)| {
            json!({"type": "achievement-sets", "id": id.to_string(),
                   "attributes": {"title": null, "updatedAt": null, "achievementsPublished": published,
                                  "types": [{"gameId": game, "type": kind}]}})
        }).collect();
        let capture = json!({
            "formatVersion": 1, "gameId": game, "statusCode": 200, "capturedAt": captured_at,
            "sourceUrl": format!("https://retroachievements.org/api/v2/games/{game}?include=achievementSets"),
            "response": {
                "data": {"type": "games", "id": format!("{game}"), "relationships": {"achievementSets": {"data": links}}},
                "included": rows
            }
        });
        fs::write(
            temp.path().join("sets.json"),
            serde_json::to_vec(&capture).unwrap(),
        )
        .unwrap();
        run(&["import-ra-game-sets", "sets.json"], 0);
    };
    import(
        42,
        "2026-01-02T00:00:00Z",
        &[
            (101, "core", 2),
            (102, "challenge", 3),
            (103, "will_be_bonus", 1),
            (104, "bonus", 0),
        ],
    );
    import(43, "2026-01-02T00:00:00Z", &[(201, "core", 2)]);
    let goal = ["ra-goal", "42"];
    assert!(run(&goal, 0).is_null());
    let launch_mode = ["launch-mode", "--game-id", "42"];
    let before_mode = run(&launch_mode, 0);
    let subset = ["ra-subset-choice", PLAYER, "42", "102"];
    let before_subset = run(&subset, 0);
    let first = run(&["ra-goal", "42", "beat", "101", "--mode", "casual"], 0)["goal"].clone();
    assert_eq!(first["accountUlid"], PLAYER);
    assert_eq!(first["setId"], 101);
    assert_eq!(first["kind"], "beat");
    assert_eq!(first["mode"], "casual");
    assert_eq!(first["targetAvailable"], true);
    let other_lookup = ["ra-goal", "42", "--account", OTHER];
    let other = run(&["ra-goal", "42", "--account", OTHER, "master", "102"], 0)["goal"].clone();
    assert_eq!(other["kind"], "master");
    assert_eq!(other["mode"], "hardcore");
    assert_eq!(run(&goal, 0), first);
    assert_eq!(run(&other_lookup, 0), other);
    assert_eq!(run(&launch_mode, 0), before_mode);
    assert_eq!(run(&subset, 0), before_subset);

    let library = LibraryLocation::Explicit(temp.path().join("workspace/library.sqlite3"))
        .open()
        .await
        .unwrap();
    let game_id = NonZeroU32::new(42).unwrap();
    let challenge = NonZeroU32::new(102).unwrap();
    run(&["ra-account", "select", OTHER], 0);
    assert!(matches!(
        library
            .save_selected_ra_player_goal(
                PLAYER,
                game_id,
                challenge,
                RaPlayerGoalKind::Master,
                PlayMode::Hardcore,
            )
            .await,
        Err(Error::InvalidRaAccountIdentifier(_))
    ));
    assert_eq!(run(&["ra-goal", "42", "--account", PLAYER], 0), first);
    assert!(matches!(
        library
            .save_selected_ra_player_goal(
                OTHER,
                game_id,
                challenge,
                RaPlayerGoalKind::Master,
                PlayMode::Hardcore,
            )
            .await,
        Ok(RaPlayerGoalSave::Saved { .. })
    ));
    drop(library);
    run(&["ra-account", "select", PLAYER], 0);
    let second = run(&["ra-goal", "43", "master", "201"], 0)["goal"].clone();
    let mut named = first.clone();
    named["title"] = json!("Known Game");
    let mut ambiguous = second;
    ambiguous["title"] = Value::Null;
    let mut other_entry = other;
    other_entry["title"] = json!("Known Game");
    assert_eq!(
        run(&["ra-goals", "--limit", "1"], 0),
        json!({"accountUlid": PLAYER, "goals": [named], "nextAfterGameId": 42})
    );
    assert_eq!(
        run(&["ra-goals", "--limit", "1", "--after", "42"], 0),
        json!({"accountUlid": PLAYER, "goals": [ambiguous], "nextAfterGameId": null})
    );
    assert_eq!(
        run(&["ra-goals", "--limit", "1", "--after", "43"], 0)["goals"],
        json!([])
    );
    assert_eq!(
        run(&["ra-goals", "--account", OTHER], 0),
        json!({"accountUlid": OTHER, "goals": [other_entry], "nextAfterGameId": null})
    );

    for unavailable in ["103", "104", "201"] {
        assert_eq!(
            run(&["ra-goal", "42", "complete", unavailable], 1)["state"],
            "target_unavailable"
        );
        assert_eq!(run(&goal, 0), first);
    }

    run(&["backup-workspace", "incoming.sqlite3"], 0);
    let current = run(&["ra-goal", "42", "complete", "102"], 0)["goal"].clone();
    assert_eq!(current["kind"], "complete");
    assert_eq!(current["mode"], "casual");
    import(42, "2026-01-03T00:00:00Z", &[(101, "core", 2)]);
    let withdrawn = run(&goal, 0);
    assert_eq!(withdrawn["setId"], 102);
    assert_eq!(withdrawn["targetAvailable"], false);
    assert_eq!(withdrawn["kind"], "complete");
    assert_eq!(run(&["ra-goals"], 0)["goals"][0]["targetAvailable"], false);
    import(
        42,
        "2026-01-04T00:00:00Z",
        &[(101, "core", 2), (102, "challenge", 3)],
    );
    assert_eq!(run(&goal, 0), current);
    assert_eq!(run(&["ra-goals"], 0)["goals"][0]["targetAvailable"], true);
    import(42, "2026-01-05T00:00:00Z", &[(101, "core", 2)]);
    assert_eq!(run(&goal, 0), withdrawn);
    run(&["backup-workspace", "preserved.sqlite3"], 0);
    let replacement = [
        "incoming.sqlite3",
        "workspace",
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
    assert_eq!(run(&goal, 0), first);
    assert_eq!(run(&["ra-goals"], 0)["goals"][0]["targetAvailable"], true);
    let undo = [
        "preserved.sqlite3",
        "workspace",
        "--installed-backup",
        "incoming.sqlite3",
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
    assert_eq!(run(&goal, 0), withdrawn);
    assert_eq!(run(&["ra-goal", "42", "clear"], 0), true);
    assert!(run(&goal, 0).is_null());
    assert_eq!(run(&["ra-goal", "42", "clear"], 0), false);
    assert_eq!(run(&other_lookup, 0)["setId"], 102);
}

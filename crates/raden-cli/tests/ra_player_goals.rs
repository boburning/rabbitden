use rabbitden_core::{
    Error, LibraryLocation, PlayMode, RaPlayerGoalClear, RaPlayerGoalKind, RaPlayerGoalSave,
};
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
        (4, 44, "Known Game: 100%_"),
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
    let location = LibraryLocation::Explicit(temp.path().join("workspace/library.sqlite3"));
    let selected_page = location
        .ra_selected_player_goal_page(PLAYER, None, 1, None)
        .await
        .unwrap();
    assert_eq!(
        serde_json::to_value(selected_page).unwrap(),
        run(&["ra-goals", "--limit", "1"], 0)
    );
    assert!(matches!(
        location
            .ra_selected_player_goal_page(OTHER, None, 1, Some("known"))
            .await,
        Err(Error::InvalidRaAccountIdentifier(_))
    ));

    let selected_matches = location
        .ra_selected_player_goal_page(PLAYER, None, 10, Some("known"))
        .await
        .unwrap();
    assert_eq!(
        serde_json::to_value(selected_matches).unwrap(),
        run(&["ra-goals", "--query", "known"], 0)
    );

    let mut db = SqliteConnection::connect_with(
        &SqliteConnectOptions::new().filename(temp.path().join("workspace/library.sqlite3")),
    )
    .await
    .unwrap();
    for (profile, game) in [(PLAYER, 44), (OTHER, 45)] {
        sqlx::query("INSERT INTO ra_player_goals VALUES (?, ?, 999, 'complete', 'casual')")
            .bind(profile)
            .bind(game)
            .execute(&mut db)
            .await
            .unwrap();
    }
    let page = run(
        &["ra-goals", "--query", "  kNoWn GaMe  ", "--limit", "1"],
        0,
    );
    assert_eq!(
        page,
        json!({"accountUlid": PLAYER, "goals": [named], "nextAfterGameId": 42})
    );
    let page = run(
        &[
            "ra-goals",
            "--query",
            "known game",
            "--limit",
            "1",
            "--after",
            "42",
        ],
        0,
    );
    assert_eq!(page["goals"][0]["title"], "Known Game: 100%_");
    assert_eq!(page["goals"][0]["gameId"], 44);
    assert_eq!(page["goals"][0]["targetAvailable"], false);
    assert!(page["nextAfterGameId"].is_null());
    assert_eq!(run(&["ra-goals", "--query", "%_"], 0), page);
    assert_eq!(
        run(&["ra-goals", "--query", "43"], 0)["goals"],
        json!([ambiguous])
    );
    assert_eq!(
        run(&["ra-goals", "--query", "Conflicting Title"], 0)["goals"],
        json!([])
    );
    assert_eq!(run(&["ra-goals", "--query", "45"], 0)["goals"], json!([]));
    assert_eq!(
        run(&["ra-goals", "--query", "45", "--account", OTHER], 0)["goals"][0]["gameId"],
        45
    );
    assert_eq!(
        run(&["ra-goals", "--query", "   "], 0),
        run(&["ra-goals"], 0)
    );
    sqlx::query("DELETE FROM ra_player_goals WHERE game_id IN (44, 45)")
        .execute(&mut db)
        .await
        .unwrap();
    db.close().await.unwrap();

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
    let withdrawn_subset = run(&subset, 0);
    let library = location.open().await.unwrap();
    let base_set = NonZeroU32::new(101).unwrap();
    assert!(matches!(
        library
            .clear_selected_ra_player_goal(
                PLAYER,
                game_id,
                base_set,
                RaPlayerGoalKind::Beat,
                PlayMode::Casual,
            )
            .await
            .unwrap(),
        RaPlayerGoalClear::GoalChanged
    ));
    run(&["ra-account", "select", OTHER], 0);
    assert!(matches!(
        library
            .clear_selected_ra_player_goal(
                PLAYER,
                game_id,
                challenge,
                RaPlayerGoalKind::Complete,
                PlayMode::Casual,
            )
            .await,
        Err(Error::InvalidRaAccountIdentifier(_))
    ));
    run(&["ra-account", "select", PLAYER], 0);
    assert_eq!(run(&goal, 0), withdrawn);
    assert!(matches!(
        library
            .clear_selected_ra_player_goal(
                PLAYER,
                game_id,
                challenge,
                RaPlayerGoalKind::Complete,
                PlayMode::Casual,
            )
            .await
            .unwrap(),
        RaPlayerGoalClear::Cleared
    ));
    assert!(matches!(
        library
            .clear_selected_ra_player_goal(
                PLAYER,
                game_id,
                challenge,
                RaPlayerGoalKind::Complete,
                PlayMode::Casual,
            )
            .await
            .unwrap(),
        RaPlayerGoalClear::AlreadyClear
    ));
    drop(library);
    assert!(run(&goal, 0).is_null());
    assert_eq!(run(&["ra-goals"], 0)["goals"], json!([ambiguous]));
    assert_eq!(run(&launch_mode, 0), before_mode);
    assert_eq!(run(&subset, 0), withdrawn_subset);

    run(&["ra-goal", "42", "beat", "101", "--mode", "casual"], 0);
    assert_eq!(run(&["ra-goal", "42", "clear"], 0), true);
    assert!(run(&goal, 0).is_null());
    assert_eq!(run(&["ra-goal", "42", "clear"], 0), false);
    assert_eq!(run(&other_lookup, 0)["setId"], 102);
}

#[tokio::test]
async fn assesses_remaining_against_exact_set_and_profile_progress() {
    const PLAYER: &str = "01ARZ3NDEKTSV4RRFFQ69G5FAV";
    const OTHER: &str = "01ARZ3NDEKTSV4RRFFQ69G5FAW";
    const STAMP: &str = "2026-01-01T00:00:00Z";
    const EARNED: &str = "2026-01-01 00:00:00";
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
    let assess = || run(&["ra-goal", "42", "remaining"], 0);
    let set_progress = || run(&["ra-game-set-progress", "42"], 0);
    assert_eq!(
        run(&["ra-goal", "42", "remaining"], 1)["error"]["code"],
        "filesystem_error"
    );
    assert!(!temp.path().join("workspace").exists());
    assert_eq!(
        run(&["ra-game-set-progress", "42"], 1)["error"]["code"],
        "filesystem_error"
    );
    assert!(!temp.path().join("workspace").exists());
    run(&["set-launch-mode", "hardcore", "--game-id", "42"], 0);
    let mut db = SqliteConnection::connect_with(
        &SqliteConnectOptions::new().filename(temp.path().join("workspace/library.sqlite3")),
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
    assert_eq!(assess(), json!({"state": "no_goal"}));
    assert!(set_progress()["catalog"].is_null());
    sqlx::query("INSERT INTO ra_game_set_captures (game_id, captured_at, capture_sha256, set_count) VALUES (42, ?, ?, 4)")
        .bind(STAMP)
        .bind("b".repeat(64))
        .execute(&mut db)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO ra_game_sets VALUES (42, 99, 'core', NULL, 4, NULL),
         (42, 101, 'bonus', NULL, 4, NULL), (42, 102, 'challenge', NULL, 1, NULL),
         (42, 103, 'specialty', NULL, 0, NULL)",
    )
    .execute(&mut db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO ra_public_set_routes
         (game_id, set_id, backing_game_id, system_id, game_title, source_url, captured_at,
          page_sha256, memberships, published_achievement_ids)
         VALUES (42, ?, ?, 4, 'Synthetic game', ?, ?, ?, ?, ?)",
    )
    .bind(103)
    .bind(44)
    .bind("https://retroachievements.org/game/42?set=103")
    .bind(STAMP)
    .bind("f".repeat(64))
    .bind(
        json!([{"relationshipId": 3, "setId": 103, "sourceType": "specialty",
            "title": null, "publishedAchievements": 0}])
        .to_string(),
    )
    .bind("[]")
    .execute(&mut db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO ra_public_set_routes
         (game_id, set_id, backing_game_id, system_id, game_title, source_url, captured_at,
          page_sha256, memberships, published_achievement_ids)
         VALUES (42, 102, 45, 4, 'Synthetic game', ?, ?, ?, ?, NULL)",
    )
    .bind("https://retroachievements.org/game/42?set=102")
    .bind(STAMP)
    .bind("1".repeat(64))
    .bind(
        json!([{"relationshipId": 4, "setId": 102, "sourceType": "challenge",
            "title": null, "publishedAchievements": 1}])
        .to_string(),
    )
    .execute(&mut db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO ra_account_game_progress
         (account_ulid, game_id, system_id, title, published_achievements, unlocked_achievements,
          hardcore_unlocks, source_url, fetched_at, response_sha256, has_achievement_details)
         VALUES (?, 44, 4, 'Synthetic empty set', 0, 0, 0, ?, ?, ?, 1)",
    )
    .bind(PLAYER)
    .bind(format!(
        "https://retroachievements.org/API/API_GetGameInfoAndUserProgress.php?g=44&u={PLAYER}&a=1"
    ))
    .bind(STAMP)
    .bind("0".repeat(64))
    .execute(&mut db)
    .await
    .unwrap();
    run(&["ra-goal", "42", "beat", "101", "--mode", "casual"], 0);
    assert_eq!(assess()["reason"], "published_membership_unavailable");

    let memberships = json!([{
        "relationshipId": 1, "setId": 101, "sourceType": "bonus",
        "title": null, "publishedAchievements": 4
    }]);
    sqlx::query(
        "INSERT INTO ra_public_set_routes
         (game_id, set_id, backing_game_id, system_id, game_title, source_url, captured_at,
          page_sha256, memberships, published_achievement_ids)
         VALUES (42, 101, 43, 4, 'Synthetic game', ?, ?, ?, ?, '[1,2,3,4]')",
    )
    .bind("https://retroachievements.org/game/42?set=101")
    .bind(STAMP)
    .bind("c".repeat(64))
    .bind(memberships.to_string())
    .execute(&mut db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO ra_public_set_routes
         (game_id, set_id, backing_game_id, system_id, game_title, source_url, captured_at,
          page_sha256, memberships, published_achievement_ids)
         VALUES (42, 99, 42, 4, 'Synthetic game', ?, ?, ?, ?, '[1,2,3,4]')",
    )
    .bind("https://retroachievements.org/game/42?set=99")
    .bind(STAMP)
    .bind("e".repeat(64))
    .bind(
        json!([{"relationshipId": 2, "setId": 99, "sourceType": "core",
            "title": null, "publishedAchievements": 4}])
        .to_string(),
    )
    .execute(&mut db)
    .await
    .unwrap();
    // The parent game has a full matching capture. Only the linked backing game qualifies.
    for game_id in [42, 43] {
        sqlx::query(
            "INSERT INTO ra_account_game_progress
             (account_ulid, game_id, system_id, title, published_achievements, unlocked_achievements,
              hardcore_unlocks, award_kind, awarded_at, source_url, fetched_at, response_sha256,
              has_achievement_details)
             VALUES (?, ?, 4, 'Synthetic game', 4, 3, 1, ?, ?, ?, ?, ?, 1)",
        )
        .bind(PLAYER)
        .bind(game_id)
        .bind(if game_id == 42 {
            "beaten-hardcore"
        } else {
            "beaten-softcore"
        })
        .bind(STAMP)
        .bind(format!(
            "https://retroachievements.org/API/API_GetGameInfoAndUserProgress.php?g={game_id}&u={PLAYER}&a=1"
        ))
        .bind(STAMP)
        .bind("d".repeat(64))
        .execute(&mut db)
        .await
        .unwrap();
        for (id, kind, earned, hardcore) in [
            (1, "progression", Some(EARNED), Some(EARNED)),
            (2, "win_condition", Some(EARNED), None),
            (3, "win_condition", None, None),
            (
                if game_id == 42 { 4 } else { 5 },
                "no_type",
                Some(EARNED),
                None,
            ),
        ] {
            sqlx::query(
                "INSERT INTO ra_account_achievement_progress
                 (account_ulid, game_id, achievement_id, earned_at, hardcore_earned_at, source_title, source_type)
                 VALUES (?, ?, ?, ?, ?, 'Synthetic achievement', ?)",
            )
            .bind(PLAYER)
            .bind(game_id)
            .bind(id)
            .bind(earned)
            .bind(hardcore)
            .bind(kind)
            .execute(&mut db)
            .await
            .unwrap();
        }
        if game_id == 42 {
            assert_eq!(assess()["reason"], "progress_details_unavailable");
        }
    }
    sqlx::query(
        "UPDATE ra_public_set_routes SET backing_game_id = 42 WHERE game_id = 42 AND set_id = 101",
    )
    .execute(&mut db)
    .await
    .unwrap();
    let fallback = assess();
    assert_eq!(fallback["reason"], "backing_game_unavailable");
    assert!(fallback["setEvidence"]["backingGameId"].is_null());
    assert_eq!(fallback["setEvidence"]["capturedAt"], STAMP);
    sqlx::query(
        "UPDATE ra_public_set_routes SET backing_game_id = 43 WHERE game_id = 42 AND set_id = 101",
    )
    .execute(&mut db)
    .await
    .unwrap();

    sqlx::query(
        "UPDATE ra_account_game_progress SET has_achievement_details = 0 WHERE game_id = 43",
    )
    .execute(&mut db)
    .await
    .unwrap();
    let summary = assess();
    assert_eq!(summary["reason"], "progress_details_unavailable");
    assert_eq!(summary["progressSource"]["fetchedAt"], STAMP);
    sqlx::query(
        "UPDATE ra_account_game_progress SET has_achievement_details = 1 WHERE game_id = 43",
    )
    .execute(&mut db)
    .await
    .unwrap();
    assert_eq!(assess()["reason"], "published_membership_mismatch");
    let review = set_progress();
    assert_eq!(review["accountUlid"], PLAYER);
    assert_eq!(review["catalog"]["captureSha256"], "b".repeat(64));
    let sets = review["catalog"]["sets"].as_array().unwrap();
    assert_eq!(sets.len(), 4);
    assert_eq!(sets[0]["setId"], 99);
    assert_eq!(sets[0]["state"], "captured");
    assert_eq!(sets[0]["unlockedAchievements"], 3);
    assert_eq!(sets[0]["hardcoreUnlocks"], 1);
    assert_eq!(sets[0]["capturedPublishedTotal"], 4);
    assert_eq!(sets[0]["setEvidence"]["backingGameId"], 42);
    assert_eq!(
        sets[0]["highestAward"],
        json!({"kind": "beaten_hardcore", "awardedAt": STAMP})
    );
    assert_eq!(sets[1]["setId"], 101);
    assert_eq!(sets[1]["reason"], "published_membership_mismatch");
    assert!(sets[1].get("unlockedAchievements").is_none());
    assert!(sets[1].get("highestAward").is_none());
    assert_eq!(sets[1]["setEvidence"]["backingGameId"], 43);
    assert_eq!(sets[2]["setId"], 102);
    assert_eq!(sets[2]["reason"], "published_membership_unavailable");
    assert_eq!(sets[2]["setEvidence"]["backingGameId"], 45);
    assert!(sets[2]["progressSource"].is_null());
    assert_eq!(sets[3]["setId"], 103);
    assert_eq!(sets[3]["state"], "captured");
    assert_eq!(sets[3]["capturedPublishedTotal"], 0);
    assert_eq!(sets[3]["unlockedAchievements"], 0);
    assert_eq!(sets[3]["hardcoreUnlocks"], 0);
    assert_eq!(sets[3]["setEvidence"]["backingGameId"], 44);
    assert_eq!(sets[3]["progressSource"]["responseSha256"], "0".repeat(64));
    assert_eq!(sets[3].get("highestAward"), Some(&Value::Null));
    sqlx::query("UPDATE ra_account_achievement_progress SET achievement_id = 4 WHERE game_id = 43 AND achievement_id = 5")
        .execute(&mut db).await.unwrap();

    let result = assess();
    assert_eq!(result["state"], "assessed");
    assert_eq!(result["goal"]["mode"], "casual");
    assert_eq!(result["remainingRequired"], 0);
    assert_eq!(result["requirementsMet"], true);
    assert_eq!(result["setEvidence"]["backingGameId"], 43);
    assert_eq!(result["setEvidence"]["capturedAt"], STAMP);
    assert_eq!(result["progressSource"]["fetchedAt"], STAMP);
    let reviewed = set_progress();
    let linked = &reviewed["catalog"]["sets"][1];
    assert_eq!(linked["state"], "captured");
    assert_eq!(linked["unlockedAchievements"], 3);
    assert_eq!(linked["hardcoreUnlocks"], 1);
    assert_eq!(
        linked["highestAward"],
        json!({"kind": "beaten_casual", "awardedAt": STAMP})
    );
    assert_eq!(linked["setEvidence"], result["setEvidence"]);
    assert_eq!(linked["progressSource"], result["progressSource"]);
    let other = run(&["ra-game-set-progress", "42", "--account", OTHER], 0);
    assert_eq!(other["accountUlid"], OTHER);
    assert_eq!(
        other["catalog"]["sets"][0]["reason"],
        "progress_details_unavailable"
    );
    assert_eq!(
        other["catalog"]["sets"][1]["reason"],
        "progress_details_unavailable"
    );
    assert!(other["catalog"]["sets"][1].get("highestAward").is_none());
    sqlx::query(
        "INSERT INTO ra_account_game_progress
         (account_ulid, game_id, system_id, title, published_achievements, unlocked_achievements,
          hardcore_unlocks, source_url, fetched_at, response_sha256, has_achievement_details)
         SELECT ?, game_id, system_id, title, published_achievements, unlocked_achievements,
                hardcore_unlocks, ?, fetched_at, ?, has_achievement_details
         FROM ra_account_game_progress WHERE account_ulid = ? AND game_id = 43",
    )
    .bind(OTHER)
    .bind(format!(
        "https://retroachievements.org/API/API_GetGameInfoAndUserProgress.php?g=43&u={OTHER}&a=1"
    ))
    .bind("1".repeat(64))
    .bind(PLAYER)
    .execute(&mut db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO ra_account_achievement_progress
         (account_ulid, game_id, achievement_id, earned_at, hardcore_earned_at, source_title,
          source_type)
         SELECT ?, game_id, achievement_id, earned_at, hardcore_earned_at, source_title, source_type
         FROM ra_account_achievement_progress WHERE account_ulid = ? AND game_id = 43",
    )
    .bind(OTHER)
    .bind(PLAYER)
    .execute(&mut db)
    .await
    .unwrap();
    let other = run(&["ra-game-set-progress", "42", "--account", OTHER], 0);
    let other_set = &other["catalog"]["sets"][1];
    assert_eq!(other_set["state"], "captured");
    assert_eq!(other_set.get("highestAward"), Some(&Value::Null));
    assert_eq!(
        other_set["progressSource"]["responseSha256"],
        "1".repeat(64)
    );
    let text = Command::new(env!("CARGO_BIN_EXE_raden"))
        .current_dir(temp.path())
        .args(["--data-dir", "workspace", "ra-game-set-progress", "42"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let text = String::from_utf8(text.stdout).unwrap();
    assert!(text.contains("Beaten (Hardcore) as the highest award"));
    assert!(text.contains("Beaten (Casual) as the highest award"));
    assert!(text.contains("No award reported in this saved capture."));
    assert!(
        result["progressSource"]["sourceUrl"]
            .as_str()
            .unwrap()
            .contains("g=43&")
    );
    assert_eq!(
        run(&["ra-goal", "42", "--account", OTHER, "remaining"], 0),
        json!({"state": "no_goal"})
    );

    sqlx::query(
        "UPDATE ra_game_sets SET published_achievements = 5 WHERE game_id = 42 AND set_id = 101",
    )
    .execute(&mut db)
    .await
    .unwrap();
    sqlx::query(
        "UPDATE ra_game_set_captures SET captured_at = '2025-12-31T23:59:59Z' WHERE game_id = 42",
    )
    .execute(&mut db)
    .await
    .unwrap();
    assert_eq!(assess()["state"], "assessed");
    sqlx::query(
        "UPDATE ra_game_set_captures SET captured_at = '2026-01-02T00:00:00Z' WHERE game_id = 42",
    )
    .execute(&mut db)
    .await
    .unwrap();
    assert_eq!(assess()["reason"], "published_catalog_mismatch");
    assert_eq!(
        set_progress()["catalog"]["sets"][1]["reason"],
        "published_catalog_mismatch"
    );
    sqlx::query(
        "UPDATE ra_game_sets SET published_achievements = 4 WHERE game_id = 42 AND set_id = 101",
    )
    .execute(&mut db)
    .await
    .unwrap();

    run(&["ra-goal", "42", "beat", "101", "--mode", "hardcore"], 0);
    let result = assess();
    assert_eq!(result["remainingRequired"], 0);
    assert_eq!(result["winConditionRemaining"], true);
    assert_eq!(result["requirementsMet"], false);
    run(&["ra-goal", "42", "complete", "101"], 0);
    assert_eq!(assess()["remainingRequired"], 1);
    run(&["ra-goal", "42", "master", "101"], 0);
    assert_eq!(assess()["remainingRequired"], 3);
    sqlx::query("UPDATE ra_account_game_progress SET hardcore_unlocks = 2 WHERE game_id = 43")
        .execute(&mut db)
        .await
        .unwrap();
    assert_eq!(assess()["reason"], "unlock_counts_mismatch");
    sqlx::query("UPDATE ra_account_game_progress SET hardcore_unlocks = 1 WHERE game_id = 43")
        .execute(&mut db)
        .await
        .unwrap();
    run(&["ra-goal", "42", "beat", "101", "--mode", "casual"], 0);
    sqlx::query("UPDATE ra_account_achievement_progress SET source_type = NULL WHERE game_id = 43 AND achievement_id = 4")
        .execute(&mut db).await.unwrap();
    assert_eq!(assess()["reason"], "achievement_types_unavailable");
    sqlx::query(
        "UPDATE ra_account_achievement_progress SET source_type = 'no_type' WHERE game_id = 43",
    )
    .execute(&mut db)
    .await
    .unwrap();
    assert_eq!(assess()["reason"], "no_beat_requirements");
    sqlx::query(
        "UPDATE ra_game_sets SET published_achievements = 0 WHERE game_id = 42 AND set_id = 101",
    )
    .execute(&mut db)
    .await
    .unwrap();
    assert_eq!(assess()["reason"], "target_unavailable");
    sqlx::query(
        "UPDATE ra_game_sets SET published_achievements = 1 WHERE game_id = 42 AND set_id = 103",
    )
    .execute(&mut db)
    .await
    .unwrap();
    run(&["ra-goal", "42", "complete", "103"], 0);
    assert_eq!(assess()["reason"], "published_membership_unavailable");
}

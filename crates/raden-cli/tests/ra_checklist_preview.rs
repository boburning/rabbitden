use serde_json::{Value, json};
use std::process::Command;

#[test]
fn qualifies_an_achievement_checklist_against_only_the_saved_set() {
    let temp = tempfile::tempdir().unwrap();
    let workspace = temp.path().join("unused");
    let capture = temp.path().join("set.html");
    let link = "https://retroachievements.org/user/Example/achievement-checklist?list=First:42,8,42%7CLater:9,8";
    let write = |count, achievements: Value| {
        let page = json!({
            "component": "game/[game]",
            "url": "/game/81?set=789",
            "props": {
                "game": {
                    "id":81, "title":"Fixture", "system":{"id":4,"name":"Game Boy"},
                    "achievementsPublished": 6, "releases": [],
                    "gameAchievementSets": [{
                        "id":456,
                        "achievementSet":{"id":789,"achievementsPublished":count,"achievements":achievements}
                    }]
                },
                "backingGame":{"id":193}, "initialView":"achievements",
                "isViewingPublishedAchievements":true, "targetAchievementSetId":789,
                "selectableGameAchievementSets":[
                    {"id":456,"type":"bonus","achievementSet":{"id":789,"achievementsPublished":count}}
                ]
            }
        });
        std::fs::write(&capture, format!(
            r#"<head><link rel="canonical" href="https://retroachievements.org/game/81">
            <link rel="canonical" href="https://retroachievements.org/game/81?set=789" data-inertia></head>
            <script data-page="app" type="application/json">{page}</script>"#
        )).unwrap();
    };
    let run = |url: &str, extra: &[&str], structured| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_raden"));
        command.arg("--data-dir").arg(&workspace);
        if structured {
            command.arg("--json");
        }
        command
            .args(["preview-ra-checklist", url])
            .args(extra)
            .output()
            .unwrap()
    };
    let path = capture.to_str().unwrap();
    let source = [
        "--saved-set-page",
        path,
        "--captured-at",
        "2026-01-01T00:00:00Z",
    ];
    write(
        3,
        json!([{"id":9},{"id":42,"title":"ignored-spoiler"},{"id":7}]),
    );
    let expected = run(link, &[], true);
    assert!(expected.status.success(), "{expected:?}");
    let expected: Value = serde_json::from_slice(&expected.stdout).unwrap();
    let review = run(link, &source, true);
    assert!(review.status.success(), "{review:?}");
    let review = String::from_utf8(review.stdout).unwrap();
    assert!(!review.contains("ignored-spoiler"));
    let review: Value = serde_json::from_str(&review).unwrap();
    for field in ["kind", "sourceUrl", "targetAccount", "groups"] {
        assert_eq!(review[field], expected[field]);
    }
    let evidence = &review["savedSet"];
    assert_eq!(evidence["state"], "complete");
    assert_eq!(evidence["gameId"], 81);
    assert_eq!(evidence["setId"], 789);
    assert_eq!(evidence["backingGameId"], 193);
    assert_eq!(
        evidence["sourceUrl"],
        "https://retroachievements.org/game/81?set=789"
    );
    assert_eq!(evidence["pageSha256"].as_str().unwrap().len(), 64);
    assert_eq!(evidence["matchedAchievementIds"], json!([42, 9]));
    assert_eq!(evidence["absentAchievementIds"], json!([8]));
    let plain = run(link, &source, false);
    assert!(plain.status.success(), "{plain:?}");
    let plain = String::from_utf8(plain.stdout).unwrap();
    assert!(plain.contains("Saved set 789 for game 81 (backing game 193)"));
    assert!(plain.contains("IDs in this saved set · [42, 9]"));
    assert!(plain.contains("IDs absent from this saved set · [8]"));
    assert!(plain.contains("Player progress is unverified."));

    write(3, json!([{"id":42}]));
    let unavailable = run(link, &source, true);
    assert!(unavailable.status.success(), "{unavailable:?}");
    let unavailable: Value = serde_json::from_slice(&unavailable.stdout).unwrap();
    assert_eq!(unavailable["savedSet"]["state"], "capture_unavailable");
    assert!(
        unavailable["savedSet"]
            .get("absentAchievementIds")
            .is_none()
    );
    assert!(
        unavailable["savedSet"]
            .get("matchedAchievementIds")
            .is_none()
    );

    write(0, json!([]));
    let empty = run(link, &source, true);
    assert!(empty.status.success(), "{empty:?}");
    let empty: Value = serde_json::from_slice(&empty.stdout).unwrap();
    assert_eq!(empty["savedSet"]["matchedAchievementIds"], json!([]));
    assert_eq!(empty["savedSet"]["absentAchievementIds"], json!([42, 8, 9]));
    let bad_kind = run(
        "https://retroachievements.org/user/Example/game-checklist?list=81",
        &source,
        true,
    );
    assert!(!bad_kind.status.success(), "{bad_kind:?}");
    let error: Value = serde_json::from_slice(&bad_kind.stdout).unwrap();
    assert_eq!(error["error"]["code"], "invalid_ra_checklist_link");
    assert_eq!(
        run(link, &["--saved-set-page", path], true).status.code(),
        Some(2)
    );
    assert!(!workspace.exists());

    let exact = ["--saved-set", "81", "789"];
    let missing_workspace = run(link, &exact, true);
    assert_eq!(missing_workspace.status.code(), Some(1));
    assert!(!workspace.exists());
    let import = |captured_at: &str| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .arg("--data-dir")
            .arg(&workspace)
            .args([
                "--json",
                "import-ra-public-set-route",
                path,
                "--captured-at",
                captured_at,
            ])
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
    };
    let read = |options: &[&str]| {
        let output = run(link, options, true);
        assert!(output.status.success(), "{output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };

    write(3, json!([{"id":9},{"id":42},{"id":7}]));
    import("2026-01-01T00:00:00Z");
    let complete = read(&exact);
    assert_eq!(complete["gameId"], 81);
    assert_eq!(complete["setId"], 789);
    assert_eq!(complete["groups"], expected["groups"]);
    assert_eq!(complete["targetAccount"], expected["targetAccount"]);
    let saved = &complete["savedSet"];
    assert_eq!(saved["backingGameId"], 193);
    assert_eq!(saved["matchedAchievementIds"], json!([42, 9]));
    assert_eq!(saved["absentAchievementIds"], json!([8]));
    assert_eq!(read(&["--saved-set", "82", "789"])["savedSet"], Value::Null);
    assert_eq!(read(&["--saved-set", "81", "790"])["savedSet"], Value::Null);

    write(3, json!([{"id":42}]));
    import("2026-01-02T00:00:00Z");
    let partial = read(&exact);
    assert_eq!(partial["savedSet"]["state"], "capture_unavailable");
    assert!(partial["savedSet"].get("absentAchievementIds").is_none());
    write(0, json!([]));
    import("2026-01-03T00:00:00Z");
    let empty = read(&exact);
    assert_eq!(empty["savedSet"]["state"], "complete");
    assert_eq!(empty["savedSet"]["matchedAchievementIds"], json!([]));
    assert_eq!(empty["savedSet"]["absentAchievementIds"], json!([42, 8, 9]));

    // The public page can fall back to the parent when the additional set's backing game is unresolved.
    write(1, json!([{"id":42}]));
    let unlinked = std::fs::read_to_string(&capture)
        .unwrap()
        .replace(r#""backingGame":{"id":193}"#, r#""backingGame":{"id":81}"#);
    std::fs::write(&capture, unlinked).unwrap();
    import("2026-01-04T00:00:00Z");
    let fallback = read(&exact);
    assert_eq!(fallback["savedSet"]["backingGameId"], Value::Null);
    assert_eq!(fallback["savedSet"]["matchedAchievementIds"], json!([42]));

    for options in [
        vec!["--saved-set", "81"],
        vec!["--saved-set", "81", "789", "--saved-set", "82", "789"],
        vec!["--saved-set", "81", "789", "--saved-set-routes"],
        vec![
            "--saved-set",
            "81",
            "789",
            "--captured-at",
            "2026-01-01T00:00:00Z",
        ],
        vec![
            "--saved-set",
            "81",
            "789",
            "--saved-set-page",
            path,
            "--captured-at",
            "2026-01-01T00:00:00Z",
        ],
    ] {
        assert_eq!(
            run(link, &options, true).status.code(),
            Some(2),
            "{options:?}"
        );
    }
}

#[tokio::test]
async fn checklist_comparison_uses_an_existing_workspace_without_migrating_it() {
    use sqlx::{SqlitePool, migrate::Migrator, sqlite::SqliteConnectOptions};
    use std::path::Path;

    let temp = tempfile::tempdir().unwrap();
    let workspace = temp.path().join("workspace");
    let shelf = "33333333333333333333333333333333";
    let pinned = "https://retroachievements.org/user/Player/game-checklist?list=First:42";
    let compare = |link: &str| {
        Command::new(env!("CARGO_BIN_EXE_raden"))
            .arg("--data-dir")
            .arg(&workspace)
            .args([
                "--json",
                "ra-library-shelf",
                "compare-checklist",
                shelf,
                link,
            ])
            .output()
            .unwrap()
    };
    let rejected = compare("not a link");
    assert!(!rejected.status.success(), "{rejected:?}");
    let error: Value = serde_json::from_slice(&rejected.stdout).unwrap();
    assert_eq!(error["error"]["code"], "invalid_ra_checklist_link");
    assert!(!compare(pinned).status.success());
    assert!(!workspace.exists());

    std::fs::create_dir(&workspace).unwrap();
    let database = workspace.join("library.sqlite3");
    let options = SqliteConnectOptions::new()
        .filename(&database)
        .create_if_missing(true);
    let pool = SqlitePool::connect_with(options).await.unwrap();
    let migrations = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rabbitden-core/migrations");
    Migrator::new(migrations.as_path())
        .await
        .unwrap()
        .run_to(55, &pool)
        .await
        .unwrap();
    let contents = json!({
        "targetAccount": "Player",
        "groups": [{
            "heading": "First",
            "entries": [{"reference": {"kind": "game", "gameId": 42}}]
        }]
    });
    sqlx::query("INSERT INTO ra_library_shelves (shelf_id, name) VALUES (?, 'Private shelf')")
        .bind(shelf)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO ra_game_checklist_adoptions
         (shelf_id, name_at_adoption, source_url, adopted_at, contents)
         VALUES (?, 'Private shelf', ?, '2026-01-01T00:00:00Z', ?)",
    )
    .bind(shelf)
    .bind(pinned)
    .bind(contents.to_string())
    .execute(&pool)
    .await
    .unwrap();
    pool.close().await;
    let before = std::fs::read(&database).unwrap();
    let result = compare(pinned);
    assert!(result.status.success(), "{result:?}");
    let comparison: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(comparison["pinned"], comparison["candidate"]);
    assert_eq!(
        comparison["pinned"]["groups"],
        json!([
            {"heading":"First", "references":[{"kind":"game", "gameId":42}]}
        ])
    );
    assert_eq!(std::fs::read(&database).unwrap(), before);
}

#[test]
fn compares_pinned_game_checklist_without_applying_the_proposal() {
    let temp = tempfile::tempdir().unwrap();
    let workspace = temp.path().join("workspace");
    let run = |as_json, args: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_raden"));
        command.arg("--data-dir").arg(&workspace);
        if as_json {
            command.arg("--json");
        }
        command.arg("ra-library-shelf").args(args).output().unwrap()
    };
    let read = |args: &[&str]| {
        let output = run(true, args);
        assert!(output.status.success(), "{output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let pinned = "https://retroachievements.org/user/Player/game-checklist?list=First:42,47-81%7CNext:42,42,15";
    let adopted = read(&["adopt-checklist", "Private shelf name", pinned]);
    let id = adopted["shelf"]["shelfId"].as_str().unwrap();
    let notes_file = temp.path().join("notes.txt");
    std::fs::write(&notes_file, "A private plan").unwrap();
    read(&["notes", id, "set", notes_file.to_str().unwrap()]);
    let source = read(&["checklist-source", id]);
    let shelf = read(&["show", id]);

    let unchanged = read(&["compare-checklist", id, pinned]);
    assert_eq!(unchanged["pinned"], unchanged["candidate"]);
    assert_eq!(unchanged["targetAccountChanged"], false);
    assert_eq!(unchanged["orderedGroupsChanged"], false);
    assert_eq!(unchanged["addedReferences"], json!([]));
    assert_eq!(unchanged["absentReferences"], json!([]));

    let reordered = "https://retroachievements.org/user/Player/game-checklist?list=Next:42,15,42%7CFirst:47-81,42";
    let reorder = read(&["compare-checklist", id, reordered]);
    assert_eq!(reorder["orderedGroupsChanged"], true);
    assert_eq!(reorder["targetAccountChanged"], false);
    assert_eq!(reorder["addedReferences"], json!([]));
    assert_eq!(reorder["absentReferences"], json!([]));

    let proposal = "https://retroachievements.org/user/Other/game-checklist?list=%D8%B9%E2%81%A6:47-81,42%7C42,8,47-81";
    let review = read(&["compare-checklist", id, proposal]);
    assert_eq!(review["pinned"], unchanged["pinned"]);
    assert_eq!(review["candidate"]["targetAccount"], "Other");
    assert_eq!(review["candidate"]["groups"][0]["heading"], "ع\u{2066}");
    assert_eq!(review["targetAccountChanged"], true);
    assert_eq!(review["orderedGroupsChanged"], true);
    assert_eq!(
        review["addedReferences"],
        json!([{"kind":"game","gameId":8},{"kind":"game_set","gameId":47,"setId":81}])
    );
    assert_eq!(
        review["absentReferences"],
        json!([{"kind":"game","gameId":42},{"kind":"game","gameId":15}])
    );
    let public = review.to_string();
    for private in [
        id,
        "Private shelf name",
        "A private plan",
        "initialShelfGameId",
        "verifiedSet",
    ] {
        assert!(!public.contains(private), "{public}");
    }
    let plain = run(false, &["compare-checklist", id, proposal]);
    assert!(plain.status.success(), "{plain:?}");
    let plain = String::from_utf8(plain.stdout).unwrap();
    assert!(plain.contains("Pinned checklist\nGame checklist for Player"));
    assert!(plain.contains("Proposed checklist\nGame checklist for Other"));
    assert!(plain.contains(r"ع\u{2066}"));
    assert!(plain.contains("Added in proposed link · Game 8"));
    assert!(plain.contains("Absent from proposed link · Game 15"));
    assert!(!plain.contains("A private plan"));

    let ordinary = read(&["create", "Ordinary shelf"]);
    let ordinary = ordinary["shelfId"].as_str().unwrap();
    assert_eq!(
        read(&["compare-checklist", ordinary, proposal]),
        Value::Null
    );
    let rejected = run(
        true,
        &[
            "compare-checklist",
            id,
            "https://retroachievements.org/user/Other/achievement-checklist?list=8",
        ],
    );
    assert!(!rejected.status.success(), "{rejected:?}");
    let error: Value = serde_json::from_slice(&rejected.stdout).unwrap();
    assert_eq!(error["error"]["code"], "invalid_ra_checklist_link");
    assert_eq!(read(&["checklist-source", id]), source);
    assert_eq!(read(&["show", id]), shelf);
    assert_eq!(read(&["notes", id]), json!({"notes": "A private plan"}));
}

#[test]
fn previews_a_link_and_reports_errors_without_creating_a_workspace() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("workspace");
    let preview = |url, json| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_raden"));
        command.arg("--data-dir").arg(&data);
        if json {
            command.arg("--json");
        }
        command
            .args(["preview-ra-checklist", url])
            .output()
            .unwrap()
    };
    let link = "https://retroachievements.org/user/Player/game-checklist?list=First:47,47-81%7C47";
    let result = preview(link, true);
    assert!(result.status.success(), "{result:?}");
    assert_eq!(
        serde_json::from_slice::<Value>(&result.stdout).unwrap(),
        json!({
            "kind": "game",
            "sourceUrl": link,
            "targetAccount": "Player",
            "groups": [
                {"heading": "First", "references": [
                    {"kind": "game", "gameId": 47},
                    {"kind": "game_set", "gameId": 47, "setId": 81}
                ]},
                {"heading": null, "references": [{"kind": "game", "gameId": 47}]}
            ]
        })
    );
    let result = preview(link, false);
    assert!(result.status.success(), "{result:?}");
    let text = String::from_utf8(result.stdout).unwrap();
    assert!(text.contains("Game checklist for Player"));
    assert!(text.contains("Identity and progress are unverified."));
    assert!(text.contains("First\n- Game 47\n- Game 47, set 81"));

    let rejected = preview(
        "https://retroachievements.org/user/Player/achievement-checklist?list=47-81",
        true,
    );
    assert!(!rejected.status.success(), "{rejected:?}");
    assert_eq!(
        serde_json::from_slice::<Value>(&rejected.stdout).unwrap()["error"]["code"],
        "invalid_ra_checklist_link"
    );
    let directional =
        "https://retroachievements.org/user/Player%E2%80%AE/game-checklist?list=%D8%B9%E2%81%A6:42";
    let result = preview(directional, false);
    let text = String::from_utf8(result.stdout).unwrap();
    assert!(result.status.success());
    assert!(text.contains(r"Player\u{202e}"));
    assert!(text.contains(r"ع\u{2066}"));
    let structured = preview(directional, true);
    let record: Value = serde_json::from_slice(&structured.stdout).unwrap();
    assert_eq!(record["targetAccount"], "Player\u{202e}");
    assert_eq!(record["groups"][0]["heading"], "ع\u{2066}");
    assert!(!data.exists());
}

#[test]
fn exports_only_the_selected_public_checklist_fields() {
    let temp = tempfile::tempdir().unwrap();
    let workspace = temp.path().join("untouched");
    let selection_file = temp.path().join("selection.json");
    let run = |as_json, args: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_raden"));
        command
            .current_dir(temp.path())
            .arg("--data-dir")
            .arg(&workspace);
        if as_json {
            command.arg("--json");
        }
        command.args(args).output().unwrap()
    };
    let write = |value: &Value| std::fs::write(&selection_file, value.to_string()).unwrap();
    let game = json!({
        "kind":"game", "targetAccount":"Example_Player",
        "groups":[
            {"heading":"  Act 1: café & +",
             "references":[{"kind":"game","gameId":42},{"kind":"game_set","gameId":42,"setId":105}]},
            {"heading":null,"references":[{"kind":"game","gameId":42}]}
        ]
    });
    let achievement = json!({
        "kind":"achievement", "targetAccount":"Example",
        "groups":[{"heading":"Roadmap: 50%","references":[{"kind":"achievement","achievementId":7}]}]
    });

    for selection in [&game, &achievement] {
        write(selection);
        let exported = run(true, &["export-ra-checklist-link", "selection.json"]);
        assert!(exported.status.success(), "{exported:?}");
        let preview: Value = serde_json::from_slice(&exported.stdout).unwrap();
        assert_eq!(preview["targetAccount"], selection["targetAccount"]);
        assert_eq!(preview["groups"], selection["groups"]);
        assert_eq!(preview["kind"], selection["kind"]);
        let link = preview["sourceUrl"].as_str().unwrap();
        assert!(link.starts_with("https://retroachievements.org/user/"));
        assert!(link.contains("?list=%7C"));
        let reopened = run(true, &["preview-ra-checklist", link]);
        assert!(reopened.status.success(), "{reopened:?}");
        assert_eq!(
            serde_json::from_slice::<Value>(&reopened.stdout).unwrap(),
            preview
        );
        let plain = run(false, &["export-ra-checklist-link", "selection.json"]);
        assert!(plain.status.success(), "{plain:?}");
        let text = String::from_utf8(plain.stdout).unwrap();
        assert!(text.contains(selection["targetAccount"].as_str().unwrap()));
        assert!(text.contains(&format!("Share link\n{link}")));
        assert_eq!(
            std::fs::read_to_string(&selection_file).unwrap(),
            selection.to_string()
        );
    }

    let mut invalid_account = game.clone();
    invalid_account["targetAccount"] = json!("Example + 漢字");
    write(&invalid_account);
    let rejected = run(true, &["export-ra-checklist-link", "selection.json"]);
    assert!(!rejected.status.success(), "{rejected:?}");
    let error: Value = serde_json::from_slice(&rejected.stdout).unwrap();
    assert_eq!(error["error"]["code"], "invalid_ra_checklist_link");
    assert!(error.get("sourceUrl").is_none());

    for (field, value) in [
        ("heading", json!("An ambiguous | heading")),
        ("privateNotes", json!("Personal notes stay private")),
        (
            "references",
            json!([
                {"kind":"game_set","gameId":42,"setId":105},
                {"kind":"game_set","gameId":7,"setId":105}
            ]),
        ),
    ] {
        let mut invalid = game.clone();
        invalid["groups"][0][field] = value;
        write(&invalid);
        let rejected = run(true, &["export-ra-checklist-link", "selection.json"]);
        assert!(!rejected.status.success(), "{rejected:?}");
        let payload: Value = serde_json::from_slice(&rejected.stdout).unwrap();
        assert_eq!(payload["error"]["code"], "invalid_ra_checklist_link");
        assert!(payload.get("sourceUrl").is_none());
    }

    let mut invalid = achievement;
    invalid["groups"][0]["references"][0] = json!({"kind":"game","gameId":7});
    write(&invalid);
    let rejected = run(true, &["export-ra-checklist-link", "selection.json"]);
    assert!(!rejected.status.success(), "{rejected:?}");
    let error: Value = serde_json::from_slice(&rejected.stdout).unwrap();
    assert_eq!(error["error"]["code"], "invalid_ra_checklist_link");
    assert!(!workspace.exists());
}

use serde_json::{Value, json};
use std::{fs, process::Command};
use tempfile::TempDir;

#[tokio::test]
async fn retains_published_membership_and_groups_with_the_exact_saved_capture() {
    use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};

    let temp = TempDir::new().unwrap();
    let path = temp.path().join("route.html");
    let workspace = temp.path().join("workspace");
    let run_at = |data: &str, args: &[&str], expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args(["--data-dir", data, "--json"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected), "{args:?} {output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let run = |args: &[&str], expected| run_at("workspace", args, expected);
    let read = |game| run(&["ra-public-set-route", "achievements", game, "789"], 0);
    let read_groups = |game| run(&["ra-public-set-route", "groups", game, "789"], 0);
    let import = |when, expected| {
        run(
            &[
                "import-ra-public-set-route",
                "route.html",
                "--captured-at",
                when,
            ],
            expected,
        )
    };
    let write = |game_id: u32, count, achievements: Value, groups: Value| {
        let route = format!("/game/{game_id}?set=789");
        let relationship = game_id + 500;
        let page = json!({
            "component":"game/[game]", "url":route,
            "props":{
                "game":{
                    "id":game_id, "title":"Fixture", "system":{"id":4,"name":"Game Boy"},
                    "achievementsPublished":4, "releases":[],
                    "gameAchievementSets":[{"id":relationship,
                        "achievementSet":{"id":789,"achievementsPublished":count,"achievements":achievements,
                                          "achievementGroups":groups}}]
                },
                "initialView":"achievements","isViewingPublishedAchievements":true,
                "targetAchievementSetId":789,"backingGame":{"id":193},
                "selectableGameAchievementSets":[{"id":relationship,"type":"bonus",
                    "achievementSet":{"id":789,"achievementsPublished":count}}]
            }
        });
        fs::write(
            &path,
            format!(
                r#"<head><link rel="canonical" href="https://retroachievements.org/game/{game_id}">
            <link rel="canonical" href="https://retroachievements.org{route}" data-inertia></head>
            <script data-page="app" type="application/json">{page}</script>"#
            ),
        )
        .unwrap();
    };
    assert_eq!(
        run(&["ra-public-set-route", "achievements", "81", "789"], 1)["error"]["code"],
        "filesystem_error"
    );
    assert_eq!(
        run(&["ra-public-set-route", "groups", "81", "789"], 1)["error"]["code"],
        "filesystem_error"
    );
    assert!(!workspace.exists());

    let published = json!([{"id":42,"groupId":11},{"id":7}]);
    let groups = json!([{"id":11,"label":"Fixture chapter","orderColumn":0,"achievementCount":1}]);
    let expected_groups = json!({
        "groups":[{"groupId":11,"label":"Fixture chapter","order":0,"publishedAchievementIds":[42]}],
        "ungroupedAchievementIds":[7]
    });
    write(81, 2, published.clone(), groups.clone());
    let baseline = import("2026-01-01T00:00:00Z", 0);
    let original = read("81");
    assert_eq!(original["publishedAchievementIds"], json!([42, 7]));
    assert_eq!(original["pageSha256"], baseline["route"]["pageSha256"]);
    assert_eq!(original["backingGameId"], 193);
    assert!(read("82").is_null());
    assert!(read_groups("82").is_null());
    assert_eq!(read_groups("81")["achievementGroups"], expected_groups);
    let database = workspace.join("library.sqlite3");
    let before = fs::read(&database).unwrap();
    assert_eq!(read("81"), original);
    assert_eq!(read_groups("81")["pageSha256"], original["pageSha256"]);
    assert_eq!(fs::read(&database).unwrap(), before);

    let mut db = SqliteConnection::connect_with(&SqliteConnectOptions::new().filename(&database))
        .await
        .unwrap();
    sqlx::query("UPDATE ra_public_set_routes SET achievement_groups = NULL")
        .execute(&mut db)
        .await
        .unwrap();
    assert!(read_groups("81")["achievementGroups"].is_null());
    let group_backfill = import("2026-01-05T00:00:00Z", 0);
    assert_eq!(group_backfill["updated"], true);
    assert_eq!(group_backfill["route"], baseline["route"]);
    assert_eq!(read_groups("81")["achievementGroups"], expected_groups);
    sqlx::query("UPDATE ra_public_set_routes SET published_achievement_ids = NULL, achievement_groups = NULL")
        .execute(&mut db)
        .await
        .unwrap();
    db.close().await.unwrap();
    assert!(read("81")["publishedAchievementIds"].is_null());
    let upgraded = import("2026-01-05T00:00:00Z", 0);
    assert_eq!(upgraded["updated"], true);
    assert_eq!(upgraded["route"], baseline["route"]);
    assert_eq!(read("81"), original);
    assert_eq!(read_groups("81")["achievementGroups"], expected_groups);
    assert_eq!(import("2026-01-05T00:00:00Z", 0)["updated"], false);

    write(82, 0, json!([]), json!([]));
    import("2026-01-01T00:00:00Z", 0);
    assert_eq!(read("82")["publishedAchievementIds"], json!([]));
    assert_eq!(
        read_groups("82")["achievementGroups"],
        json!({"groups":[],"ungroupedAchievementIds":[]})
    );
    assert_eq!(read_groups("81")["achievementGroups"], expected_groups);

    write(81, 2, published.clone(), Value::Null);
    import("2026-01-02T00:00:00Z", 0);
    assert!(read_groups("81")["achievementGroups"].is_null());
    assert_eq!(read("81")["publishedAchievementIds"], json!([42, 7]));

    write(81, 2, json!([{"id":42}]), groups.clone());
    import("2026-01-03T00:00:00Z", 0);
    let incomplete = read("81");
    assert!(incomplete["publishedAchievementIds"].is_null());
    assert_ne!(incomplete["pageSha256"], original["pageSha256"]);
    write(81, 2, published, groups);
    import("2026-01-01T00:00:00Z", 1);
    assert_eq!(read("81"), incomplete);
    assert!(read_groups("81")["achievementGroups"].is_null());
    import("2026-01-04T00:00:00Z", 0);
    let current = read("81");
    assert_eq!(current["publishedAchievementIds"], json!([42, 7]));
    let saved_groups = read_groups("81");
    assert_eq!(saved_groups["achievementGroups"], expected_groups);
    run(&["backup-workspace", "saved.sqlite3"], 0);
    let mut db = SqliteConnection::connect_with(&SqliteConnectOptions::new().filename(&database))
        .await
        .unwrap();
    sqlx::query("UPDATE ra_public_set_routes SET achievement_groups = ? WHERE game_id = 81")
        .bind(json!({"groups": [], "ungroupedAchievementIds": [7]}).to_string())
        .execute(&mut db)
        .await
        .unwrap();
    db.close().await.unwrap();
    assert_eq!(
        run(&["ra-public-set-route", "groups", "81", "789"], 1)["error"]["code"],
        "invalid_stored_data"
    );
    assert_eq!(read("81"), current);
    fs::create_dir(temp.path().join("restored")).unwrap();
    let plan = run(&["preview-restore", "saved.sqlite3", "restored"], 0);
    run(
        &[
            "restore-workspace",
            "saved.sqlite3",
            "restored",
            "--fingerprint",
            plan["fingerprint"].as_str().unwrap(),
        ],
        0,
    );
    assert_eq!(
        run_at(
            "restored",
            &["ra-public-set-route", "achievements", "81", "789"],
            0
        ),
        current
    );
    assert_eq!(
        run_at(
            "restored",
            &["ra-public-set-route", "groups", "81", "789"],
            0
        ),
        saved_groups
    );
}

#[test]
fn saves_distinct_parent_routes_and_preserves_them_through_workspace_replacement() {
    let temp = TempDir::new().unwrap();
    let run = |args: &[&str], expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args(["--data-dir", "workspace", "--json"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected), "{args:?} {output:?}");
        if expected == 0 {
            serde_json::from_slice::<Value>(&output.stdout).unwrap()
        } else {
            Value::Null
        }
    };
    let write_page = |game_id: u32, backing_game_id: u32, role: &str, signed_in: bool| {
        let route = format!("/game/{game_id}?set=789");
        let page = json!({
            "component": "game/[game]", "url": route,
            "props": {
                "game": {
                    "id": game_id, "title": format!("Fixture {game_id}"),
                    "system": {"id": 4, "name": "Game Boy"},
                    "achievementsPublished": 4, "releases": []
                },
                "auth": if signed_in {json!({"user": {"id": 1}})} else {Value::Null},
                "initialView": "achievements", "isViewingPublishedAchievements": true,
                "targetAchievementSetId": 789, "backingGame": {"id": backing_game_id},
                "selectableGameAchievementSets": [
                    {"id": 123, "type": "core", "achievementSet": {"id": 123, "achievementsPublished": 4}},
                    {"id": game_id + 500, "type": role,
                     "achievementSet": {"id": 789, "achievementsPublished": 4}}
                ]
            }
        });
        fs::write(
            temp.path().join("route.html"),
            format!(
                r#"<html><head><link rel="canonical" href="https://retroachievements.org/game/{game_id}">
                   <link rel="canonical" href="https://retroachievements.org{route}" data-inertia></head>
                   <body><script data-page="app" type="application/json">{page}</script></body></html>"#
            ),
        )
        .unwrap();
    };
    let import = |time, expected| {
        run(
            &[
                "import-ra-public-set-route",
                "route.html",
                "--captured-at",
                time,
            ],
            expected,
        )
    };
    let exact = |game_id| run(&["ra-public-set-route", "exact", game_id, "789"], 0);
    let at = "2026-01-10T00:00:00Z";
    assert!(exact("81").is_null());

    write_page(81, 193, "exclusive", false);
    let first = import(at, 0);
    assert_eq!(first["updated"], true);
    let repeated = import(at, 0);
    assert_eq!(repeated["updated"], false);
    let first = &first["route"];
    assert_eq!(first["memberships"].as_array().unwrap().len(), 1);
    assert_eq!(first["memberships"][0]["relationshipId"], 581);
    assert_eq!(
        first["sourceUrl"],
        "https://retroachievements.org/game/81?set=789"
    );
    assert_eq!(first["pageSha256"].as_str().unwrap().len(), 64);

    write_page(82, 193, "bonus", false);
    let second = import(at, 0);
    let second = &second["route"];
    assert_eq!(second["memberships"][0]["relationshipId"], 582);
    assert_eq!(second["memberships"][0]["sourceType"], "bonus");
    assert_eq!(&exact("81"), first);
    assert_eq!(&exact("82"), second);

    write_page(83, 83, "bonus", false);
    import(at, 0);
    assert_eq!(exact("83")["backingGameId"], 83);
    let link = "https://retroachievements.org/user/Preview/game-checklist?list=Section:81-789,83-789,84-789%7C82-789,81-789";
    let plain = run(&["preview-ra-checklist", link], 0);
    let database = temp.path().join("workspace/library.sqlite3");
    let before = fs::read(&database).unwrap();
    let looked_up = run(&["preview-ra-checklist", link, "--saved-set-routes"], 0);
    assert_eq!(fs::read(&database).unwrap(), before);
    assert_eq!(looked_up["sourceUrl"], link);
    assert_eq!(looked_up["groups"], plain["groups"]);
    assert_eq!(
        looked_up["savedSetRoutes"],
        json!([
            {"gameId": 81, "setId": 789, "evidence": first},
            {"gameId": 83, "setId": 789, "evidence": null},
            {"gameId": 84, "setId": 789, "evidence": null},
            {"gameId": 82, "setId": 789, "evidence": second},
        ])
    );
    assert!(plain.get("savedSetRoutes").is_none());
    assert!(run(&["ra-library-game", "81"], 0).is_null());

    let page = run(
        &["ra-public-set-route", "backing", "193", "--limit", "1"],
        0,
    );
    assert_eq!(page["routes"], json!([first]));
    let cursor = page["nextCursor"].as_str().unwrap();
    let page = run(
        &["ra-public-set-route", "backing", "193", "--cursor", cursor],
        0,
    );
    assert_eq!(page["routes"], json!([second]));
    assert!(page["nextCursor"].is_null());
    run(
        &["ra-public-set-route", "backing", "194", "--cursor", cursor],
        1,
    );

    for game_id in ["82", "193"] {
        let overview = json!({
            "component": "game/[game]", "url": format!("/game/{game_id}"),
            "props": {
                "game": {
                    "id": game_id.parse::<u32>().unwrap(), "title": format!("Fixture {game_id}"),
                    "system": {"id": 4, "name": "Game Boy"}, "achievementsPublished": 4, "releases": []
                },
                "initialView": "achievements", "isViewingPublishedAchievements": true,
                "backingGame": {"id": game_id.parse::<u32>().unwrap()}, "selectableGameAchievementSets": []
            }
        });
        fs::write(
            temp.path().join("game.html"),
            format!(
                r#"<html><head><link rel="canonical" href="https://retroachievements.org/game/{game_id}"></head>
                   <body><script data-page="app" type="application/json">{overview}</script></body></html>"#
            ),
        )
        .unwrap();
        run(
            &[
                "ra-library-game",
                game_id,
                "save",
                "game.html",
                "--captured-at",
                at,
            ],
            0,
        );
    }
    run(
        &[
            "ra-library-shelf",
            "adopt-checklist",
            "Unsupported",
            "https://retroachievements.org/user/Preview/achievement-checklist?list=5",
        ],
        1,
    );
    assert!(
        run(&["ra-library-shelf", "list"], 0)["shelves"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let source = "https://retroachievements.org/user/Preview/game-checklist?list=Start:82,81-789,193,84-123%7CAmbiguous:81-789,83-789";
    let preview = run(&["preview-ra-checklist", source, "--saved-set-routes"], 0);
    assert_eq!(
        preview["ambiguousSetGroups"],
        json!([{"groupNumber": 2, "setIds": [789]}])
    );
    let plain = std::process::Command::new(env!("CARGO_BIN_EXE_raden"))
        .current_dir(temp.path())
        .args([
            "--data-dir",
            "workspace",
            "preview-ra-checklist",
            source,
            "--saved-set-routes",
        ])
        .output()
        .unwrap();
    assert!(plain.status.success(), "{plain:?}");
    let text = String::from_utf8(plain.stdout).unwrap();
    assert_eq!(text.matches("backing game 193").count(), 1);
    assert!(text.contains("Game 81, set 789 (unresolved, multiple parents in this group)"));
    let adopt = ["ra-library-shelf", "adopt-checklist", "Weekend", source];
    let adopted = run(&adopt, 0);
    let shelf_id = adopted["shelf"]["shelfId"].as_str().unwrap();
    let read_source = ["ra-library-shelf", "checklist-source", shelf_id];
    let show = ["ra-library-shelf", "show", shelf_id];
    assert_eq!(adopted["sourceUrl"], source);
    assert_eq!(adopted["contents"]["targetAccount"], "Preview");
    let groups = &adopted["contents"]["groups"];
    assert_eq!(groups[0]["heading"], "Start");
    assert_eq!(
        groups[0]["entries"][1]["verifiedSet"]["pageSha256"],
        first["pageSha256"]
    );
    assert_eq!(groups[0]["entries"][1]["initialShelfGameId"], 193);
    assert_eq!(
        groups[0]["entries"][3]["reference"],
        json!({"kind":"game_set","gameId":84,"setId":123})
    );
    assert!(groups[0]["entries"][3]["initialShelfGameId"].is_null());
    assert!(groups[1]["entries"][0]["verifiedSet"].is_null());
    assert!(groups[1]["entries"][1]["verifiedSet"].is_null());
    let initial = run(&show, 0);
    assert_eq!(initial["games"][0]["gameId"], 82);
    assert_eq!(initial["games"][1]["gameId"], 193);
    assert_eq!(initial["games"].as_array().unwrap().len(), 2);
    assert_eq!(run(&read_source, 0), adopted);
    run(&["backup-workspace", "before.sqlite3"], 0);

    write_page(81, 194, "bonus", true);
    import("2026-01-11T00:00:00Z", 1);
    write_page(81, 194, "bonus", false);
    import(at, 1);
    import("2026-01-09T00:00:00Z", 1);
    assert_eq!(&exact("81"), first);
    let refreshed = import("2026-01-11T00:00:00Z", 0);
    assert_eq!(refreshed["updated"], true);
    assert_eq!(exact("81"), refreshed["route"]);
    assert_eq!(&exact("82"), second);
    let page = run(&["ra-public-set-route", "backing", "193"], 0);
    assert_eq!(page["routes"], json!([second]));
    run(&["ra-library-shelf", "remove", shelf_id, "193"], 0);
    assert_eq!(run(&adopt, 0), adopted);
    let edited = run(&show, 0);
    assert_eq!(edited["games"], json!([initial["games"][0]]));
    assert_eq!(run(&read_source, 0), adopted);
    run(&["backup-workspace", "after.sqlite3"], 0);

    let replace = [
        "before.sqlite3",
        "workspace",
        "--preserved-backup",
        "after.sqlite3",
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
    assert_eq!(&exact("81"), first);
    assert_eq!(run(&read_source, 0), adopted);
    assert_eq!(run(&show, 0), initial);
    let undo = [
        "after.sqlite3",
        "workspace",
        "--installed-backup",
        "before.sqlite3",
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
    assert_eq!(exact("81"), refreshed["route"]);
    assert_eq!(&exact("82"), second);
    assert_eq!(run(&read_source, 0), adopted);
    assert_eq!(run(&show, 0), edited);
}

#[tokio::test]
async fn keeps_positive_advisories_with_their_exact_route_and_game_scope() {
    use rabbitden_core::LibraryLocation;
    use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};

    let temp = TempDir::new().unwrap();
    let capture = temp.path().join("advisories.html");
    let workspace = temp.path().join("workspace");
    let run = |data, args: &[&str], exit| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args(["--data-dir", data, "--json"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(exit), "{args:?} {output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let read = |game| {
        run(
            "workspace",
            &["ra-public-set-route", "advisories", game, "789"],
            0,
        )
    };
    let import = |stamp, exit| {
        run(
            "workspace",
            &[
                "import-ra-public-set-route",
                "advisories.html",
                "--captured-at",
                stamp,
            ],
            exit,
        )
    };
    let write = |game, backing, mature, hubs: Value| {
        let route = format!("/game/{game}?set=789");
        let page = json!({
            "component": "game/[game]",
            "url": route,
            "props": {
                "game": {
                    "id": game, "title": "Fixture", "system": {"id":4,"name":"Game Boy"},
                    "achievementsPublished": 1, "releases": [],
                    "gameAchievementSets": [{"id":456,
                        "achievementSet":{"id":789,"achievementsPublished":1,
                            "achievements":[{"id":42,"groupId":11}],
                            "achievementGroups":[{"id":11,"label":"Fixture group","orderColumn":0,"achievementCount":1}]}}]
                },
                "backingGame": {"id": backing},
                "initialView": "achievements",
                "isViewingPublishedAchievements": true,
                "targetAchievementSetId": 789,
                "hasMatureContent": mature,
                "hubs": hubs,
                "selectableGameAchievementSets": [{"id":456,"type":"bonus",
                    "achievementSet":{"id":789,"achievementsPublished":1}}]
            }
        });
        fs::write(
            &capture,
            format!(
                r#"<head><link rel="canonical" href="https://retroachievements.org/game/{game}">
            <link rel="canonical" href="https://retroachievements.org{route}" data-inertia></head>
            <script data-page="app" type="application/json">{page}</script>"#,
            ),
        )
        .unwrap();
    };

    assert_eq!(
        run(
            "workspace",
            &["ra-public-set-route", "advisories", "81", "789"],
            1
        )["error"]["code"],
        "filesystem_error"
    );
    assert!(!workspace.exists());
    let warning = json!([{"id": 25577}]);
    let expected_warning = json!({"kind":"photosensitive_epilepsy_warning", "gameId":81,
        "officialUrl":"https://retroachievements.org/hub/25577"});
    write(81, 193, true, warning.clone());
    let imported = import("2026-01-01T00:00:00Z", 0);
    let original = read("81");
    assert_eq!(original["pageSha256"], imported["route"]["pageSha256"]);
    assert_eq!(
        original["advisories"],
        json!([
            {"kind":"mature_content", "gameId":193, "officialUrl":"https://retroachievements.org/hub/7869"},
            expected_warning,
        ])
    );
    assert!(read("193").is_null());
    let artwork = LibraryLocation::Explicit(workspace.clone());
    let parent = 81_u32.try_into().unwrap();
    let notices = artwork
        .ra_saved_public_artwork_advisories(parent)
        .await
        .unwrap();
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].source_game_id, 81);
    assert_eq!(notices[0].set_id, 789);
    assert_eq!(notices[0].page_sha256, original["pageSha256"]);
    assert_eq!(
        serde_json::to_value(&notices[0].notice).unwrap(),
        expected_warning
    );
    let backing = 193_u32.try_into().unwrap();
    let notices = artwork
        .ra_saved_public_artwork_advisories(backing)
        .await
        .unwrap();
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].source_game_id, 81);
    assert_eq!(notices[0].set_id, 789);
    assert_eq!(notices[0].notice.game_id, 193);
    assert_eq!(notices[0].page_sha256, original["pageSha256"]);
    assert_eq!(
        serde_json::to_value(&notices[0].notice).unwrap(),
        original["advisories"][0]
    );

    let database = workspace.join("library.sqlite3");
    let mut db = SqliteConnection::connect_with(&SqliteConnectOptions::new().filename(&database))
        .await
        .unwrap();
    sqlx::query(
        "UPDATE ra_public_set_routes SET mature_content_seen=0, photosensitivity_warning_seen=0,
            published_achievement_ids='[7]', achievement_groups=NULL",
    )
    .execute(&mut db)
    .await
    .unwrap();
    db.close().await.unwrap();
    assert!(read("81")["advisories"].is_null());
    let same_page = import("2026-01-02T00:00:00Z", 0);
    assert_eq!(same_page["updated"], true);
    assert_eq!(read("81"), original);
    assert_eq!(
        run(
            "workspace",
            &["ra-public-set-route", "achievements", "81", "789"],
            0
        )["publishedAchievementIds"],
        json!([7])
    );
    assert!(
        run(
            "workspace",
            &["ra-public-set-route", "groups", "81", "789"],
            0
        )["achievementGroups"]
            .is_null()
    );

    write(82, 193, false, json!([]));
    import("2026-01-02T00:00:00Z", 0);
    assert!(read("82")["advisories"].is_null());
    assert_eq!(read("81"), original);

    run("workspace", &["backup-workspace", "advisories.sqlite3"], 0);
    write(81, 81, true, warning);
    import("2026-01-03T00:00:00Z", 0);
    assert_eq!(read("81")["advisories"], json!([expected_warning]));

    write(81, 193, false, json!([]));
    import("2026-01-04T00:00:00Z", 0);
    let unknown = read("81");
    assert!(unknown["advisories"].is_null());
    assert_ne!(unknown["pageSha256"], original["pageSha256"]);
    assert!(
        artwork
            .ra_saved_public_artwork_advisories(parent)
            .await
            .unwrap()
            .is_empty()
    );

    fs::create_dir(temp.path().join("restored")).unwrap();
    let plan = run(
        "workspace",
        &["preview-restore", "advisories.sqlite3", "restored"],
        0,
    );
    run(
        "workspace",
        &[
            "restore-workspace",
            "advisories.sqlite3",
            "restored",
            "--fingerprint",
            plan["fingerprint"].as_str().unwrap(),
        ],
        0,
    );
    assert_eq!(
        run(
            "restored",
            &["ra-public-set-route", "advisories", "81", "789"],
            0
        ),
        original
    );
}

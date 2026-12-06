use serde_json::{Value, json};
use std::{fs, process::Command};
use tempfile::TempDir;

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

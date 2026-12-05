use serde_json::{Value, json};
use std::{fs, process::Command};
use tempfile::TempDir;

#[test]
fn inspects_a_saved_system_page_without_opening_a_workspace() {
    let temp = TempDir::new().unwrap();
    let canonical = "https://retroachievements.org/system/4-game-boy/games";
    let game = |id| {
        json!({"game": {
            "id": id, "title": format!("Fixture {id}"), "achievementsPublished": 3,
            "system": {"id": 4, "name": "Game Boy"}
        }})
    };
    let page = json!({
        "component": "system/games", "url": "/system/4-game-boy/games",
        "props": {
            "csrfToken": "ignored-test-fixture-data",
            "system": {"id": 4, "name": "Game Boy"},
            "paginatedGameListEntries": {
                "currentPage": 1, "lastPage": 2, "perPage": 2, "total": 3, "unfilteredTotal": 5,
                "items": [game(81),game(19)],
                "links": {
                    "firstPageUrl": format!("{canonical}?page=1"),
                    "lastPageUrl": format!("{canonical}?page=2"),
                    "previousPageUrl": null,
                    "nextPageUrl": format!("{canonical}?page=2")
                }
            }
        }
    });
    let saved = temp.path().join("page.html");
    let save = |data: &Value| {
        let html = format!(
            r#"<!doctype html><html><head><link rel="canonical" href="{canonical}"></head>
               <body><script type="application/json" data-page="app">{data}</script></body></html>"#,
        );
        fs::write(&saved, html).unwrap();
    };
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args([
                "--data-dir",
                "unused",
                "--json",
                "inspect-ra-system-game-page",
                "page.html",
                "--captured-at",
                "2026-01-01T00:00:00Z",
            ])
            .output()
            .unwrap()
    };
    save(&page);
    let accepted = run();
    assert!(accepted.status.success(), "{accepted:?}");
    let report: Value = serde_json::from_slice(&accepted.stdout).unwrap();
    assert_eq!(report["sourceUrl"], canonical);
    assert_eq!(report["systemId"], 4);
    assert_eq!(report["displayedTotal"], 3);
    assert_eq!(report["unfilteredTotal"], 5);
    assert_eq!(report["currentPage"], 1);
    assert_eq!(report["lastPage"], 2);
    assert_eq!(report["pageSha256"].as_str().unwrap().len(), 64);
    assert_eq!(
        report["games"],
        json!([
            {"gameId": 81, "title": "Fixture 81", "publishedAchievements": 3,
             "hashesPageUrl": "https://retroachievements.org/game/81/hashes"},
            {"gameId": 19, "title": "Fixture 19", "publishedAchievements": 3,
             "hashesPageUrl": "https://retroachievements.org/game/19/hashes"}
        ])
    );
    assert!(
        !String::from_utf8(accepted.stdout)
            .unwrap()
            .contains("ignored-test-fixture-data")
    );
    let mut single_page = page.clone();
    let listing = &mut single_page["props"]["paginatedGameListEntries"];
    listing["total"] = 2.into();
    listing["lastPage"] = 1.into();
    listing["unfilteredTotal"] = Value::Null;
    listing["links"]["lastPageUrl"] = format!("{canonical}?page=1").into();
    listing["links"]["nextPageUrl"] = Value::Null;
    save(&single_page);
    let accepted = run();
    assert!(accepted.status.success(), "{accepted:?}");
    let report: Value = serde_json::from_slice(&accepted.stdout).unwrap();
    assert!(report["unfilteredTotal"].is_null());
    for (field, value) in [
        ("/component", json!("game/[game]/hashes")),
        ("/url", json!("/system/4-game-boy/games?page=2")),
        ("/props/system/id", json!(7)),
        ("/props/system/name", json!("PlayStation")),
        ("/props/paginatedGameListEntries/currentPage", json!(2)),
        ("/props/paginatedGameListEntries/lastPage", json!(1)),
        ("/props/paginatedGameListEntries/unfilteredTotal", json!(2)),
        ("/props/paginatedGameListEntries/items", json!([game(81)])),
        ("/props/paginatedGameListEntries/items/1/game/id", json!(81)),
        (
            "/props/paginatedGameListEntries/items/1/game/system/id",
            json!(7),
        ),
        (
            "/props/paginatedGameListEntries/links/lastPageUrl",
            json!(format!("{canonical}?page=1")),
        ),
        (
            "/props/paginatedGameListEntries/links/nextPageUrl",
            Value::Null,
        ),
    ] {
        let mut invalid = page.clone();
        *invalid.pointer_mut(field).unwrap() = value;
        save(&invalid);
        let output = run();
        assert_eq!(output.status.code(), Some(1), "{field} {output:?}");
        let result: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert!(result.get("error").is_some());
    }
    assert!(!temp.path().join("unused").exists());
}

#[test]
fn assembles_exactly_one_of_every_page_before_reporting_the_displayed_catalog() {
    let temp = TempDir::new().unwrap();
    let route = "/system/4-game-boy/games";
    let base = format!("https://retroachievements.org{route}");
    let game = |id| {
        json!({"game": {
            "id": id, "title": format!("Fixture {id}"),
            "achievementsPublished": 3, "system": {"id": 4, "name": "Game Boy"}
        }})
    };
    let page = |number, relative: &str, items| {
        let previous = (number > 1).then(|| format!("{base}?page=1"));
        let next = (number < 2).then(|| format!("{base}?page=2"));
        json!({
            "component": "system/games", "url": relative,
            "props": {
                "defaultDesktopPageSize": 2,
                "system": {"id": 4, "name": "Game Boy"},
                "paginatedGameListEntries": {
                    "currentPage": number, "lastPage": 2, "perPage": 2, "total": 3,
                    "unfilteredTotal": 5, "items": items, "links": {
                        "firstPageUrl": format!("{base}?page=1"),
                        "lastPageUrl": format!("{base}?page=2"),
                        "previousPageUrl": previous, "nextPageUrl": next
                    }
                }
            }
        })
    };
    let page_two = format!("{route}?page%5Bnumber%5D=2");
    let first = page(1, route, vec![game(80), game(23)]);
    let second = page(2, &page_two, vec![game(31)]);
    let save = |name, data: &Value| {
        let relative = data["url"].as_str().unwrap().replace('&', "&amp;");
        let url = format!("https://retroachievements.org{relative}");
        let html = format!(
            r#"<!doctype html><html><head><link rel="canonical" href="{base}">
               <link rel="canonical" href="{url}" data-inertia></head>
               <body><script type="application/json" data-page="app">{data}</script></body></html>"#,
        );
        fs::write(temp.path().join(name), html).unwrap();
    };
    save("first.html", &first);
    save("second.html", &second);
    let run = |paths: &[&str], all_games: bool| {
        Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args([
                "--data-dir",
                "unused",
                "--json",
                "inspect-ra-system-game-catalog",
                "--captured-at",
                "2026-01-01T00:00:00Z",
            ])
            .args(all_games.then_some("--all-games"))
            .args(paths)
            .output()
            .unwrap()
    };
    let accepted = run(&["second.html", "first.html"], false);
    assert!(accepted.status.success(), "{accepted:?}");
    let report: Value = serde_json::from_slice(&accepted.stdout).unwrap();
    assert_eq!(report["sourceUrl"], base);
    assert_eq!(report["scope"], "published");
    assert_eq!(report["displayedTotal"], 3);
    assert_eq!(report["unfilteredTotal"], 5);
    assert_eq!(report["pages"][0]["page"], 1);
    assert_eq!(report["pages"][1]["page"], 2);
    assert_eq!(
        report["pages"][1]["sourceUrl"],
        format!("https://retroachievements.org{page_two}")
    );
    let ids: Vec<_> = report["games"]
        .as_array()
        .unwrap()
        .iter()
        .map(|game| game["gameId"].as_u64().unwrap())
        .collect();
    assert_eq!(ids, [80, 23, 31]);

    for invalid in [
        vec!["first.html"],
        vec!["first.html", "first.html"],
        vec!["first.html"; 33],
    ] {
        let output = run(&invalid, false);
        assert!(!output.status.success(), "{invalid:?} {output:?}");
    }
    for (path, value) in [
        ("/props/paginatedGameListEntries/items/0/game/id", json!(80)),
        (
            "/props/paginatedGameListEntries/items/0/game/achievementsPublished",
            json!(0),
        ),
        ("/props/defaultDesktopPageSize", json!(4)),
        ("/props/paginatedGameListEntries/unfilteredTotal", json!(6)),
        (
            "/props/paginatedGameListEntries/links/previousPageUrl",
            Value::Null,
        ),
        (
            "/props/persistedViewPreferences",
            json!({"columnFilters": []}),
        ),
        (
            "/url",
            json!(format!("{page_two}&filter%5BachievementsPublished%5D=none")),
        ),
    ] {
        let mut bad = second.clone();
        if path == "/props/persistedViewPreferences" {
            bad["props"]["persistedViewPreferences"] = value;
        } else {
            *bad.pointer_mut(path).unwrap() = value;
        }
        save("second.html", &bad);
        let output = run(&["first.html", "second.html"], false);
        assert_eq!(output.status.code(), Some(1), "{path} {output:?}");
        let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert!(failure.get("error").is_some());
    }
    let filter = "filter%5BachievementsPublished%5D=either";
    let mut all_first = first.clone();
    all_first["url"] = format!("{route}?{filter}").into();
    let mut all_second = second.clone();
    all_second["url"] = format!("{page_two}&{filter}").into();
    for page in [&mut all_first, &mut all_second] {
        page["props"]["paginatedGameListEntries"]["unfilteredTotal"] = 3.into();
    }
    all_second["props"]["paginatedGameListEntries"]["items"][0]["game"]["achievementsPublished"] =
        0.into();
    save("all-first.html", &all_first);
    save("all-second.html", &all_second);
    let all_paths = ["all-second.html", "all-first.html"];
    let output = run(&all_paths, true);
    assert!(output.status.success(), "{output:?}");
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["scope"], "allGames");
    assert_eq!(report["sourceUrl"], format!("{base}?{filter}"));
    assert_eq!(report["displayedTotal"], report["unfilteredTotal"]);
    assert_eq!(report["games"][2]["publishedAchievements"], 0);
    assert!(!run(&all_paths, false).status.success());
    assert!(
        !run(&["first.html", "all-second.html"], true)
            .status
            .success()
    );
    assert!(!run(&["all-first.html"], true).status.success());
    for (pointer, value) in [
        ("/props/paginatedGameListEntries/unfilteredTotal", json!(4)),
        (
            "/props/paginatedGameListEntries/unfilteredTotal",
            Value::Null,
        ),
        ("/url", json!(format!("{page_two}&{filter}&{filter}"))),
    ] {
        let mut bad = all_second.clone();
        *bad.pointer_mut(pointer).unwrap() = value;
        save("all-second.html", &bad);
        assert!(!run(&all_paths, true).status.success(), "{pointer}");
    }
    assert!(!temp.path().join("unused").exists());
}

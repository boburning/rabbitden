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

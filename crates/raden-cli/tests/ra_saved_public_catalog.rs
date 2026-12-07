use serde_json::{Value, json};
use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};
use std::{fs, process::Command};
use tempfile::TempDir;

#[tokio::test]
async fn searches_complete_saved_catalog_and_restores_the_exact_capture() {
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
    let save = |number, rows: &[(u32, &str, u32)], auth: Option<Value>| {
        let route = "/system/4-game-boy/games";
        let url =
            format!("{route}?filter%5BachievementsPublished%5D=either&page%5Bnumber%5D={number}");
        let items: Vec<_> = rows.iter().map(|(id, title, published)| json!({
            "game": {"id": id, "title": title, "achievementsPublished": published, "system": {"id": 4}}
        })).collect();
        let data = json!({
            "component": "system/games", "url": url,
            "props": {
                "auth": auth,
                "system": {"id": 4, "name": "Game Boy"},
                "paginatedGameListEntries": {
                    "currentPage": number, "lastPage": 2, "perPage": 2,
                    "total": 4, "unfilteredTotal": 4, "items": items
                }
            }
        });
        let canonical = format!("https://retroachievements.org{route}");
        let inertia = format!("https://retroachievements.org{}", url.replace('&', "&amp;"));
        let html = format!(
            r#"<html><head><link rel="canonical" href="{canonical}">
               <link rel="canonical" href="{inertia}" data-inertia></head>
               <body><script data-page="app" type="application/json">{data}</script></body></html>"#
        );
        fs::write(temp.path().join(format!("page-{number}.html")), html).unwrap();
    };
    let import = |timestamp, status| {
        run(
            &[
                "import-ra-public-catalog",
                "page-2.html",
                "page-1.html",
                "--captured-at",
                timestamp,
            ],
            status,
        )
    };
    let first_time = "2026-01-01T00:00:00Z";
    let later_time = "2026-01-02T00:00:00Z";
    let page = |args: &[&str], status| {
        run(
            &[&["ra-public-catalog", "--system-id", "4"][..], args].concat(),
            status,
        )
    };
    assert!(page(&[], 0).is_null());
    assert!(page(&["--random"], 0).is_null());
    save(1, &[(8, "ΚΟΣΜΟΣ", 2), (5, "Ärger 100% _", 0)], None);
    save(
        2,
        &[(12, "Later Game", 1), (4, "Last in source order", 0)],
        None,
    );
    let original = import(first_time, 0);
    assert_eq!(original["updated"], true);
    assert_eq!(original["catalog"]["gameCount"], 4);
    let duplicate = import(later_time, 0);
    assert_eq!(duplicate["updated"], false);
    assert_eq!(duplicate["catalog"], original["catalog"]);
    let first = page(&["--limit", "1", "--achievements", "none"], 0);
    assert_eq!(first["matchingGames"], 2);
    assert_eq!(first["games"][0]["gameId"], 4);
    let cursor = first["nextCursor"].as_str().unwrap();
    let next = page(
        &["--limit", "1", "--achievements", "none", "--cursor", cursor],
        0,
    );
    assert_eq!(next["games"][0]["gameId"], 5);
    assert!(next["nextCursor"].is_null());
    page(&["--cursor", cursor], 1);
    assert_eq!(
        page(&["--query", "ÄRGER 100% _"], 0)["games"][0]["gameId"],
        5
    );
    assert_eq!(page(&["--query", "%_"], 0)["matchingGames"], 0);
    assert_eq!(page(&["--query", "12"], 0)["games"][0]["gameId"], 12);
    assert_eq!(page(&["--query", "Later"], 0)["games"][0]["gameId"], 12);
    for prefix in ["ΚΟΣ", "κος"] {
        assert_eq!(page(&["--query", prefix], 0)["games"][0]["gameId"], 8);
    }

    let draw = page(&["--random", "--achievements", "published"], 0);
    assert_eq!(draw["catalog"], original["catalog"]);
    assert_eq!(draw["matchingGames"], 2);
    assert_eq!(draw["games"].as_array().unwrap().len(), 1);
    assert!(matches!(draw["games"][0]["gameId"].as_u64(), Some(8 | 12)));
    assert!(draw["nextCursor"].is_null());

    let late_game = page(
        &["--random", "--query", "12", "--achievements", "published"],
        0,
    );
    assert_eq!(late_game["matchingGames"], 1);
    assert_eq!(late_game["games"][0]["gameId"], 12);
    assert!(late_game["nextCursor"].is_null());
    let empty = page(&["--random", "--query", "12", "--achievements", "none"], 0);
    assert_eq!(empty["catalog"], original["catalog"]);
    assert_eq!(empty["matchingGames"], 0);
    assert_eq!(empty["games"], json!([]));
    assert!(empty["nextCursor"].is_null());
    for args in [["--limit", "1"], ["--cursor", cursor]] {
        let outcome = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args([
                "--data-dir",
                "workspace",
                "ra-public-catalog",
                "--system-id",
                "4",
                "--random",
            ])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(outcome.status.code(), Some(2), "{outcome:?}");
    }
    assert_eq!(run(&["ra-library-games"], 0)["games"], json!([]));

    run(&["backup-workspace", "prior.sqlite3"], 0);
    save(
        2,
        &[(12, "Later Game", 1), (5, "Conflicting game", 1)],
        None,
    );
    import(later_time, 1);
    assert_eq!(page(&[], 0)["catalog"], original["catalog"]);
    let turkish_title = "İ".repeat(171);
    let replacement_rows = [(12, turkish_title.as_str(), 1), (33, "New addition", 1)];
    save(2, &replacement_rows, Some(json!({"user": {"id": 1}})));
    let signed_in = import(later_time, 1);
    assert!(
        signed_in["error"]["message"]
            .as_str()
            .unwrap()
            .contains("signed out")
    );
    assert_eq!(page(&[], 0)["catalog"], original["catalog"]);
    save(2, &replacement_rows, None);
    import(first_time, 1);
    assert_eq!(page(&[], 0)["catalog"], original["catalog"]);
    let database = temp.path().join("workspace/library.sqlite3");
    let library = rabbitden_core::Library::open(&database).await.unwrap();
    let db_options = SqliteConnectOptions::new().filename(&database);
    let mut db = SqliteConnection::connect_with(&db_options).await.unwrap();
    sqlx::query(
        "CREATE TRIGGER reject_catalog_addition BEFORE INSERT ON ra_public_system_games
         WHEN NEW.game_id = 33 BEGIN SELECT RAISE(ABORT, 'fixture write interruption'); END",
    )
    .execute(&mut db)
    .await
    .unwrap();
    let paths = [
        temp.path().join("page-1.html"),
        temp.path().join("page-2.html"),
    ];
    let failure = library
        .import_ra_public_system_catalog(&paths, later_time)
        .await
        .unwrap_err();
    assert!(
        failure.to_string().contains("fixture write interruption"),
        "{failure}"
    );
    drop(library);
    sqlx::query("DROP TRIGGER reject_catalog_addition")
        .execute(&mut db)
        .await
        .unwrap();
    db.close().await.unwrap();
    assert_eq!(page(&[], 0)["catalog"], original["catalog"]);
    assert_eq!(page(&["--query", "4"], 0)["games"][0]["gameId"], 4);

    let changed = import(later_time, 0);
    assert_eq!(changed["updated"], true);
    assert_eq!(
        page(&["--query", &turkish_title], 0)["games"][0]["gameId"],
        12
    );
    page(&["--achievements", "none", "--cursor", cursor], 1);
    assert_eq!(
        page(&["--query", "new addition"], 0)["games"][0]["gameId"],
        33
    );
    assert_eq!(page(&["--query", "4"], 0)["matchingGames"], 0);
    assert!(run(&["ra-public-catalog", "--system-id", "3"], 0).is_null());
    run(&["backup-workspace", "preserved.sqlite3"], 0);

    let replacement = [
        "prior.sqlite3",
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
    assert_eq!(page(&[], 0)["catalog"], original["catalog"]);
    assert_eq!(page(&["--query", "4"], 0)["games"][0]["gameId"], 4);
    let undo = [
        "preserved.sqlite3",
        "workspace",
        "--installed-backup",
        "prior.sqlite3",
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
    assert_eq!(page(&[], 0)["catalog"], changed["catalog"]);
    assert_eq!(page(&["--query", "33"], 0)["games"][0]["gameId"], 33);
}

#[test]
fn imports_all_saved_pages_beyond_the_direct_inspection_budget() {
    let temp = TempDir::new().unwrap();
    let route = "/system/18-nintendo-ds/games";
    let canonical = format!("https://retroachievements.org{route}");
    let mut pages = Vec::new();
    for number in 1..=33 {
        let url =
            format!("{route}?filter%5BachievementsPublished%5D=either&page%5Bnumber%5D={number}");
        let exact = format!("https://retroachievements.org{}", url.replace('&', "&amp;"));
        let data = json!({
            "component": "system/games", "url": url,
            "props": {
                "system": {"id": 18, "name": "Nintendo DS"},
                "paginatedGameListEntries": {
                    "currentPage": number, "lastPage": 33, "perPage": 1, "total": 33,
                    "unfilteredTotal": 33,
                    "items": [{"game": {"id": number, "title": format!("Game {number}"),
                        "achievementsPublished": 0, "system": {"id": 18}}}]
                }
            }
        });
        let path = temp.path().join(format!("page-{number}.html"));
        fs::write(
            &path,
            format!(
                r#"<html><head><link rel="canonical" href="{canonical}">
                   <link rel="canonical" href="{exact}" data-inertia></head><body>
                   <script type="application/json" data-page="app">{data}</script></body></html>"#
            ),
        )
        .unwrap();
        pages.push(path);
    }
    let publish = Command::new(env!("CARGO_BIN_EXE_raden"))
        .current_dir(temp.path())
        .args([
            "--data-dir",
            "workspace",
            "--json",
            "import-ra-public-catalog",
            "--captured-at",
            "2026-01-01T00:00:00Z",
        ])
        .args(pages.iter().rev())
        .output()
        .unwrap();
    assert!(publish.status.success(), "{publish:?}");
    let saved: Value = serde_json::from_slice(&publish.stdout).unwrap();
    assert_eq!(saved["catalog"]["gameCount"], 33);
    assert_eq!(saved["catalog"]["pages"][0]["page"], 1);
    assert_eq!(saved["catalog"]["pages"][32]["page"], 33);
    let query = Command::new(env!("CARGO_BIN_EXE_raden"))
        .current_dir(temp.path())
        .args([
            "--data-dir",
            "workspace",
            "--json",
            "ra-public-catalog",
            "--system-id",
            "18",
            "--query",
            "Game 33",
        ])
        .output()
        .unwrap();
    assert!(query.status.success(), "{query:?}");
    let page: Value = serde_json::from_slice(&query.stdout).unwrap();
    assert_eq!(page["matchingGames"], 1);
    assert_eq!(page["games"][0]["gameId"], 33);
}

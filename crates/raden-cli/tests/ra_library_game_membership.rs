use serde_json::{Value, json};
use std::{fs, process::Command};
use tempfile::TempDir;

#[test]
fn stores_membership_before_local_files_and_undoes_only_the_exact_removal() {
    let temp = TempDir::new().unwrap();
    let run = |args: &[&str], expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args(["--data-dir", "isolated workspace", "--json"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected), "{args:?} {output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let game =
        |args: &[&str], expected| run(&[&["ra-library-game", "81"][..], args].concat(), expected);
    let page = json!({
        "component": "game/[game]", "url": "/game/81",
        "props": {
            "game": {
                "id": 81, "title": "Fixture", "system": {"id": 4, "name": "Game Boy"},
                "achievementsPublished": 0, "releases": []
            },
            "backingGame": {"id": 81}, "initialView": "achievements",
            "isViewingPublishedAchievements": true, "selectableGameAchievementSets": []
        }
    });
    fs::write(
        temp.path().join("game.html"),
        format!(
            r#"<html><head><link rel="canonical" href="https://retroachievements.org/game/81"></head>
               <body><script data-page="app" type="application/json">{page}</script></body></html>"#
        ),
    )
    .unwrap();
    let save = ["save", "game.html", "--captured-at", "2026-01-01T00:00:00Z"];
    let launch = ["launch-mode", "--game-id", "81"];

    assert!(game(&[], 0).is_null());
    assert_eq!(
        run(&["ra-library-games"], 0),
        json!({"games": [], "nextAfterGameId": null})
    );
    assert!(game(&["remove"], 0).is_null());
    assert!(
        run(&["library"], 0)["entries"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    run(&["set-launch-mode", "hardcore", "--game-id", "81"], 0);
    let stored_launch = run(&launch, 0);
    run(&[&["ra-library-game", "82"][..], &save].concat(), 1);
    assert!(game(&[], 0).is_null());
    let saved = game(&save, 0);
    assert_eq!(saved["gameId"], 81);
    assert_eq!(saved["systemId"], 4);
    assert_eq!(saved["inLibrary"], true);
    assert_eq!(saved["sourceUrl"], "https://retroachievements.org/game/81");
    assert_eq!(saved["pageSha256"].as_str().unwrap().len(), 64);
    assert_eq!(game(&save, 0), saved);
    assert_eq!(game(&[], 0), saved);

    let mut second_page = page.clone();
    second_page["url"] = "/game/82".into();
    second_page["props"]["game"]["id"] = 82.into();
    second_page["props"]["game"]["title"] = "Fixture second game 100%_complete".into();
    second_page["props"]["backingGame"]["id"] = 82.into();
    fs::write(
        temp.path().join("second.html"),
        format!(
            r#"<html><head><link rel="canonical" href="https://retroachievements.org/game/82"></head>
               <body><script data-page="app" type="application/json">{second_page}</script></body></html>"#
        ),
    )
    .unwrap();
    let second = run(
        &[
            "ra-library-game",
            "82",
            "save",
            "second.html",
            "--captured-at",
            "2026-01-01T00:00:00Z",
        ],
        0,
    );
    let first_page = run(&["ra-library-games", "--limit", "1"], 0);
    assert_eq!(first_page["games"], json!([saved]));
    let continuation = first_page["nextAfterGameId"].as_u64().unwrap().to_string();
    assert_eq!(
        run(&["ra-library-games", "--after", &continuation], 0),
        json!({"games": [second], "nextAfterGameId": null})
    );
    for query in ["  SECOND  ", "82", "%_"] {
        assert_eq!(
            run(&["ra-library-games", "--limit", "1", "--query", query], 0),
            json!({"games": [second], "nextAfterGameId": null})
        );
    }
    assert_eq!(
        run(&["ra-library-games", "--query", "8"], 0)["games"],
        json!([])
    );
    let search = run(
        &["ra-library-games", "--limit", "1", "--query", "fixture"],
        0,
    );
    assert_eq!(search, first_page);
    assert_eq!(
        run(
            &[
                "ra-library-games",
                "--query",
                "fixture",
                "--after",
                &continuation
            ],
            0
        )["games"],
        json!([second])
    );
    assert!(
        run(&["library"], 0)["entries"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    fs::create_dir(temp.path().join("media")).unwrap();
    let source = temp.path().join("media/local.gb");
    let original_bytes = b"fixture game";
    fs::write(&source, original_bytes).unwrap();
    run(&["scan", "media"], 0);
    let copies = run(&["library"], 0);
    run(&["backup-workspace", "saved.sqlite3"], 0);
    let removed = game(&["remove"], 0);
    let first_id = removed["removalId"].as_str().unwrap();
    assert_eq!(removed["inLibrary"], false);
    assert_eq!(run(&["ra-library-games"], 0)["games"], json!([second]));
    assert_eq!(
        run(&["ra-library-games", "--query", "81"], 0)["games"],
        json!([])
    );
    assert_eq!(game(&["remove"], 0), removed);
    let human = Command::new(env!("CARGO_BIN_EXE_raden"))
        .current_dir(temp.path())
        .args([
            "--data-dir",
            "isolated workspace",
            "ra-library-game",
            "81",
            "remove",
        ])
        .output()
        .unwrap();
    assert!(human.status.success(), "{human:?}");
    let human = String::from_utf8(human.stdout).unwrap();
    assert!(human.contains(&format!(
        "With the same workspace options, run the ra-library-game 81 undo {first_id} subcommand."
    )));
    assert_eq!(run(&launch, 0), stored_launch);
    assert_eq!(run(&["library"], 0), copies);
    assert_eq!(fs::read(&source).unwrap(), original_bytes);

    let restored = game(&["undo", first_id], 0);
    assert_eq!(restored["state"], "restored");
    assert_eq!(restored["membership"], saved);
    assert_eq!(
        run(&["ra-library-games"], 0)["games"],
        json!([saved, second])
    );
    let removed_again = game(&["remove"], 0);
    let second_id = removed_again["removalId"].as_str().unwrap();
    assert_ne!(first_id, second_id);
    assert_eq!(game(&["undo", first_id], 1)["state"], "unavailable");
    assert_eq!(game(&[], 0), removed_again);
    game(&save, 0);
    assert_eq!(game(&["undo", second_id], 1)["state"], "unavailable");
    let final_removal = game(&["remove"], 0);
    run(&["backup-workspace", "preserved.sqlite3"], 0);

    let replace = [
        "saved.sqlite3",
        "isolated workspace",
        "--preserved-backup",
        "preserved.sqlite3",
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
    assert_eq!(game(&[], 0), saved);
    let undo = [
        "preserved.sqlite3",
        "isolated workspace",
        "--installed-backup",
        "saved.sqlite3",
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
    assert_eq!(game(&[], 0), final_removal);
    assert_eq!(run(&launch, 0), stored_launch);
    assert_eq!(run(&["library"], 0), copies);
    assert_eq!(fs::read(&source).unwrap(), original_bytes);
}

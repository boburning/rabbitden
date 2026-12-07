use serde_json::{Value, json};
use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};
use std::process::{Command, Output};
use tempfile::TempDir;

fn raden(temp: &TempDir, workspace: &str, args: &[&str]) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_raden"))
        .current_dir(temp.path())
        .args(["--data-dir", workspace, "--json"])
        .args(args)
        .output()
}

fn report(result: Output, expected: i32) -> serde_json::Result<Value> {
    assert_eq!(result.status.code(), Some(expected), "{result:?}");
    serde_json::from_slice(&result.stdout)
}

/// Pair each effective choice's value with the scope that supplied it.
fn sources(effective: &Value) -> Value {
    let choices = effective.as_object().into_iter().flatten();
    Value::Object(
        choices
            .filter_map(|(name, choice)| {
                let source = choice.get("source")?;
                Some((name.clone(), json!([choice["value"], source])))
            })
            .collect(),
    )
}

#[tokio::test]
async fn resolves_each_choice_from_the_narrowest_saved_scope() {
    let temp = TempDir::new().unwrap();
    let profiles = |workspace: &str, args: &[&str], expected| {
        let args = [&["notification-profiles"][..], args].concat();
        report(raden(&temp, workspace, &args).unwrap(), expected).unwrap()
    };
    let run = |args: &[&str], expected| profiles("workspace", args, expected);

    // Reads and refused changes leave no workspace behind.
    assert_eq!(run(&["effective"], 1)["error"]["code"], "filesystem_error");
    for refused in [
        &["set", "--game", "762"][..],
        &["set", "--device", " \t ", "--size", "small"],
        &["set", "--device", "Hand\u{7}held", "--size", "small"],
        &["set", "--device", &"x".repeat(65), "--size", "small"],
        &["set", "--device", "A\u{202e}B", "--size", "small"],
        &["set", "--device", "Hand\u{200b}", "--size", "small"],
    ] {
        assert_eq!(
            run(refused, 1)["error"]["code"],
            "invalid_notification_profile"
        );
    }
    assert_eq!(
        run(&["remove", "--device", "Handheld"], 1)["error"]["code"],
        "filesystem_error"
    );
    assert!(!temp.path().join("workspace").exists());

    run(
        &["set", "--preset", "quiet-story", "--placement", "top-left"],
        0,
    );

    // The schema refuses device names that RAbbitDen could not read back, so a
    // hand-edited database or replacement backup cannot hide a profile from the list.
    let database = temp.path().join("workspace/library.sqlite3");
    let mut connection =
        SqliteConnection::connect_with(&SqliteConnectOptions::new().filename(&database))
            .await
            .unwrap();
    for label in [
        "\tX".to_owned(),
        "\u{a0}X".to_owned(),
        "Y".repeat(65),
        "Z\u{7}".to_owned(),
        "A\u{202e}B".to_owned(),
        "N\0".to_owned(),
    ] {
        let error = sqlx::query(
            "INSERT INTO notification_profiles (game_id, device_label, size, updated_at)
             VALUES (0, ?, 'small', '2026-12-07T00:00:00Z')",
        )
        .bind(&label)
        .execute(&mut connection)
        .await
        .unwrap_err();
        assert_eq!(
            error
                .as_database_error()
                .and_then(|error| error.code())
                .as_deref(),
            Some("275"),
            "{label:?}"
        );
    }
    connection.close().await.unwrap();
    let device = run(
        &[
            "set",
            "--device",
            " Living room/TV ",
            "--size",
            "large",
            "--sound",
            "on",
        ],
        0,
    );
    assert_eq!(
        device["scope"],
        json!({"kind": "device", "gameId": null, "device": "Living room/TV"})
    );
    assert_eq!(device["profile"]["choices"]["badge"], Value::Null);
    // A preset fills the content choices and explicit options replace its values.
    let game = run(
        &[
            "set",
            "--game",
            "762",
            "--preset",
            "leaderboard-session",
            "--sound",
            "off",
        ],
        0,
    );
    assert_eq!(
        game["profile"]["choices"],
        json!({
            "placement": null, "size": null, "badge": true, "text": "title_only",
            "sound": false, "challengeIndicators": true, "measuredProgress": false,
            "leaderboardNotices": true
        })
    );
    run(
        &[
            "set",
            "--game",
            "762",
            "--device",
            "Living room/TV",
            "--placement",
            "bottom-center",
        ],
        0,
    );

    let both = run(
        &["effective", "--game", "762", "--device", "Living room/TV"],
        0,
    );
    assert_eq!(both["appliedToEmulator"], false);
    assert_eq!(
        sources(&both),
        json!({
            "placement": ["bottom_center", "game_on_device"],
            "size": ["large", "device"],
            "badge": [true, "game"],
            "text": ["title_only", "game"],
            "sound": [false, "game"],
            "challengeIndicators": [true, "game"],
            "measuredProgress": [false, "game"],
            "leaderboardNotices": [true, "game"],
        })
    );
    let kinds: Vec<_> = both["matchingScopes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|scope| scope["kind"].clone())
        .collect();
    assert_eq!(kinds, ["game_on_device", "game", "device", "everywhere"]);

    // Another game on the same device does not inherit game 762's profiles.
    let other_game = run(
        &["effective", "--game", "366", "--device", "Living room/TV"],
        0,
    );
    assert_eq!(
        sources(&other_game)["placement"],
        json!(["top_left", "everywhere"])
    );
    assert_eq!(sources(&other_game)["size"], json!(["large", "device"]));
    assert_eq!(sources(&other_game)["sound"], json!([true, "device"]));
    // Device labels match exactly after trimming.
    let other_device = run(
        &["effective", "--game", "762", "--device", "living room/tv"],
        0,
    );
    assert_eq!(sources(&other_device)["size"], json!(["medium", "default"]));
    assert_eq!(
        sources(&other_device)["placement"],
        json!(["top_left", "everywhere"])
    );

    // Inheriting a single choice falls back to the next scope; inheriting the last removes it.
    run(&["set", "--game", "762", "--sound", "inherit"], 0);
    let inherited = run(
        &["effective", "--game", "762", "--device", "Living room/TV"],
        0,
    );
    assert_eq!(sources(&inherited)["sound"], json!([true, "device"]));
    let removed = run(
        &[
            "set",
            "--game",
            "762",
            "--device",
            "Living room/TV",
            "--placement",
            "inherit",
        ],
        0,
    );
    assert_eq!(removed["profile"], Value::Null);
    assert_eq!(removed["removed"], true);
    assert_eq!(
        run(&["show", "--game", "762", "--device", "Living room/TV"], 0),
        Value::Null
    );

    // Pages continue in scope order, including a device label that contains `/`.
    let mut seen = Vec::new();
    let mut after: Option<String> = None;
    loop {
        let mut args = vec!["list", "--limit", "1"];
        if let Some(token) = &after {
            args.extend(["--after", token]);
        }
        let page = run(&args, 0);
        seen.push(page["profiles"][0]["scope"]["kind"].clone());
        match page["nextAfter"].as_str() {
            Some(token) => after = Some(token.to_owned()),
            None => break,
        }
    }
    assert_eq!(seen, ["everywhere", "device", "game"]);
    assert_eq!(
        run(&["list", "--after", "nonsense"], 1)["error"]["code"],
        "invalid_library_page"
    );

    // Workspace replacement carries the saved profiles.
    let everything = run(&["list"], 0);
    let workspace =
        |workspace: &str, args: &[&str]| report(raden(&temp, workspace, args).unwrap(), 0).unwrap();
    workspace("workspace", &["backup-workspace", "first.sqlite3"]);
    std::fs::create_dir(temp.path().join("restored")).unwrap();
    let preview = workspace(
        "workspace",
        &["preview-restore", "first.sqlite3", "restored"],
    );
    let fingerprint = preview["fingerprint"].as_str().unwrap();
    workspace(
        "workspace",
        &[
            "restore-workspace",
            "first.sqlite3",
            "restored",
            "--fingerprint",
            fingerprint,
        ],
    );
    assert_eq!(profiles("restored", &["list"], 0), everything);
    workspace("restored", &["backup-workspace", "preserved.sqlite3"]);
    run(&["remove", "--device", "Living room/TV"], 0);
    let changed = run(&["list"], 0);
    assert_ne!(changed, everything);
    workspace("workspace", &["backup-workspace", "incoming.sqlite3"]);
    let replacement = [
        "incoming.sqlite3",
        "restored",
        "--preserved-backup",
        "preserved.sqlite3",
    ];
    let preview = workspace(
        "workspace",
        &[&["preview-replace"][..], &replacement].concat(),
    );
    let fingerprint = preview["fingerprint"].as_str().unwrap();
    workspace(
        "workspace",
        &[
            &["replace-workspace"][..],
            &replacement,
            &["--fingerprint", fingerprint],
        ]
        .concat(),
    );
    assert_eq!(profiles("restored", &["list"], 0), changed);
}

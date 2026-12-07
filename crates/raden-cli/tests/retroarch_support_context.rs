use rabbitden_core::Library;
use serde_json::{Value, json};
use sqlx::{SqlitePool, sqlite::SqliteConnectOptions};
use std::{fs, path::Path, process::Command};

const RA_HASH: &str = "ce338fe6899778aacfc28414f2d9498b";

async fn import_listing(
    library: &Library,
    root: &Path,
    game_id: u32,
    captured_at: &str,
    hash: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let capture = root.join("capture.json");
    fs::write(
        &capture,
        json!({
            "formatVersion": 1, "systemId": 7, "pageGameId": game_id, "listedHashCount": 1,
            "title": "Synthetic cartridge", "capturedAt": captured_at,
            "sourceUrl": format!("https://retroachievements.org/game/{game_id}/hashes"),
            "hashes": [{"md5": hash, "labels": []}]
        })
        .to_string(),
    )?;
    Ok(library.import_ra_capture(&capture).await?.capture_sha256)
}

#[tokio::test]
async fn preserves_local_play_evidence_when_saved_listing_context_changes() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let games = root.join("games");
    fs::create_dir(&games).unwrap();
    let game = games.join("Private path.nes");
    let mut cartridge = vec![0; 16 + 16_384];
    cartridge[..5].copy_from_slice(b"NES\x1a\x01");
    fs::write(&game, &cartridge).unwrap();
    let database = root.join("workspace/library.sqlite3");
    let library = Library::open(&database).await.unwrap();
    library.scan(&games).await.unwrap();
    let copy = library.snapshot().await.unwrap().entries.remove(0);
    fs::write(
        root.join("observed.txt"),
        "The frontend closes from its main menu.",
    )
    .unwrap();
    fs::write(
        root.join("steps.txt"),
        "Open RetroArch.\r\nSelect the menu control.\r\n",
    )
    .unwrap();
    fs::write(root.join("expected.txt"), "The settings menu opens.").unwrap();
    let draft = |workspace: &str, attach: bool, version: &str, code| -> Value {
        let mut command = Command::new(env!("CARGO_BIN_EXE_raden"));
        command.current_dir(root).args([
            "--data-dir",
            workspace,
            "--json",
            "retroarch-frontend-report-draft",
            "--version",
            version,
            "--platform",
            "Linux x86-64",
            "--description",
            "observed.txt",
            "--steps",
            "steps.txt",
            "--expected",
            "expected.txt",
        ]);
        if attach {
            command.args(["--copy-id", &copy.id]);
        }
        let result = command.output().unwrap();
        assert_eq!(result.status.code(), Some(code), "{result:?}");
        serde_json::from_slice(&result.stdout).unwrap()
    };
    let run = |workspace: &str, code| -> Value {
        let result = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(root)
            .args([
                "--data-dir",
                workspace,
                "--json",
                "retroarch-support-context",
                &copy.id,
            ])
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(code), "{result:?}");
        serde_json::from_slice(&result.stdout).unwrap()
    };
    assert_eq!(
        run("absent-workspace", 1)["error"]["code"],
        "filesystem_error"
    );
    assert!(!root.join("absent-workspace").exists());
    assert_eq!(run("workspace", 0), json!({"state": "no_saved_play"}));
    let standalone = draft("absent-workspace", false, "1.20.0", 0);
    assert!(!root.join("absent-workspace").exists());
    assert!(standalone["historicalPlay"].is_null());
    assert_eq!(
        standalone["bugForm"],
        "https://github.com/libretro/RetroArch/issues/new?template=01-bug-report.yml"
    );
    let text = standalone["text"].as_str().unwrap();
    assert!(text.contains("No library copy selected."));
    assert!(text.contains("Description\n  The frontend closes from its main menu."));
    assert!(text.contains("Expected behavior\n  The settings menu opens."));
    assert!(
        text.contains("Steps to reproduce the bug\n  Open RetroArch.\n  Select the menu control.")
    );
    assert!(text.contains("Version/Commit\n  1.20.0"));
    assert!(text.contains("Present in the nightly version\n  I don't know"));
    for version in [
        "\u{a0}",
        "1.20.0\u{2028}build",
        "1.20.0\u{2029}build",
        "1.20.0\u{202e}",
    ] {
        assert_eq!(
            draft("absent-workspace", false, version, 1)["error"]["code"],
            "invalid_stored_data"
        );
    }
    assert_eq!(
        draft("workspace", true, "1.20.0", 0)["historicalPlay"]["state"],
        "no_saved_play"
    );

    let pool = SqlitePool::connect_with(SqliteConnectOptions::new().filename(&database))
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO last_retroarch_play
         (copy_id, session_id, source_sha256, system_id, page_game_id, ra_hash, started_at, launch_order)
         VALUES (?, ?, ?, 7, 111, ?, ?, 1)",
    )
    .bind(&copy.id)
    .bind("a".repeat(32))
    .bind(&copy.sha256)
    .bind(RA_HASH)
    .bind("2026-01-01T00:00:00Z")
    .execute(&pool)
    .await
    .unwrap();

    let revision = library.library_overview().await.unwrap().revision;
    let unlisted = run("workspace", 0);
    assert_eq!(
        unlisted,
        json!({
            "state": "observed_play", "systemId": 7, "pageGameId": 111,
            "sourceUrl": "https://retroachievements.org/game/111/hashes", "raHash": RA_HASH,
            "startedAt": "2026-01-01T00:00:00.000000000Z",
            "currentListing": {"state": "unlisted"}
        })
    );
    assert_eq!(library.library_overview().await.unwrap().revision, revision);
    let attached = draft("workspace", true, "1.20.1", 0);
    assert_eq!(attached["historicalPlay"], unlisted);
    let text = attached["text"].as_str().unwrap();
    assert!(text.contains("Version/Commit\n  1.20.1"));
    assert!(text.contains("2026-01-01T00:00:00.000000000Z. This is historical context."));
    assert!(text.contains(RA_HASH));
    for private in [&copy.id, &"a".repeat(32), &"Private path.nes".to_owned()] {
        assert!(!attached.to_string().contains(private));
    }
    assert_eq!(library.library_overview().await.unwrap().revision, revision);
    let capture = import_listing(&library, root, 111, "2026-01-02T00:00:00Z", RA_HASH)
        .await
        .unwrap();
    assert_eq!(
        run("workspace", 0)["currentListing"],
        json!({"state": "same_page", "captureSha256": capture})
    );
    sqlx::query(
        "INSERT INTO ra_catalog_captures (system_id, page_game_id, title, captured_at, capture_sha256)
         SELECT system_id, 0, title, captured_at, capture_sha256
         FROM ra_catalog_captures WHERE system_id = 7 AND page_game_id = 111",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO ra_catalog_hashes (system_id, page_game_id, ra_hash, labels)
         VALUES (7, 0, ?, '[]')",
    )
    .bind(RA_HASH)
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(run("workspace", 1)["error"]["code"], "invalid_stored_data");
    sqlx::query("DELETE FROM ra_catalog_hashes WHERE system_id = 7 AND page_game_id = 0")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM ra_catalog_captures WHERE system_id = 7 AND page_game_id = 0")
        .execute(&pool)
        .await
        .unwrap();

    let set_labels =
        "UPDATE ra_catalog_hashes SET labels = ? WHERE system_id = 7 AND page_game_id = 111";
    let private_text = "/private/example";
    sqlx::query(set_labels)
        .bind(json!(private_text).to_string())
        .execute(&pool)
        .await
        .unwrap();
    let invalid_labels = run("workspace", 1);
    assert_eq!(invalid_labels["error"]["code"], "invalid_stored_data");
    assert!(!invalid_labels.to_string().contains(private_text));
    sqlx::query(set_labels)
        .bind("[]")
        .execute(&pool)
        .await
        .unwrap();

    import_listing(&library, root, 112, "2026-01-03T00:00:00Z", RA_HASH)
        .await
        .unwrap();
    assert_eq!(
        run("workspace", 0)["currentListing"],
        json!({"state": "conflicting"})
    );
    import_listing(&library, root, 111, "2026-01-04T00:00:00Z", &"1".repeat(32))
        .await
        .unwrap();
    let reassigned = run("workspace", 0);
    assert_eq!(reassigned["pageGameId"], 111);
    assert_eq!(reassigned["raHash"], RA_HASH);
    assert_eq!(
        reassigned["currentListing"],
        json!({"state": "different_page", "pageGameId": 112})
    );

    sqlx::query("UPDATE last_retroarch_play SET started_at = ?")
        .bind("bad\x1b[2J")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(run("workspace", 1)["error"]["code"], "invalid_stored_data");
    sqlx::query("UPDATE last_retroarch_play SET started_at = ?")
        .bind("2026-01-01T00:00:00Z")
        .execute(&pool)
        .await
        .unwrap();
    cartridge[16] = 42;
    fs::write(&game, cartridge).unwrap();
    library.scan(&games).await.unwrap();
    let changed = library.snapshot().await.unwrap().entries.remove(0);
    assert_eq!(changed.id, copy.id);
    assert_ne!(changed.sha256, copy.sha256);
    assert_eq!(run("workspace", 0), json!({"state": "no_saved_play"}));
}

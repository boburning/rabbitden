use rabbitden_core::Library;
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

const BPS: &[u8] = b"BPS1\x10\xff\x10\xff\x80\xbc\x81\x2a\x78\x7e\x82\xf4\x8d\xaf\x63\x4d\xe1\xee\x6a\x64\xaf\x0e\x15";
const SAME_OUTPUT_BPS: &[u8] = b"BPS1\x10\xff\x10\xff\x83alt\xbc\x81\x2a\x78\x7e\x82\xf4\x8d\xaf\x63\x4d\xe1\xee\x6a\xb0\xca\x68\x79";
const IPS: &[u8] = b"PATCH\x00\x00\x10\x00\x01\x2aEOF";

async fn import_listing(
    library: &Library,
    root: &Path,
    captured_at: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = root.join("listing.json");
    fs::write(
        &path,
        json!({
            "formatVersion": 1, "systemId": 7, "pageGameId": 111, "listedHashCount": 1,
            "title": "Synthetic cartridge", "capturedAt": captured_at,
            "sourceUrl": "https://retroachievements.org/game/111/hashes",
            "hashes": [{"md5": "1fa1a68d91c777b236f25a4f5f5b6f8a", "labels": []}]
        })
        .to_string(),
    )?;
    library.import_ra_capture(&path).await?;
    Ok(())
}

#[tokio::test]
async fn reviews_then_records_only_the_exact_local_nes_patch() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let raden = |workspace: Option<&str>, args: &[&str], input: Option<&[u8]>, code| -> Value {
        let mut child = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(&root)
            .env("XDG_DATA_HOME", root.join("channel-data"))
            .env("XDG_CONFIG_HOME", root.join("channel-config"))
            .env("XDG_CACHE_HOME", root.join("channel-cache"))
            .args(
                workspace
                    .into_iter()
                    .flat_map(|directory| ["--data-dir", directory]),
            )
            .arg("--json")
            .args(args)
            .stdin(if input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        if let Some(input) = input {
            child.stdin.take().unwrap().write_all(input).unwrap();
        }
        let result = child.wait_with_output().unwrap();
        assert_eq!(result.status.code(), Some(code), "{args:?}: {result:?}");
        serde_json::from_slice(&result.stdout).unwrap()
    };
    let games = root.join("games");
    fs::create_dir(&games).unwrap();
    let source_path = games.join("source.nes");
    let save_path = games.join("source.srm");
    let mut source = vec![0; 16 + 16_384];
    source[..5].copy_from_slice(b"NES\x1a\x01");
    let mut expected = source.clone();
    expected[16] = 42;
    fs::write(&source_path, &source).unwrap();
    fs::write(&save_path, b"original save").unwrap();
    fs::write(root.join("local.bps"), BPS).unwrap();
    fs::write(root.join("alternative.bps"), SAME_OUTPUT_BPS).unwrap();
    fs::write(root.join("local.ips"), IPS).unwrap();
    let library = Library::open(root.join("workspace/library.sqlite3"))
        .await
        .unwrap();
    library.scan(&games).await.unwrap();
    let original = library
        .snapshot()
        .await
        .unwrap()
        .entries
        .into_iter()
        .find(|entry| Path::new(&entry.path) == source_path)
        .unwrap();
    import_listing(&library, &root, "2026-01-01T00:00:00Z")
        .await
        .unwrap();
    let review = |patch, ips: bool, workspace, code| {
        let mut args = vec![
            "nes-patch",
            "review",
            &original.id,
            patch,
            "--source-sha256",
            &original.sha256,
            "--page-game-id",
            "111",
        ];
        if ips {
            args.extend(["--ips-source-sha256", &original.sha256]);
        }
        raden(Some(workspace), &args, None, code)
    };
    let save = |patch: &str, output: &str, evidence: &Value, code| {
        let input = serde_json::to_vec(evidence).unwrap();
        raden(
            Some("workspace"),
            &["nes-patch", "save", patch, output],
            Some(&input),
            code,
        )
    };

    let revision = library.library_overview().await.unwrap().revision;
    review("local.bps", false, "absent-workspace", 1);
    assert!(!root.join("absent-workspace").exists());
    let bps = review("local.bps", false, "workspace", 0);
    let equivalent = review("alternative.bps", false, "workspace", 0);
    assert_eq!(bps["state"], "ready");
    assert_eq!(
        bps["review"]["outputSha256"],
        equivalent["review"]["outputSha256"]
    );
    assert_ne!(
        bps["review"]["patchSha256"],
        equivalent["review"]["patchSha256"]
    );
    assert_eq!(library.library_overview().await.unwrap().revision, revision);
    assert!(
        library
            .prepared_copy_history(&original.id, None)
            .await
            .unwrap()
            .copies
            .is_empty()
    );
    assert_eq!(
        save("alternative.bps", "games/stale.nes", &bps, 1)["state"],
        "review_changed"
    );
    assert!(!games.join("stale.nes").exists());
    assert_eq!(
        save("local.bps", "outside.nes", &bps, 1)["error"]["code"],
        "invalid_stored_data"
    );
    assert!(!root.join("outside.nes").exists());

    let rejected = raden(
        Some("absent-workspace"),
        &["nes-patch", "save", "local.bps", "no.nes"],
        Some(&serde_json::to_vec(&bps).unwrap()),
        1,
    );
    assert!(rejected["error"].is_object());
    #[cfg(target_os = "linux")]
    {
        let missing_channel = raden(
            None,
            &["nes-patch", "save", "local.bps", "no.nes"],
            Some(&serde_json::to_vec(&bps).unwrap()),
            1,
        );
        assert_eq!(missing_channel["error"]["code"], "filesystem_error");
        assert!(!root.join("channel-data").exists());
    }
    let invalid = raden(
        Some("absent-workspace"),
        &["nes-patch", "save", "local.bps", "no.nes"],
        Some(&[b' '; 4097]),
        1,
    );
    assert_eq!(invalid["error"]["code"], "invalid_stored_data");
    assert!(!root.join("absent-workspace").exists());

    import_listing(&library, &root, "2026-02-01T00:00:00Z")
        .await
        .unwrap();
    assert_eq!(
        save("local.bps", "games/stale.nes", &bps, 1)["state"],
        "review_changed"
    );
    assert!(!games.join("stale.nes").exists());
    let bps = review("local.bps", false, "workspace", 0);
    assert_eq!(
        save("local.bps", "games/source.nes", &bps, 1)["state"],
        "output_exists"
    );
    let ips = review("local.ips", true, "workspace", 0);
    assert_eq!(ips["review"]["ipsSourceSha256"], original.sha256);
    for (format, patch, evidence) in [("bps", "local.bps", &bps), ("ips", "local.ips", &ips)] {
        let output = format!("games/{format}.nes");
        let saved = save(patch, &output, evidence, 0);
        assert_eq!(saved["state"], "saved");
        assert_eq!(saved["copy"]["patch"]["format"], format);
        assert_eq!(
            saved["copy"]["outputSha256"],
            evidence["review"]["outputSha256"]
        );
        assert_eq!(fs::read(root.join(&output)).unwrap(), expected);
        let output = saved["output"].as_str().unwrap();
        let opened = raden(
            Some("workspace"),
            &[
                "prepared-copy-history",
                &original.id,
                "open",
                output,
                "--source-sha256",
                &original.sha256,
            ],
            None,
            0,
        );
        assert_eq!(opened["state"], "opened");
        assert_eq!(opened["entry"]["sha256"], saved["copy"]["outputSha256"]);
    }
    assert_eq!(
        library
            .prepared_copy_history(&original.id, None)
            .await
            .unwrap()
            .copies
            .len(),
        2
    );
    assert_eq!(fs::read(source_path).unwrap(), source);
    assert_eq!(fs::read(save_path).unwrap(), b"original save");
    assert_eq!(fs::read(root.join("local.bps")).unwrap(), BPS);
    assert_eq!(fs::read(root.join("local.ips")).unwrap(), IPS);
}

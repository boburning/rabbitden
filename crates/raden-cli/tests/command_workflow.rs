use serde_json::Value;
use std::{fs, process::Command};
use tempfile::TempDir;

#[test]
fn cli_json_scans_and_reads_the_same_database_without_network() {
    let temp = TempDir::new().unwrap();
    let data = temp.path().join("state");
    let games = temp.path().join("games");
    fs::create_dir(&games).unwrap();
    fs::write(games.join("fixture.bin"), b"abc").unwrap();
    let run = |command: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .arg("--data-dir")
            .arg("state")
            .arg("--json")
            .args(command)
            .output()
            .unwrap()
    };
    let doctor = run(&["doctor"]);
    assert!(doctor.status.success());
    let doctor: Value = serde_json::from_slice(&doctor.stdout).unwrap();
    assert_eq!(doctor["capabilities"]["raIdentification"], false);
    assert!(doctor["channel"].is_null());
    assert!(!data.exists(), "doctor must not create app storage");
    let scan = run(&["scan", games.to_str().unwrap()]);
    assert!(
        scan.status.success(),
        "{}",
        String::from_utf8_lossy(&scan.stderr)
    );
    let report: Value = serde_json::from_slice(&scan.stdout).unwrap();
    assert_eq!(report["filesAdded"], 1);
    let library = run(&["library"]);
    assert!(library.status.success());
    let snapshot: Value = serde_json::from_slice(&library.stdout).unwrap();
    assert_eq!(snapshot["entries"][0]["compatibility"], "not_checked");
    assert_eq!(snapshot["entries"][0]["sizeBytes"], 3);
    let missing = run(&["scan", games.join("missing").to_str().unwrap()]);
    assert_eq!(missing.status.code(), Some(1));
    let error: Value = serde_json::from_slice(&missing.stdout).unwrap();
    assert!(error["error"]["code"].is_string());
    assert_eq!(fs::read(games.join("fixture.bin")).unwrap(), b"abc");
}

#[test]
fn doctor_reports_distinct_channel_namespaces() {
    let doctor = |channel: &str| {
        let result = Command::new(env!("CARGO_BIN_EXE_raden"))
            .args(["--channel", channel, "doctor", "--json"])
            .output()
            .unwrap();
        assert!(result.status.success());
        serde_json::from_slice::<Value>(&result.stdout).unwrap()
    };
    let stable = doctor("stable");
    let preview = doctor("preview");
    assert_eq!(stable["channel"], "stable");
    assert_eq!(preview["channel"], "preview");
    assert_eq!(stable["applicationId"], "io.github.boburning.rabbitden");
    assert_eq!(
        preview["applicationId"],
        "io.github.boburning.rabbitden.preview"
    );
    for key in ["dataDirectory", "configDirectory", "cacheDirectory"] {
        assert!(stable[key].is_string());
        assert!(preview[key].is_string());
        assert_ne!(stable[key], preview[key]);
    }
    let ambiguous = Command::new(env!("CARGO_BIN_EXE_raden"))
        .args(["--channel", "preview", "--data-dir", "workspace", "doctor"])
        .output()
        .unwrap();
    assert_eq!(ambiguous.status.code(), Some(2));
}

#[cfg(target_os = "linux")]
#[test]
fn a_default_preview_workspace_keeps_stable_and_bootstrap_inventories_untouched() {
    let temp = TempDir::new().unwrap();
    let data = temp.path().join("data");
    let stable_games = temp.path().join("stable-games");
    let preview_games = temp.path().join("preview-games");
    fs::create_dir(&stable_games).unwrap();
    fs::create_dir(&preview_games).unwrap();
    fs::write(stable_games.join("stable.bin"), b"stable source").unwrap();
    fs::write(preview_games.join("preview.bin"), b"preview source").unwrap();
    let run = |command: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .env("HOME", temp.path())
            .env("XDG_DATA_HOME", &data)
            .env("XDG_CONFIG_HOME", temp.path().join("config"))
            .env("XDG_CACHE_HOME", temp.path().join("cache"))
            .args(command)
            .arg("--json")
            .output()
            .unwrap();
        assert!(output.status.success(), "{:?}", output);
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let bootstrap = data.join("rabbitden");
    run(&[
        "--data-dir",
        bootstrap.to_str().unwrap(),
        "scan",
        stable_games.to_str().unwrap(),
    ]);
    let original_bootstrap = fs::read(bootstrap.join("library.sqlite3")).unwrap();

    run(&["scan", stable_games.to_str().unwrap()]);
    let stable = run(&["library"]);
    assert_eq!(stable["entries"][0]["relativePath"], "stable.bin");
    assert_eq!(
        run(&["--channel", "preview", "library"])["entries"],
        serde_json::json!([])
    );
    run(&[
        "--channel",
        "preview",
        "scan",
        preview_games.to_str().unwrap(),
    ]);
    let preview = run(&["--channel", "preview", "library"]);
    assert_eq!(preview["entries"][0]["relativePath"], "preview.bin");
    assert_eq!(run(&["library"]), stable);
    assert_eq!(
        fs::read(bootstrap.join("library.sqlite3")).unwrap(),
        original_bootstrap
    );
}

#[test]
fn full_name_binary_uses_the_same_cli() {
    let output = Command::new(env!("CARGO_BIN_EXE_rabbitden"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("raden 0.1.0"));
}

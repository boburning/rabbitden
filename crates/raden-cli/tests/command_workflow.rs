use serde_json::Value;
use std::{
    fs,
    process::{Command, Stdio},
};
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
    let moved = temp.path().join("moved games");
    fs::rename(&games, &moved).unwrap();
    let rebound = run(&[
        "rebind",
        report["rootId"].as_str().unwrap(),
        moved.to_str().unwrap(),
    ]);
    assert!(rebound.status.success(), "{rebound:?}");
    let rebound: Value = serde_json::from_slice(&rebound.stdout).unwrap();
    assert_eq!(rebound["rootId"], report["rootId"]);
    assert_eq!(rebound["filesUnchanged"], 1);
    let relocated: Value = serde_json::from_slice(&run(&["library"]).stdout).unwrap();
    assert_eq!(relocated["entries"][0]["id"], snapshot["entries"][0]["id"]);
    assert_eq!(fs::read(moved.join("fixture.bin")).unwrap(), b"abc");

    let jobs = run(&["scan-jobs"]);
    assert!(jobs.status.success(), "{jobs:?}");
    let jobs: Value = serde_json::from_slice(&jobs.stdout).unwrap();
    assert_eq!(jobs[0]["state"], "completed");
    assert_eq!(jobs[0]["filesExamined"], 1);
    assert_eq!(jobs[0]["rebindRootId"], report["rootId"]);
    let id = jobs[0]["id"].as_str().unwrap();
    let retry = run(&["retry-scan", id]);
    assert_eq!(retry.status.code(), Some(1));
    let error: Value = serde_json::from_slice(&retry.stdout).unwrap();
    assert_eq!(error["error"]["code"], "scan_job_not_retryable");
}

#[test]
fn concurrent_first_open_migrates_one_workspace() {
    let temp = TempDir::new().unwrap();
    let workspace = temp.path().join("new");
    let processes: Vec<_> = (0..6)
        .map(|_| {
            Command::new(env!("CARGO_BIN_EXE_raden"))
                .arg("--data-dir")
                .arg(&workspace)
                .args(["--json", "scan-jobs"])
                .stdout(Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    let outputs: Vec<_> = processes
        .into_iter()
        .map(|process| process.wait_with_output().unwrap())
        .collect();
    for output in outputs {
        assert!(output.status.success(), "{output:?}");
        let jobs: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(jobs, serde_json::json!([]));
    }
}

#[cfg(unix)]
#[test]
fn an_explicit_database_alias_uses_the_resolved_workspace_or_fails_before_creation() {
    let temp = TempDir::new().unwrap();
    let alias = temp.path().join("alias");
    let real = temp.path().join("real");
    let files = temp.path().join("files");
    for directory in [&alias, &real, &files] {
        fs::create_dir(directory).unwrap();
    }
    fs::write(files.join("source.bin"), b"sample").unwrap();
    let database = real.join("library.sqlite3");
    std::os::unix::fs::symlink(&database, alias.join("library.sqlite3")).unwrap();
    let run = |workspace: &std::path::Path, args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_raden"))
            .arg("--data-dir")
            .arg(workspace)
            .arg("--json")
            .args(args)
            .output()
            .unwrap()
    };
    let scan = ["scan", files.to_str().unwrap()];
    let rejected = run(&alias, &scan);
    assert_eq!(rejected.status.code(), Some(1));
    let error: Value = serde_json::from_slice(&rejected.stdout).unwrap();
    assert_eq!(error["error"]["code"], "filesystem_error");
    assert!(!database.exists());
    assert_eq!(fs::read_dir(&alias).unwrap().count(), 1);
    assert_eq!(fs::read_dir(&real).unwrap().count(), 0);

    let accepted = run(&real, &scan);
    assert!(accepted.status.success(), "{accepted:?}");
    let linked_jobs = run(&alias, &["scan-jobs"]);
    assert!(linked_jobs.status.success(), "{linked_jobs:?}");
    assert_eq!(linked_jobs.stdout, run(&real, &["scan-jobs"]).stdout);
    assert_eq!(fs::read_dir(&alias).unwrap().count(), 1);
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
    for args in [
        ["--channel", "preview", "--data-dir", "workspace", "doctor"],
        ["doctor", "--channel", "preview", "--data-dir", "workspace"],
        ["--channel", "preview", "doctor", "--data-dir", "workspace"],
        ["--data-dir", "workspace", "doctor", "--channel", "preview"],
    ] {
        let ambiguous = Command::new(env!("CARGO_BIN_EXE_raden"))
            .args(args)
            .output()
            .unwrap();
        assert_eq!(ambiguous.status.code(), Some(2), "{args:?}");
    }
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
    let invoke = |command: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_raden"))
            .env("HOME", temp.path())
            .env("XDG_DATA_HOME", &data)
            .env("XDG_CONFIG_HOME", temp.path().join("config"))
            .env("XDG_CACHE_HOME", temp.path().join("cache"))
            .args(command)
            .arg("--json")
            .output()
            .unwrap()
    };
    let run = |command: &[&str]| {
        let output = invoke(command);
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
    let stable_doctor = run(&["doctor"]);
    let stable_db = std::path::Path::new(stable_doctor["databasePath"].as_str().unwrap());
    let preview_doctor = run(&["--channel", "preview", "doctor"]);
    let preview_data = std::path::Path::new(preview_doctor["dataDirectory"].as_str().unwrap());
    let scan_preview = [
        "--channel",
        "preview",
        "scan",
        preview_games.to_str().unwrap(),
    ];
    let reject_preview = || {
        let output = invoke(&scan_preview);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(failure["error"]["code"], "filesystem_error");
    };
    let stable_bytes = fs::read(stable_db).unwrap();
    fs::create_dir_all(preview_data.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(stable_db.parent().unwrap(), preview_data).unwrap();
    reject_preview();
    fs::remove_file(preview_data).unwrap();
    fs::create_dir(preview_data).unwrap();
    for name in [
        "library.sqlite3",
        "library.sqlite3-wal",
        "library.sqlite3-shm",
    ] {
        let preview_file = preview_data.join(name);
        fs::hard_link(bootstrap.join("library.sqlite3"), &preview_file).unwrap();
        reject_preview();
        fs::remove_file(preview_file).unwrap();
    }
    assert_eq!(fs::read(stable_db).unwrap(), stable_bytes);
    assert_eq!(
        run(&["--channel", "preview", "library"])["entries"],
        serde_json::json!([])
    );
    run(&scan_preview);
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

use serde_json::Value;
use std::{
    fs,
    io::{BufRead, BufReader},
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError},
    thread,
    time::{Duration, Instant},
};

const REPORT_TIMEOUT: Duration = Duration::from_secs(15);
const QUIET_WINDOW: Duration = Duration::from_secs(1);

fn raden(workspace: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_raden"));
    command.arg("--data-dir").arg(workspace).arg("--json");
    command
}

#[expect(
    clippy::expect_used,
    reason = "A failed command or invalid response fails the fixture"
)]
fn read_json(command: &mut Command) -> Value {
    let result = command.output().expect("run RADen");
    assert!(result.status.success(), "{result:?}");
    serde_json::from_slice(&result.stdout).expect("read RADen JSON")
}

struct WatchProcess {
    child: Child,
    lines: Receiver<String>,
}

impl WatchProcess {
    #[expect(
        clippy::expect_used,
        reason = "A missing watcher or output pipe fails the fixture"
    )]
    fn start(workspace: &Path, root: &Value, arguments: &[&str]) -> Self {
        let mut child = raden(workspace)
            .args(["watch-root", root.as_str().expect("root ID")])
            .args(arguments)
            .stdout(Stdio::piped())
            .spawn()
            .expect("start watch-root");
        let output = child.stdout.take().expect("watch-root stdout pipe");
        let (sender, lines) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(output).lines() {
                let Ok(line) = line else { break };
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        Self { child, lines }
    }

    #[expect(
        clippy::expect_used,
        reason = "A missing report or invalid JSON fails the fixture"
    )]
    fn read_before(&self, deadline: Instant) -> Value {
        let remaining = deadline.saturating_duration_since(Instant::now());
        assert!(
            !remaining.is_zero(),
            "Timed out waiting for the required watch-root report"
        );
        let line = self
            .lines
            .recv_timeout(remaining)
            .expect("read next watch-root report before deadline");
        serde_json::from_str(&line).expect("read watch-root JSON")
    }

    fn wait_for_scan(&self, deadline: Instant, trigger: &str, expected_files: u64) -> Value {
        loop {
            let report = self.read_before(deadline);
            let count = scanned_files(&report, trigger);
            assert!((1..=expected_files).contains(&count), "{report}");
            if count == expected_files {
                return report;
            }
        }
    }
}

impl Drop for WatchProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[expect(clippy::expect_used, reason = "Invalid report counts fail the fixture")]
fn scanned_files(report: &Value, trigger: &str) -> u64 {
    assert_eq!(report["trigger"], trigger, "{report}");
    assert_eq!(report["scan"]["complete"], true, "{report}");
    report["scan"]["filesScanned"]
        .as_u64()
        .expect("watch-root scan count")
}

#[test]
fn notifications_refresh_nested_files_without_reacting_to_the_workspaces_own_writes() {
    let scratch = tempfile::tempdir().unwrap();
    let folder = scratch.path().join("source");
    let workspace = folder.join("workspace");
    let nested = (0..12).fold(folder.clone(), |path, index| {
        path.join(format!("nested-{index}"))
    });
    fs::create_dir_all(&nested).unwrap();
    let first = nested.join("fixture.bin");
    fs::write(&first, b"unchanged").unwrap();
    let scan = read_json(raden(&workspace).arg("scan").arg(&folder));
    let watch = WatchProcess::start(&workspace, &scan["rootId"], &["--reconcile-seconds", "300"]);
    assert_eq!(
        watch.read_before(Instant::now() + REPORT_TIMEOUT)["trigger"],
        "startup"
    );
    assert!(matches!(
        watch.lines.recv_timeout(QUIET_WINDOW),
        Err(RecvTimeoutError::Timeout)
    ));
    let deadline = Instant::now() + REPORT_TIMEOUT;
    for number in 0..8 {
        fs::write(nested.join(format!("new-{number}.bin")), b"new contents").unwrap();
    }
    fs::write(workspace.join("real-file.bin"), b"another user file").unwrap();
    // The interval is intentionally longer than the test timeout.
    // Only a real filesystem hint can trigger this refresh.
    watch.wait_for_scan(deadline, "notification", 10);
    // Allow trailing notifications only for unchanged scans within the original budget.
    // A watcher that keeps reacting to its own writes never reaches the quiet window.
    loop {
        assert!(
            deadline.saturating_duration_since(Instant::now()) >= QUIET_WINDOW,
            "watch-root did not settle after the user writes"
        );
        match watch.lines.recv_timeout(QUIET_WINDOW) {
            Err(RecvTimeoutError::Timeout) => break,
            Ok(line) => {
                let trailing: Value = serde_json::from_str(&line).unwrap();
                assert_eq!(scanned_files(&trailing, "notification"), 10, "{trailing}");
                assert_eq!(trailing["scan"]["filesUnchanged"], 10, "{trailing}");
            }
            Err(other) => panic!("watch-root stopped after the notification: {other}"),
        }
    }
    let inventory = read_json(raden(&workspace).arg("library"));
    let entries = inventory["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 10);
    assert!(
        entries
            .iter()
            .any(|entry| entry["fileName"] == "real-file.bin")
    );
    assert_eq!(fs::read(first).unwrap(), b"unchanged");
}

#[test]
fn periodic_refresh_recovers_missed_events_and_refuses_a_different_directory_at_the_same_path() {
    let scratch = tempfile::tempdir().unwrap();
    let folder = scratch.path().join("source");
    let workspace = scratch.path().join("workspace");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("initial.bin"), b"original").unwrap();
    let scan = read_json(raden(&workspace).arg("scan").arg(&folder));
    let watch = WatchProcess::start(
        &workspace,
        &scan["rootId"],
        &["--periodic-only", "--reconcile-seconds", "1"],
    );
    assert_eq!(
        watch.read_before(Instant::now() + REPORT_TIMEOUT)["trigger"],
        "startup"
    );
    fs::write(folder.join("added.bin"), b"added without a notification").unwrap();
    let periodic = watch.wait_for_scan(Instant::now() + REPORT_TIMEOUT, "periodic", 2);
    let mut last_scan = periodic["scan"].clone();
    let observed = read_json(raden(&workspace).arg("library"));
    #[cfg(unix)]
    fs::remove_dir_all(&folder).unwrap();
    #[cfg(windows)]
    fs::rename(&folder, scratch.path().join("original-folder")).unwrap();
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("wrong.bin"), b"another directory").unwrap();
    let deadline = Instant::now() + REPORT_TIMEOUT;
    loop {
        let report = watch.read_before(deadline);
        if report.get("error").is_some() {
            assert_eq!(report["error"]["code"], "root_binding_changed", "{report}");
            break;
        }
        // A refresh may have completed on the original directory before its replacement.
        assert_eq!(scanned_files(&report, "periodic"), 2, "{report}");
        assert_eq!(report["scan"]["filesUnchanged"], 2, "{report}");
        last_scan = report["scan"].clone();
    }
    let after_refusal = read_json(raden(&workspace).arg("library"));
    assert_eq!(after_refusal["lastScan"], last_scan);
    if observed["lastScan"] == last_scan {
        assert_eq!(after_refusal, observed);
    } else {
        // Reports identify the last valid scan. Ignore only the timestamps it advances.
        let without_scan_metadata = |mut inventory: Value| {
            inventory.as_object_mut().unwrap().remove("lastScan");
            for root in inventory["roots"].as_array_mut().unwrap() {
                root.as_object_mut().unwrap().remove("lastScannedAt");
            }
            for entry in inventory["entries"].as_array_mut().unwrap() {
                entry.as_object_mut().unwrap().remove("scannedAt");
            }
            inventory
        };
        assert_eq!(
            without_scan_metadata(after_refusal),
            without_scan_metadata(observed)
        );
    }
    assert_eq!(
        fs::read(folder.join("wrong.bin")).unwrap(),
        b"another directory"
    );
}

use serde_json::Value;
use std::{
    fs,
    io::{BufRead, BufReader},
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError},
    thread,
    time::Duration,
};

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
    fn read(&self) -> Value {
        let line = self
            .lines
            .recv_timeout(Duration::from_secs(15))
            .expect("read next watch-root report");
        serde_json::from_str(&line).expect("read watch-root JSON")
    }
}

impl Drop for WatchProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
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
    assert_eq!(watch.read()["trigger"], "startup");
    assert!(matches!(
        watch.lines.recv_timeout(Duration::from_secs(1)),
        Err(RecvTimeoutError::Timeout)
    ));
    for number in 0..8 {
        fs::write(nested.join(format!("new-{number}.bin")), b"new contents").unwrap();
    }
    fs::write(workspace.join("real-file.bin"), b"another user file").unwrap();
    // The interval is intentionally longer than the test timeout.
    // Only a real filesystem hint can trigger this refresh.
    let notified = watch.read();
    assert_eq!(notified["trigger"], "notification");
    assert_eq!(notified["scan"]["filesScanned"], 10);
    match watch.lines.recv_timeout(Duration::from_secs(1)) {
        Err(RecvTimeoutError::Timeout) => (),
        Ok(line) => {
            // Some backends deliver a final directory modification after the first scan starts.
            let trailing: Value = serde_json::from_str(&line).unwrap();
            assert_eq!(trailing["trigger"], "notification");
            assert_eq!(trailing["scan"]["filesUnchanged"], 10);
            assert!(matches!(
                watch.lines.recv_timeout(Duration::from_secs(1)),
                Err(RecvTimeoutError::Timeout)
            ));
        }
        Err(other) => panic!("watch-root stopped after the notification: {other}"),
    }
    let inventory = read_json(raden(&workspace).arg("library"));
    assert_eq!(inventory["entries"].as_array().unwrap().len(), 10);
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
    assert_eq!(watch.read()["trigger"], "startup");
    fs::write(folder.join("added.bin"), b"added without a notification").unwrap();
    let periodic = watch.read();
    assert_eq!(periodic["trigger"], "periodic");
    assert_eq!(periodic["scan"]["filesScanned"], 2);
    let observed = read_json(raden(&workspace).arg("library"));
    #[cfg(unix)]
    fs::remove_dir_all(&folder).unwrap();
    #[cfg(windows)]
    fs::rename(&folder, scratch.path().join("original-folder")).unwrap();
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("wrong.bin"), b"another directory").unwrap();
    let refusal = watch.read();
    assert_eq!(refusal["error"]["code"], "root_binding_changed");
    assert_eq!(read_json(raden(&workspace).arg("library")), observed);
    assert_eq!(
        fs::read(folder.join("wrong.bin")).unwrap(),
        b"another directory"
    );
}

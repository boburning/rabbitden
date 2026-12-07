use serde_json::Value;
use std::{
    io::{self, Write},
    path::Path,
    process::{Command, Output, Stdio},
};
use tempfile::TempDir;

fn credentials(directory: &Path, arguments: &[&str], input: &[u8]) -> io::Result<Output> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_raden"))
        .args(["--json", "--data-dir"])
        .arg(directory)
        .arg("ra-credentials")
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let written = child
        .stdin
        .take()
        .ok_or_else(|| io::Error::other("Child stdin was not piped"))?
        .write_all(input);
    // A command can fail and exit before it reads its input.
    if let Err(error) = written
        && error.kind() != io::ErrorKind::BrokenPipe
    {
        return Err(error);
    }
    child.wait_with_output()
}

#[test]
fn rejects_multiple_lines_and_oversized_private_stdin_before_opening_storage() {
    let directory = TempDir::new().unwrap();
    for input in [b"synthetic-line\nsurplus\n".to_vec(), vec![b'A'; 1024]] {
        let output = credentials(directory.path(), &["store-key", "--stdin"], &input).unwrap();
        assert!(!output.status.success(), "{output:?}");
        let error = serde_json::from_slice::<Value>(&output.stdout).unwrap();
        assert_eq!(error["error"]["code"], "invalid_credential_input");
        assert!(!String::from_utf8_lossy(&output.stdout).contains("synthetic-line"));
        assert!(!String::from_utf8_lossy(&output.stderr).contains("synthetic-line"));
    }
    assert!(!directory.path().join("library.sqlite3").exists());
}

#[test]
fn malformed_credential_commands_do_not_echo_pasted_arguments() {
    let directory = TempDir::new().unwrap();
    let marker = format!("synthetic-argument-{}", std::process::id());
    let output = credentials(directory.path(), &["store-key", &marker], &[]).unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains(&marker));
    assert!(stderr.contains("Invalid credential command"));
    assert!(
        credentials(directory.path(), &["store-key", "--help"], &[])
            .unwrap()
            .status
            .success()
    );
    assert!(!directory.path().join("library.sqlite3").exists());
}

#[test]
fn tracked_setup_without_a_selected_account_fails_without_echoing_the_password() {
    let directory = TempDir::new().unwrap();
    let marker = format!("synthetic-password-{}", std::process::id());
    let output = credentials(
        directory.path(),
        &["set-up-tracked", "--username", "playerone"],
        marker.as_bytes(),
    )
    .unwrap();
    assert!(!output.status.success(), "{output:?}");
    let error = serde_json::from_slice::<Value>(&output.stdout).unwrap();
    assert_eq!(error["error"]["code"], "invalid_ra_account_identifier");
    assert!(!String::from_utf8_lossy(&output.stdout).contains(&marker));
    assert!(!String::from_utf8_lossy(&output.stderr).contains(&marker));
}

#[test]
#[ignore = "requires an unlocked desktop OS credential store"]
fn stores_and_removes_a_native_credential_without_opening_the_workspace() {
    let primary = TempDir::new().unwrap();
    let other = TempDir::new().unwrap();
    struct Cleanup<'a>(&'a Path);
    impl Drop for Cleanup<'_> {
        fn drop(&mut self) {
            let _ = credentials(self.0, &["remove-key"], &[]);
        }
    }
    let _cleanup = Cleanup(primary.path());
    let key = format!("raden-disposable-credential-{}", std::process::id());
    let run = |directory: &Path, arguments: &[&str], input: &[u8]| {
        let result = credentials(directory, arguments, input).unwrap();
        assert!(!String::from_utf8_lossy(&result.stdout).contains(&key));
        assert!(!String::from_utf8_lossy(&result.stderr).contains(&key));
        assert!(
            result.status.success(),
            "Credential command failed: {arguments:?}"
        );
        serde_json::from_slice::<Value>(&result.stdout).unwrap()
    };

    assert_eq!(run(primary.path(), &["status"], &[]), "absent");
    let stored = run(
        primary.path(),
        &["store-key", "--stdin"],
        format!("{key}\r\n").as_bytes(),
    );
    let status = run(&primary.path().join("."), &["status"], &[]);
    let independent = run(other.path(), &["status"], &[]);
    let removed = run(primary.path(), &["remove-key"], &[]);
    assert_eq!(stored, "stored");
    assert_eq!(status, "stored");
    assert_eq!(independent, "absent");
    assert_eq!(removed, "absent");
    assert_eq!(run(primary.path(), &["remove-key"], &[]), "absent");
    assert_eq!(run(primary.path(), &["status"], &[]), "absent");
    assert!(!primary.path().join("library.sqlite3").exists());
    assert!(!other.path().join("library.sqlite3").exists());
}

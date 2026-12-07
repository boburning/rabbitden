#![cfg(all(windows, target_arch = "x86_64"))]

use std::process::Command;

#[test]
fn account_password_has_no_cli_argument_and_status_does_not_create_a_workspace() {
    let scratch = tempfile::tempdir().unwrap();
    let run = |arguments: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_raden"))
            .arg("--data-dir")
            .arg(scratch.path())
            .args(["--json", "retroarch-account"])
            .args(arguments)
            .output()
            .unwrap()
    };
    let marker = "fake-password-argument-fixture";
    let refused = run(&["setup", "LoginAlias", "--password", marker]);
    assert_eq!(refused.status.code(), Some(2));
    assert!(refused.stdout.is_empty());
    assert!(!String::from_utf8_lossy(&refused.stderr).contains(marker));
    for command in ["status", "remove", "status"] {
        let result = run(&[command]);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            serde_json::from_slice::<String>(&result.stdout).unwrap(),
            "absent"
        );
        assert!(!scratch.path().join("library.sqlite3").exists());
    }
}

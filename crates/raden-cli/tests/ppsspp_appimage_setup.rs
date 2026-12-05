#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use serde_json::Value;
use std::{fs, os::unix::fs::symlink, process::Command};
use tempfile::TempDir;

#[test]
fn appimage_setup_rejects_a_bad_replacement_and_keeps_channels_separate() {
    let temp = TempDir::new().unwrap();
    let config = temp.path().join("config");
    let data = temp.path().join("data");
    let run = |channel, path: Option<&std::path::Path>, expected| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .env("XDG_CONFIG_HOME", &config)
            .env("XDG_DATA_HOME", &data)
            .args(["--channel", channel, "--json", "ppsspp-appimage"])
            .args(path)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(expected), "{output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    assert!(run("preview", None, 0).is_null());
    assert!(!config.exists());
    assert!(!data.exists());

    let configured = config.join("io.github.boburning.rabbitden.preview/config");
    fs::create_dir_all(&configured).unwrap();
    let setup = configured.join("ppsspp-linux-appimage.json");
    let original = temp.path().join("Saved AppImage");
    let existing = serde_json::to_vec(&original).unwrap();
    fs::write(&setup, &existing).unwrap();

    let changed = temp.path().join("invalid.AppImage");
    fs::write(&changed, b"Not the pinned release").unwrap();
    assert!(run("preview", Some(&changed), 1)["error"].is_object());
    assert_eq!(
        run("preview", None, 0),
        serde_json::to_value(&original).unwrap()
    );
    assert_eq!(fs::read(&setup).unwrap(), existing);
    assert!(run("stable", None, 0).is_null());

    let stable = config.join("io.github.boburning.rabbitden");
    fs::create_dir(&stable).unwrap();
    symlink(&configured, stable.join("config")).unwrap();
    assert!(run("stable", None, 1)["error"].is_object());
    assert_eq!(fs::read(setup).unwrap(), existing);
    assert!(!data.exists());
}

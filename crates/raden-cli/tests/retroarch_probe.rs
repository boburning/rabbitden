#![cfg(target_os = "linux")]

use serde_json::{Value, json};
use std::{fs, os::unix::fs::PermissionsExt as _, process::Command};

#[test]
fn launches_only_a_listed_copy_and_passes_isolated_verified_content() {
    let temp = tempfile::tempdir().unwrap();
    let directory = temp.path();
    fs::create_dir(directory.join("games")).unwrap();
    fs::create_dir(directory.join("temporary sessions")).unwrap();
    let mut image = vec![0_u8; 16 + 16_384];
    image[..5].copy_from_slice(b"NES\x1a\x01");
    fs::write(directory.join("games/game.bin"), &image).unwrap();
    fs::write(directory.join("games/game.srm"), b"Original save").unwrap();
    fs::write(directory.join("fceumm_libretro.so"), b"Fake core").unwrap();
    let executable = directory.join("fake retroarch");
    fs::write(
        &executable,
        r#"#!/bin/sh
set -eu
test "$HOME" = "$PWD"
test "$XDG_CONFIG_HOME" = "$PWD"
test "$XDG_DATA_HOME" = "$PWD"
test "$XDG_STATE_HOME" = "$PWD"
test "$XDG_CACHE_HOME" = "$PWD"
test "$XDG_RUNTIME_DIR" = "$PWD"
test "$(/usr/bin/stat -c %a "$XDG_RUNTIME_DIR")" = 700
test "$TMPDIR" = "$PWD"
test -z "${RADEN_FIXTURE_HOST_VALUE:-}"
test "$1" = --config && test "$2" = retroarch.cfg && test "$3" = -L
case "$4" in */fceumm_libretro.so) ;; *) exit 2 ;; esac
shift 4
test "$*" = '--sram-mode noload-nosave --no-patch --max-frames=4 --verbose -- cartridge.nes'
/usr/bin/grep -Fx 'cheevos_enable = "false"' retroarch.cfg >/dev/null
printf '%s\n' 'dc0d9711c5cbfa24c5fb8091cbbe4df8aeb732ecb57229999c9207fa2637f485  cartridge.nes' | /usr/bin/sha256sum --check --status
printf 'temporary save' > cartridge.srm
printf '%s\n' '[INFO] Version: 1.20.0' \
  '[INFO] [Content]: Loading content file: "cartridge.nes".' \
  '[INFO] [Core]: Geometry: 256x224' \
  '[INFO] [Core]: Content ran for a total of: 00 hours, 00 minutes, 00 seconds.' >&2
"#,
    )
    .unwrap();
    fs::set_permissions(&executable, fs::Permissions::from_mode(0o700)).unwrap();
    let run = |args: &[&str], expected| {
        let result = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(directory)
            .env("TMPDIR", directory.join("temporary sessions"))
            .env("RADEN_FIXTURE_HOST_VALUE", "not inherited")
            .args(["--data-dir", "workspace", "--json"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(expected), "{result:?}");
        serde_json::from_slice::<Value>(&result.stdout).unwrap()
    };
    run(&["scan", "games"], 0);
    let library = run(&["library"], 0);
    let game = library["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["fileName"] == "game.bin")
        .unwrap();
    let command = [
        "probe-retroarch",
        game["id"].as_str().unwrap(),
        "--page-game-id",
        "100",
        "--executable",
        "fake retroarch",
        "--core",
        "fceumm_libretro.so",
    ];
    let refused = run(&command, 1);
    assert_eq!(refused["state"], "preparation_refused");
    assert_eq!(refused["preparation"]["state"], "listing_unverified");

    let ra_hash = "ce338fe6899778aacfc28414f2d9498b";
    fs::write(
        directory.join("listing.json"),
        json!({
            "formatVersion": 1, "systemId": 7, "pageGameId": 100,
            "sourceUrl": "https://retroachievements.org/game/100/hashes",
            "title": "Synthetic fixture", "capturedAt": "2026-01-01T00:00:00Z",
            "listedHashCount": 1, "hashes": [{"md5": ra_hash, "labels": ["synthetic"]}]
        })
        .to_string(),
    )
    .unwrap();
    run(&["import-ra-capture", "listing.json"], 0);
    let launched = run(&command, 0);
    assert_eq!(launched["state"], "process_exited");
    assert_eq!(launched["receipt"]["sourceSha256"], game["sha256"]);
    assert_eq!(launched["receipt"]["contentSha256"], game["sha256"]);
    assert_eq!(launched["receipt"]["raHash"], ra_hash);
    assert_eq!(
        launched["receipt"]["observation"]["contentRunReported"],
        true
    );
    fs::write(&executable, "#!/bin/sh\nexit 0\n").unwrap();
    let empty = run(&command, 1);
    assert_eq!(empty["receipt"]["exitSuccess"], true);
    assert_eq!(empty["receipt"]["observation"]["contentRunReported"], false);
    assert!(
        fs::read_dir(directory.join("temporary sessions"))
            .unwrap()
            .next()
            .is_none()
    );
    assert_eq!(fs::read(directory.join("games/game.bin")).unwrap(), image);
    assert_eq!(
        fs::read(directory.join("games/game.srm")).unwrap(),
        b"Original save"
    );
}

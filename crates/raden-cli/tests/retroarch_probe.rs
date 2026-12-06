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
    // A BPS patch that replaces the first PRG byte with 0x37.
    let patch = b"BPS1\x10\xff\x10\xff\x80\xbc\x81\x37\x78\x7e\x82\xf4\x8d\xaf\x63\x4f\x8c\x59\xb4\x22\x14\x50\xa7";
    fs::write(directory.join("game.bps"), patch).unwrap();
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
    let patched_hash = "513b116530624b0304085d4c575f9b74";
    let patched_command = [command.as_slice(), &["--bps-patch", "game.bps"]].concat();
    let refused = run(&patched_command, 1);
    assert_eq!(refused["state"], "preparation_refused");
    assert_eq!(refused["preparation"]["state"], "listing_unverified");
    assert_eq!(refused["preparation"]["raHash"], patched_hash);

    fs::write(
        directory.join("listing.json"),
        json!({
            "formatVersion": 1, "systemId": 7, "pageGameId": 100,
            "sourceUrl": "https://retroachievements.org/game/100/hashes",
            "title": "Synthetic fixture", "capturedAt": "2026-01-01T00:00:00Z",
            "listedHashCount": 2, "hashes": [
                {"md5": ra_hash, "labels": ["synthetic"]},
                {"md5": patched_hash, "labels": ["synthetic"]}
            ]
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
    assert!(launched.get("preparationPatch").is_none());
    assert_eq!(
        launched["receipt"]["observation"]["contentRunReported"],
        true
    );

    let catalog_command = [command.as_slice(), &["--catalog-patch"]].concat();
    assert_eq!(
        run(&catalog_command, 1)["preparation"]["state"],
        "patch_not_listed"
    );
    fs::write(
        directory.join("supported.json"),
        json!({
            "formatVersion": 1, "gameId": 100,
            "sourceUrl": "https://retroachievements.org/API/API_GetGameHashes.php?i=100",
            "statusCode": 200, "receivedCount": 2, "capturedAt": "2026-01-01T00:00:00Z",
            "response": {"Results": [
                {"MD5": ra_hash, "Name": "First target", "Labels": [],
                 "PatchUrl": "https://raw.githubusercontent.com/RetroAchievements/RAPatches/main/NES/first.zip"},
                {"MD5": patched_hash, "Name": "Second target", "Labels": [],
                 "PatchUrl": "https://raw.githubusercontent.com/RetroAchievements/RAPatches/main/NES/second.zip"}
            ]}
        })
        .to_string(),
    )
    .unwrap();
    run(&["import-ra-supported-files", "supported.json"], 0);
    let choices = run(&catalog_command, 1);
    assert_eq!(choices["state"], "preparation_refused");
    assert_eq!(choices["preparation"]["state"], "patch_selection_required");
    assert_eq!(
        choices["preparation"]["targetRaHashes"],
        json!([patched_hash, ra_hash])
    );

    let patched_sha256 = "c6a87e6c05eabc7db662933613ab4fc06bf824fe1630f6988c077d0e9b22786d";
    let require_patched_bytes = fs::read_to_string(&executable)
        .unwrap()
        .replace(game["sha256"].as_str().unwrap(), patched_sha256);
    fs::write(&executable, require_patched_bytes).unwrap();
    let launched = run(&patched_command, 0);
    assert_eq!(launched["state"], "process_exited");
    assert_eq!(launched["receipt"]["copyId"], game["id"]);
    assert_eq!(launched["receipt"]["sourceSha256"], game["sha256"]);
    assert_eq!(launched["receipt"]["contentSha256"], patched_sha256);
    assert_eq!(launched["receipt"]["raHash"], patched_hash);
    assert_eq!(launched["preparationPatch"]["inputRaHash"], ra_hash);
    assert_eq!(
        launched["preparationPatch"]["patchSha256"],
        "ba0649840eefed382b1be1c7c6856092dda0cef46b7bf3f54a086f7302751b15"
    );
    assert_eq!(fs::read(directory.join("game.bps")).unwrap(), patch);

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

#[cfg(target_arch = "x86_64")]
#[test]
fn retroarch_play_rejects_mixed_resume_options_before_opening_a_workspace() {
    let temp = tempfile::tempdir().unwrap();
    for (command, mode, input) in [
        ("play-retroarch", "--keep-local-save", "--use-checkpoint"),
        ("play-retroarch", "--keep-checkpoint", "--use-snapshot"),
        (
            "play-retroarch-game-boy",
            "--keep-local-save",
            "--use-checkpoint",
        ),
        (
            "play-retroarch-game-boy",
            "--keep-checkpoint",
            "--use-snapshot",
        ),
        (
            "play-retroarch-game-boy",
            "--catalog-patch",
            "--use-snapshot",
        ),
        (
            "play-retroarch-game-boy",
            "--catalog-patch",
            "--use-checkpoint",
        ),
    ] {
        let workspace = temp.path().join("unopened");
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .arg("--data-dir")
            .arg(&workspace)
            .args([
                command,
                "copy",
                "--page-game-id",
                "100",
                "--executable",
                "retroarch",
                "--core",
                "missing-libretro",
                input,
                "snapshot",
                mode,
            ])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(error.contains(mode) && error.contains(input), "{error}");
        assert!(!workspace.exists());
    }
}

#[cfg(target_arch = "x86_64")]
#[test]
fn retroarch_play_refuses_missing_setup_before_opening_a_workspace() {
    let temp = tempfile::tempdir().unwrap();
    let config = temp.path().join("config");
    let data = temp.path().join("data");
    let explicit = temp.path().join("explicit");
    let run = |command, global: &[&str], play: &[&str], message| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .env("XDG_CONFIG_HOME", &config)
            .env("XDG_DATA_HOME", &data)
            .args(["--json"])
            .args(global)
            .args([command, "copy", "--page-game-id", "100"])
            .args(play)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let receipt = serde_json::from_slice::<Value>(&output.stdout).unwrap();
        assert_eq!(receipt["error"]["message"], message);
    };

    run(
        "play-retroarch-game-boy",
        &["--channel", "preview"],
        &[],
        "Supply --executable and --core for temporary Linux Game Boy play",
    );
    run(
        "play-retroarch-game-boy",
        &["--channel", "preview"],
        &["--keep-checkpoint"],
        "Run raden retroarch-game-boy-setup to save the emulator paths or supply --executable and --core",
    );
    run(
        "play-retroarch-game-boy",
        &["--data-dir", "explicit"],
        &["--keep-local-save"],
        "Supply --executable and --core when selecting a data directory",
    );
    run(
        "play-retroarch-super-nintendo",
        &["--channel", "preview"],
        &[],
        "Run raden retroarch-super-nintendo-setup to save the emulator paths or supply --executable and --core",
    );
    run(
        "play-retroarch-super-nintendo",
        &["--data-dir", "explicit"],
        &[],
        "Supply --executable and --core when selecting a data directory",
    );
    run(
        "play-retroarch-game-boy-advance",
        &["--channel", "preview"],
        &[],
        "Run raden retroarch-game-boy-advance-setup to save the emulator paths or supply --executable and --core",
    );
    run(
        "play-retroarch-game-boy-advance",
        &["--data-dir", "explicit"],
        &[],
        "Supply --executable and --core when selecting a data directory",
    );
    assert!(!config.exists());
    assert!(!data.exists());
    assert!(!explicit.exists());
}

#[cfg(target_arch = "x86_64")]
#[test]
fn game_boy_advance_checks_paired_play_arguments_before_opening_a_workspace() {
    let temp = tempfile::tempdir().unwrap();
    let workspace = temp.path().join("unopened");
    for (argument, value, missing) in [
        ("--executable", "retroarch", "--core"),
        ("--core", "mgba_libretro.so", "--executable"),
        ("--use-checkpoint", "checkpoint", "--keep-checkpoint"),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .arg("--data-dir")
            .arg(&workspace)
            .args([
                "play-retroarch-game-boy-advance",
                "copy",
                "--page-game-id",
                "100",
                argument,
                value,
            ])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        assert!(String::from_utf8(output.stderr).unwrap().contains(missing));
        assert!(!workspace.exists());
    }
}

#[cfg(target_arch = "x86_64")]
#[test]
fn game_boy_advance_setup_reads_only_its_own_channel_configuration() {
    let temp = tempfile::tempdir().unwrap();
    let config = temp.path().join("config");
    let data = temp.path().join("data");
    let read = |channel: &str, command: &str| {
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .env("XDG_CONFIG_HOME", &config)
            .env("XDG_DATA_HOME", &data)
            .args(["--json", "--channel", channel, command])
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };

    assert!(read("stable", "retroarch-game-boy-advance-setup").is_null());
    assert!(!config.exists());
    let saved = json!({
        "executable": "/example/retroarch",
        "core": "/example/mgba_libretro.so",
    });
    let preview = config.join("io.github.boburning.rabbitden.preview/config");
    fs::create_dir_all(&preview).unwrap();
    fs::write(
        preview.join("retroarch-linux-game-boy-advance.json"),
        saved.to_string(),
    )
    .unwrap();

    assert_eq!(read("preview", "retroarch-game-boy-advance-setup"), saved);
    assert!(read("stable", "retroarch-game-boy-advance-setup").is_null());
    assert!(read("preview", "retroarch-super-nintendo-setup").is_null());
    assert!(read("preview", "retroarch-game-boy-setup").is_null());
    assert!(!data.exists());
}

#[cfg(target_arch = "x86_64")]
#[test]
fn game_boy_color_rejects_the_other_modes_snapshot_before_opening_a_workspace() {
    let temp = tempfile::tempdir().unwrap();
    for (keeper, selector) in [
        ("--keep-checkpoint", "--use-snapshot"),
        ("--keep-local-save", "--use-checkpoint"),
    ] {
        let workspace = temp.path().join("unopened");
        let output = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .arg("--data-dir")
            .arg(&workspace)
            .args([
                "play-retroarch-game-boy-color",
                "copy",
                "--page-game-id",
                "100",
                "--executable",
                "retroarch",
                "--core",
                "gambatte_libretro.so",
                keeper,
                selector,
                "snapshot",
            ])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(
            error.contains(selector) && error.contains(keeper),
            "{error}"
        );
        assert!(!workspace.exists());
    }
}

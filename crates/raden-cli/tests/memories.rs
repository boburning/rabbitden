use serde_json::Value;
use std::process::{Command, Output};
use tempfile::TempDir;

fn raden(temp: &TempDir, workspace: &str, args: &[&str]) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_raden"))
        .current_dir(temp.path())
        .args(["--data-dir", workspace, "--json"])
        .args(args)
        .output()
}

fn report(result: Output, expected: i32) -> serde_json::Result<Value> {
    assert_eq!(result.status.code(), Some(expected), "{result:?}");
    serde_json::from_slice(&result.stdout)
}

/// A missing string reads as empty, which no assertion here accepts as a real value.
fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

#[test]
fn exports_only_the_reviewed_text_from_selected_memory_highlights() {
    let temp = TempDir::new().unwrap();
    let run = |args: &[&str], code| {
        report(
            raden(&temp, "workspace", &[&["memories"][..], args].concat()).unwrap(),
            code,
        )
        .unwrap()
    };
    let quiet = run(
        &[
            "add",
            "--day",
            "2026-12-01",
            "--title",
            "Saved first",
            "--note",
            "Private memory note",
            "--game",
            "762",
        ],
        0,
    );
    let spoiler = run(
        &[
            "add",
            "--day",
            "2026-12-04",
            "--title",
            "Final surprise",
            "--spoiler",
            "on",
        ],
        0,
    );
    let _ = run(
        &["add", "--day", "2026-12-02", "--title", "Omitted memory"],
        0,
    );
    let first = text(&quiet["memoryId"]);
    let second = text(&spoiler["memoryId"]);
    let recap = |action, extra: &[&str], code| {
        run(
            &[
                &[
                    "recap",
                    action,
                    "--title",
                    "A week of play",
                    "--from",
                    "2026-12-01",
                    "--through",
                    "2026-12-04",
                    "--note",
                    "A personal line\r\nA second line",
                    second,
                    first,
                ][..],
                extra,
            ]
            .concat(),
            code,
        )
    };
    let blocked = recap("preview", &[], 1);
    assert!(text(&blocked["error"]["message"]).contains("contains spoilers"));
    assert!(!blocked.to_string().contains("Final surprise"));
    let outside = run(
        &[
            "recap",
            "preview",
            "--title",
            "One day",
            "--from",
            "2026-12-02",
            "--through",
            "2026-12-02",
            first,
        ],
        1,
    );
    assert!(text(&outside["error"]["message"]).contains("outside the recap dates"));
    let duplicate = run(
        &[
            "recap",
            "preview",
            "--title",
            "Two selections",
            "--from",
            "2026-12-01",
            "--through",
            "2026-12-04",
            first,
            &first.to_ascii_uppercase(),
        ],
        1,
    );
    assert!(text(&duplicate["error"]["message"]).contains("only once"));
    let unsafe_note = run(
        &[
            "recap",
            "preview",
            "--title",
            "A note",
            "--from",
            "2026-12-01",
            "--through",
            "2026-12-04",
            "--note",
            "Hidden\u{202e}char",
            first,
        ],
        1,
    );
    assert!(text(&unsafe_note["error"]["message"]).contains("visible text"));

    let options = ["--include-spoilers"];
    let preview = recap("preview", &options, 0);
    let original_text = text(&preview["text"]);
    assert_eq!(
        original_text,
        "A week of play\nLocal memory recap · 2026-12-01 to 2026-12-04\n\nA personal line\nA second line\n\nSelected memories\n- 2026-12-04 · Final surprise [spoiler]\n- 2026-12-01 · Saved first\n"
    );
    assert_eq!(run(&["show", first], 0), quiet);
    let output = "personal-recap.txt";
    let arguments = [
        "--include-spoilers",
        "--reviewed-sha256",
        text(&preview["sha256"]),
        "--to",
        output,
    ];
    assert_eq!(recap("export", &arguments, 0)["sha256"], preview["sha256"]);
    let path = temp.path().join(output);
    assert_eq!(std::fs::read(&path).unwrap(), original_text.as_bytes());
    assert_eq!(
        recap("export", &arguments, 1)["error"]["code"],
        "backup_destination_in_use"
    );
    assert_eq!(std::fs::read(&path).unwrap(), original_text.as_bytes());

    let bidi_name = "occupied\u{202e}.txt";
    std::fs::write(temp.path().join(bidi_name), "existing").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_raden"))
        .current_dir(temp.path())
        .args(["--data-dir", "workspace", "memories", "recap", "export"])
        .args([
            "--title",
            "A week of play",
            "--from",
            "2026-12-01",
            "--through",
            "2026-12-04",
            "--note",
            "A personal line\r\nA second line",
            second,
            first,
            "--include-spoilers",
            "--reviewed-sha256",
            text(&preview["sha256"]),
            "--to",
            bidi_name,
        ])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1));
    let diagnostic = String::from_utf8(result.stderr).unwrap();
    assert!(
        diagnostic.contains("occupied\\u{202e}.txt"),
        "{diagnostic:?}"
    );
    assert!(!diagnostic.contains('\u{202e}'));
    assert_eq!(
        std::fs::read_to_string(temp.path().join(bidi_name)).unwrap(),
        "existing"
    );

    run(
        &[
            "edit",
            first,
            "--expected-updated-at",
            text(&quiet["updatedAt"]),
            "--title",
            "Edited highlight",
        ],
        0,
    );
    let stale_path = "stale.txt";
    let stale = recap(
        "export",
        &[
            "--include-spoilers",
            "--reviewed-sha256",
            text(&preview["sha256"]),
            "--to",
            stale_path,
        ],
        1,
    );
    assert!(text(&stale["error"]["message"]).contains("Preview it again"));
    assert!(!temp.path().join(stale_path).exists());
    assert!(text(&recap("preview", &options, 0)["text"]).contains("Edited highlight"));
}

#[cfg(unix)]
#[test]
fn refuses_unrepresentable_memory_export_destinations_before_publication() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt, path::PathBuf};

    let temp = TempDir::new().unwrap();
    let image = b"\x89PNG\r\n\x1a\nsynthetic image";
    std::fs::write(temp.path().join("image.png"), image).unwrap();
    let memory = report(
        raden(
            &temp,
            "workspace",
            &[
                "memories",
                "add",
                "--day",
                "2026-12-01",
                "--title",
                "A local memory",
                "--image",
                "image.png",
            ],
        )
        .unwrap(),
        0,
    )
    .unwrap();
    let selection = [
        "--title",
        "Recap",
        "--from",
        "2026-12-01",
        "--through",
        "2026-12-01",
        text(&memory["memoryId"]),
    ];
    let preview_args = [&["memories", "recap", "preview"][..], &selection].concat();
    let preview = report(raden(&temp, "workspace", &preview_args).unwrap(), 0).unwrap();
    let invalid_parent = PathBuf::from(OsStr::from_bytes(b"nonunicode-\xff"));
    std::fs::create_dir(temp.path().join(&invalid_parent)).unwrap();
    for output in [
        PathBuf::from(OsStr::from_bytes(b"nonunicode-\xff.txt")),
        invalid_parent.join("recap.txt"),
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args([
                "--data-dir",
                "workspace",
                "--json",
                "memories",
                "recap",
                "export",
            ])
            .args(selection)
            .args(["--reviewed-sha256", text(&preview["sha256"]), "--to"])
            .arg(&output)
            .output()
            .unwrap();
        let parsed = report(result, 1);
        assert!(!temp.path().join(&output).exists());
        assert_eq!(parsed.unwrap()["error"]["code"], "unsupported_path");

        let image_output = output.with_extension("png");
        let result = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args([
                "--data-dir",
                "workspace",
                "--json",
                "memories",
                "export-image",
                text(&memory["memoryId"]),
                "--to",
            ])
            .arg(&image_output)
            .output()
            .unwrap();
        let parsed = report(result, 1);
        assert!(!temp.path().join(&image_output).exists());
        assert_eq!(parsed.unwrap()["error"]["code"], "unsupported_path");
    }
    let args = [
        "memories",
        "export-image",
        text(&memory["memoryId"]),
        "--to",
        "copy.png",
    ];
    report(raden(&temp, "workspace", &args).unwrap(), 0).unwrap();
    assert_eq!(std::fs::read(temp.path().join("copy.png")).unwrap(), image);
}

#[test]
fn saves_private_memories_with_spoiler_hiding_versions_and_image_copies() {
    let temp = TempDir::new().unwrap();
    let memories = |workspace: &str, args: &[&str], expected| {
        let args = [&["memories"][..], args].concat();
        report(raden(&temp, workspace, &args).unwrap(), expected).unwrap()
    };
    let run = |args: &[&str], expected| memories("workspace", args, expected);
    let code = |args: &[&str]| run(args, 1)["error"]["code"].clone();

    // Synthetic images: only the file signature decides the type.
    let png = [b"\x89PNG\r\n\x1a\n".as_slice(), b"synthetic png"].concat();
    let webp = [b"RIFF\x10\0\0\0WEBP".as_slice(), b"synthetic webp"].concat();
    std::fs::write(temp.path().join("shot.png"), &png).unwrap();
    std::fs::write(temp.path().join("shot.webp"), &webp).unwrap();
    std::fs::write(temp.path().join("notes.txt"), b"plain text").unwrap();
    let oversize = std::fs::File::create(temp.path().join("huge.png")).unwrap();
    std::io::Write::write_all(&mut &oversize, &png).unwrap();
    oversize.set_len(8 * 1024 * 1024 + 1).unwrap();

    // Refused changes and reads leave no workspace behind.
    let day = ["--day", "2026-12-01"];
    for refused in [
        &["add", "--day", "2026-02-30", "--title", "A"][..],
        &["add", "--day", "2026-1-01", "--title", "A"],
        &["add", "--day", "2026-12-01", "--title", "  "],
        &["add", "--day", "2026-12-01", "--title", "Bell\u{7}"],
        &["add", "--day", "2026-12-01", "--title", &"x".repeat(121)],
        &[
            "add",
            "--day",
            "2026-12-01",
            "--title",
            "A",
            "--note",
            &"n".repeat(65_537),
        ],
        &[
            "add",
            "--day",
            "2026-12-01",
            "--title",
            "A",
            "--image",
            "notes.txt",
        ],
        &[
            "add",
            "--day",
            "2026-12-01",
            "--title",
            "A",
            "--image",
            "huge.png",
        ],
    ] {
        assert_eq!(code(refused), "invalid_memory", "{refused:?}");
    }
    let missing_id = "0123456789abcdef0123456789abcdef";
    assert_eq!(code(&["show", missing_id]), "filesystem_error");
    assert_eq!(
        code(&["remove", missing_id, "--expected-updated-at", "x"]),
        "filesystem_error"
    );
    assert!(!temp.path().join("workspace").exists());

    let first = run(
        &[
            &["add"][..],
            &day,
            &[
                "--title",
                "First clear",
                "--game",
                "762",
                "--image",
                "shot.png",
            ],
        ]
        .concat(),
        0,
    );
    assert_eq!(first["imageType"], "image/png");
    assert_eq!(first["imageBytes"], png.len());
    let boss = run(
        &[
            "add",
            "--day",
            "2026-12-03",
            "--title",
            "The final boss is the narrator",
            "--note",
            "Secret ending",
            "--game",
            "762",
            "--spoiler",
            "on",
            "--favorite",
            "on",
        ],
        0,
    );
    let other = run(
        &[
            "add",
            "--day",
            "2026-12-02",
            "--title",
            "Other game",
            "--game",
            "1",
        ],
        0,
    );
    let same_day = run(
        &[&["add"][..], &day, &["--title", "Same day later"]].concat(),
        0,
    );
    // The original image file is never changed.
    assert_eq!(std::fs::read(temp.path().join("shot.png")).unwrap(), png);

    // Newest day first, then newest saved; pages continue by memory ID.
    let ids = |page: &Value| -> Vec<String> {
        page["memories"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| text(&m["memoryId"]).to_owned())
            .collect()
    };
    let id = |memory: &Value| text(&memory["memoryId"]).to_owned();
    let page = run(&["list", "--limit", "2"], 0);
    assert_eq!(ids(&page), [id(&boss), id(&other)]);
    let rest = run(
        &["list", "--limit", "2", "--after", text(&page["nextAfter"])],
        0,
    );
    assert_eq!(ids(&rest), [id(&same_day), id(&first)]);
    assert!(rest["nextAfter"].is_null());
    assert_eq!(
        ids(&run(&["list", "--game", "762"], 0)),
        [id(&boss), id(&first)]
    );
    assert_eq!(ids(&run(&["list", "--favorites"], 0)), [id(&boss)]);

    // A spoiler title is withheld in lists until revealed; show is explicit.
    assert!(page["memories"][0]["title"].is_null());
    assert_eq!(page["memories"][0]["spoiler"], true);
    let revealed = run(&["list", "--reveal-spoilers", "--limit", "1"], 0);
    assert_eq!(revealed["memories"][0]["title"], boss["title"]);
    assert_eq!(run(&["show", &id(&boss)], 0)["note"], "Secret ending");
    let plain = raden(&temp, "workspace", &["memories", "list"]).unwrap();
    let plain = String::from_utf8(plain.stdout).unwrap();
    assert!(!plain.contains("narrator"), "{plain}");

    // Edits and removal are refused when the memory changed after it was read.
    let edited = run(
        &[
            "edit",
            &id(&first),
            "--expected-updated-at",
            text(&first["updatedAt"]),
            "--title",
            "First clear, again",
            "--image",
            "shot.webp",
            "--no-game",
        ],
        0,
    );
    assert_eq!(edited["imageType"], "image/webp");
    assert!(edited["gameId"].is_null());
    assert_eq!(edited["createdAt"], first["createdAt"]);
    assert_eq!(edited["day"], first["day"]);
    for stale in [
        &[
            "edit",
            &id(&first),
            "--expected-updated-at",
            text(&first["updatedAt"]),
            "--title",
            "Lost",
        ][..],
        &[
            "remove",
            &id(&first),
            "--expected-updated-at",
            text(&first["updatedAt"]),
        ],
    ] {
        assert_eq!(code(stale), "memory_changed");
    }
    assert_eq!(run(&["show", &id(&first)], 0), edited);

    // Export writes a new copy and never overwrites an existing file.
    std::fs::write(temp.path().join("copy.webp"), b"keep me").unwrap();
    assert_eq!(
        code(&["export-image", &id(&first), "--to", "copy.webp"]),
        "backup_destination_in_use"
    );
    let export = run(&["export-image", &id(&first), "--to", "copy-2.webp"], 0);
    let exported = std::path::PathBuf::from(text(&export["path"]));
    assert_eq!(std::fs::read(temp.path().join(&exported)).unwrap(), webp);
    assert_eq!(
        std::fs::read(temp.path().join("copy.webp")).unwrap(),
        b"keep me"
    );
    assert_eq!(
        code(&["export-image", &id(&other), "--to", "none.png"]),
        "invalid_memory"
    );

    // An edit that leaves out the image keeps it.
    let kept = run(
        &[
            "edit",
            &id(&first),
            "--expected-updated-at",
            text(&edited["updatedAt"]),
            "--favorite",
            "on",
        ],
        0,
    );
    assert_eq!(kept["favorite"], true);
    assert_eq!(kept["imageType"], edited["imageType"]);
    assert_eq!(kept["imageBytes"], edited["imageBytes"]);

    // Removing the image keeps the memory.
    let without = run(
        &[
            "edit",
            &id(&first),
            "--expected-updated-at",
            text(&kept["updatedAt"]),
            "--remove-image",
        ],
        0,
    );
    assert!(without["imageType"].is_null());
    assert_eq!(without["title"], edited["title"]);
    assert_eq!(without["favorite"], true);

    // Backup, restore and replacement carry memories and their images.
    let workspace =
        |workspace: &str, args: &[&str]| report(raden(&temp, workspace, args).unwrap(), 0).unwrap();
    let everything = run(&["list", "--reveal-spoilers"], 0);
    workspace("workspace", &["backup-workspace", "first.sqlite3"]);
    std::fs::create_dir(temp.path().join("restored")).unwrap();
    let preview = workspace(
        "workspace",
        &["preview-restore", "first.sqlite3", "restored"],
    );
    workspace(
        "workspace",
        &[
            "restore-workspace",
            "first.sqlite3",
            "restored",
            "--fingerprint",
            text(&preview["fingerprint"]),
        ],
    );
    assert_eq!(
        memories("restored", &["list", "--reveal-spoilers"], 0),
        everything
    );
    assert_eq!(
        memories("restored", &["show", &id(&boss)], 0),
        run(&["show", &id(&boss)], 0)
    );

    workspace("restored", &["backup-workspace", "preserved.sqlite3"]);
    run(
        &[
            "remove",
            &id(&other),
            "--expected-updated-at",
            text(&other["updatedAt"]),
        ],
        0,
    );
    assert_eq!(code(&["show", &id(&other)]), "invalid_memory");
    let with_image = run(
        &[
            "edit",
            &id(&first),
            "--expected-updated-at",
            text(&without["updatedAt"]),
            "--image",
            "shot.png",
        ],
        0,
    );
    let changed = run(&["list", "--reveal-spoilers"], 0);
    workspace("workspace", &["backup-workspace", "incoming.sqlite3"]);
    let replacement = [
        "incoming.sqlite3",
        "restored",
        "--preserved-backup",
        "preserved.sqlite3",
    ];
    let preview = workspace(
        "workspace",
        &[&["preview-replace"][..], &replacement].concat(),
    );
    workspace(
        "workspace",
        &[
            &["replace-workspace"][..],
            &replacement,
            &["--fingerprint", text(&preview["fingerprint"])],
        ]
        .concat(),
    );
    assert_eq!(
        memories("restored", &["list", "--reveal-spoilers"], 0),
        changed
    );
    assert_eq!(memories("restored", &["show", &id(&first)], 0), with_image);
    let export = memories(
        "restored",
        &["export-image", &id(&first), "--to", "restored.png"],
        0,
    );
    assert_eq!(
        std::fs::read(temp.path().join(text(&export["path"]))).unwrap(),
        png
    );
}

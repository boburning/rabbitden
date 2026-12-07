use serde_json::Value;
use std::{fs, process::Command};
use tempfile::TempDir;

#[test]
fn edits_only_the_reviewed_trigger_and_round_trips_the_entire_document() {
    let temp = TempDir::new().unwrap();
    let source = temp.path().join("123-User.txt");
    let changed = temp.path().join("New-User.txt");
    let old = "0xH1234=0";
    let new = "0xH0001=1";
    let opening = "\u{feff}1.4.1\r\nGame title 🌱\nBadgeDir=C:\\Badges\r\n";
    let row_head = "111000001|22:\"";
    let row_tail = concat!(
        "\":\"Titre: \\\"quoted\\\"\":\"Line\\nTwo\"",
        "::::User:0:::::local\\22-A.png\r\n"
    );
    let trailing = concat!(
        "L111000001:\"keep leaderboard byte for byte\"\n",
        "N0:0x00001:\"keep note: text\"\r\n",
        "Unknown:keep this record"
    );
    let source_bytes = format!("{opening}{row_head}{old}{row_tail}{trailing}");
    let expected = format!("{opening}{row_head}{new}{row_tail}{trailing}");
    fs::write(&source, &source_bytes).unwrap();
    fs::write(temp.path().join("before.txt"), format!("{old}\r\n")).unwrap();
    fs::write(temp.path().join("after.txt"), format!("{new}\n")).unwrap();

    let run = |args: &[&str], expected| {
        let result = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args(["--data-dir", "never-create", "--json", "studio-projects"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(expected), "{args:?} {result:?}");
        serde_json::from_slice::<Value>(&result.stdout).unwrap()
    };
    let review = run(
        &["review-user-trigger", "123-User.txt", "4", "after.txt"],
        0,
    );
    assert_eq!(review["achievementId"], 111000001);
    assert_eq!(review["subsetId"], 22);
    assert_eq!(review["line"], 4);
    assert_eq!(review["originalTrigger"], old);
    assert_eq!(review["replacementTrigger"], new);
    assert_eq!(review["engineVersion"], "12.5.0");
    assert!(!changed.exists());
    let export = |file, replacement, output, review: &Value, code| {
        run(
            &[
                "export-user-trigger",
                file,
                "4",
                replacement,
                output,
                "--source-sha256",
                review["sourceSha256"].as_str().unwrap(),
                "--output-sha256",
                review["outputSha256"].as_str().unwrap(),
            ],
            code,
        )
    };
    fs::write(&source, format!("{source_bytes}:different tail")).unwrap();
    assert_eq!(
        export("123-User.txt", "after.txt", "New-User.txt", &review, 1)["error"]["code"],
        "invalid_studio_project"
    );
    assert!(!changed.exists());
    fs::write(&source, &source_bytes).unwrap();
    fs::write(temp.path().join("after.txt"), "0xH0001=2\n").unwrap();
    assert_eq!(
        export("123-User.txt", "after.txt", "New-User.txt", &review, 1)["error"]["code"],
        "invalid_studio_project"
    );
    assert!(!changed.exists());
    fs::write(temp.path().join("after.txt"), format!("{new}\n")).unwrap();
    let saved = export("123-User.txt", "after.txt", "New-User.txt", &review, 0);
    assert_eq!(saved["review"], review);
    assert_eq!(fs::read(&changed).unwrap(), expected.as_bytes());
    assert_eq!(fs::read(&source).unwrap(), source_bytes.as_bytes());

    let inverse = run(
        &["review-user-trigger", "New-User.txt", "4", "before.txt"],
        0,
    );
    assert_eq!(inverse["sourceSha256"], review["outputSha256"]);
    assert_eq!(inverse["outputSha256"], review["sourceSha256"]);
    export(
        "New-User.txt",
        "before.txt",
        "Roundtrip-User.txt",
        &inverse,
        0,
    );
    assert_eq!(
        fs::read(temp.path().join("Roundtrip-User.txt")).unwrap(),
        source_bytes.as_bytes()
    );
    assert_eq!(
        export("123-User.txt", "after.txt", "New-User.txt", &review, 1)["error"]["code"],
        "backup_destination_in_use"
    );
    assert_eq!(fs::read(changed).unwrap(), expected.as_bytes());
    assert!(!temp.path().join("never-create").exists());
}

#[test]
fn refuses_unsupported_or_ambiguous_rows_and_invalid_replacements() {
    let temp = TempDir::new().unwrap();
    let source = temp.path().join("123-User.txt");
    let replacement = temp.path().join("after.txt");
    let header = "1.4.1\nSynthetic game\n";
    let row = "111000001:\"0xH1234=0\":Test:::::User:0:0:0:::00000\n";
    let run = |line, expected| {
        let result = Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(temp.path())
            .args(["--data-dir", "never-create", "--json", "studio-projects"])
            .args(["review-user-trigger", "123-User.txt", line, "after.txt"])
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(expected), "{result:?}");
        serde_json::from_slice::<Value>(&result.stdout).unwrap()
    };
    fs::write(&replacement, "0xH0001=1\n").unwrap();
    fs::write(&source, format!("{header}{row}{row}")).unwrap();
    assert!(
        run("3", 1)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("more than one")
    );
    for alias in ["|0", "|+2", "|"] {
        let alias_row = row.replacen("111000001:", &format!("111000001{alias}:"), 1);
        fs::write(&source, format!("{header}{row}{alias_row}")).unwrap();
        assert!(
            run("3", 1)["error"]["message"]
                .as_str()
                .unwrap()
                .contains("more than one")
        );
    }
    fs::write(
        &source,
        format!("{header}{}", row.replace("\"0xH1234=0\"", "0xH1234=0")),
    )
    .unwrap();
    assert!(
        run("3", 1)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("quoted")
    );
    fs::write(&source, format!("{header}111000001:\"0xH1234=0\":short\n")).unwrap();
    assert!(
        run("3", 1)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("format")
    );
    let badge_prefix = row.strip_suffix("00000\n").unwrap();
    fs::write(&source, format!("{header}{badge_prefix}\n")).unwrap();
    assert!(
        run("3", 1)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("format")
    );
    fs::write(&source, format!("{header}{badge_prefix}\"\"\n")).unwrap();
    assert_eq!(run("3", 0)["achievementId"], 111000001);
    fs::write(&source, format!("{header}{row}")).unwrap();
    assert_eq!(run("2", 1)["error"]["code"], "invalid_studio_project");
    fs::write(&replacement, "0xH0001=1\n\n").unwrap();
    assert_eq!(run("3", 1)["error"]["code"], "invalid_studio_project");
    fs::write(&replacement, "0xH1234=0\n").unwrap();
    assert!(
        run("3", 1)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("different")
    );
    fs::write(&replacement, "0xH0001=1\n").unwrap();
    fs::write(&source, format!("{header}{row}\0")).unwrap();
    assert_eq!(run("3", 1)["error"]["code"], "invalid_studio_project");
    assert!(!temp.path().join("never-create").exists());
}

use serde_json::{Value, json};
use std::{
    fs,
    process::{Command, Stdio},
};

#[test]
fn imports_only_the_reviewed_listing_over_the_reviewed_workspace_state() {
    let temp = tempfile::tempdir().unwrap();
    let command = |arguments: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_raden"));
        command
            .current_dir(temp.path())
            .args(["--data-dir", "workspace", "--json"])
            .args(arguments);
        command
    };
    let run = |arguments: &[&str], code| {
        let output = command(arguments).output().unwrap();
        assert_eq!(output.status.code(), Some(code), "{arguments:?} {output:?}");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let fixture = |path: &str, hash_number: u8| {
        let url = "https://retroachievements.org/game/212/hashes";
        let page = json!({
            "component": "game/[game]/hashes",
            "url": "/game/212/hashes",
            "props": {
                "game": {"id": 212, "title": "Synthetic cartridge", "system": {"id": 7}},
                "hashes": [{"md5": format!("{hash_number:032x}"), "labels": []}]
            }
        });
        fs::write(
            temp.path().join(path),
            format!(
                r#"<!doctype html><html><head>
<link rel="canonical" href="{url}">
<meta name="description" content="View the 1 supported game hash registered for Synthetic cartridge achievements.">
</head><body><script type="application/json" data-page="app">{page}</script></body></html>"#
            ),
        )
        .unwrap();
    };
    let review = |path, time| run(&["review-ra-hash-page", path, "--captured-at", time], 0);
    let guarded = |path, time, candidate, previous, code| {
        run(
            &[
                "import-ra-hash-page",
                path,
                "--captured-at",
                time,
                "--reviewed-capture",
                candidate,
                "--reviewed-previous",
                previous,
            ],
            code,
        )
    };
    let first_time = "2026-01-01T00:00:00Z";
    let current_time = "2026-01-02T00:00:00Z";
    let next_time = "2026-01-03T00:00:00Z";
    let fourth_time = "2026-01-04T00:00:00Z";
    let fifth_time = "2026-01-05T00:00:00Z";
    fixture("first.html", 1);
    fixture("current.html", 2);
    fixture("next.html", 3);
    fixture("fourth.html", 4);
    fixture("fifth.html", 5);

    let first = review("first.html", first_time);
    assert!(first["previous"].is_null());
    let first_sha = first["candidate"]["captureSha256"].as_str().unwrap();
    let incomplete = command(&[
        "import-ra-hash-page",
        "first.html",
        "--captured-at",
        first_time,
        "--reviewed-capture",
        first_sha,
    ])
    .output()
    .unwrap();
    assert_eq!(incomplete.status.code(), Some(2));

    let wrong = guarded("current.html", first_time, first_sha, "absent", 1);
    assert!(
        wrong["error"]["message"]
            .as_str()
            .unwrap()
            .contains("candidate listing changed")
    );
    assert!(review("first.html", first_time)["previous"].is_null());
    assert_eq!(
        guarded("first.html", first_time, first_sha, "absent", 0)["updated"],
        true
    );
    let first_revision = run(&["library-overview"], 0)["revision"].clone();
    assert_eq!(
        guarded("first.html", first_time, first_sha, "absent", 0)["updated"],
        false
    );
    assert_eq!(run(&["library-overview"], 0)["revision"], first_revision);

    let next = review("next.html", next_time);
    let next_sha = next["candidate"]["captureSha256"].as_str().unwrap();
    assert_eq!(next["previous"]["captureSha256"], first_sha);
    let current = run(
        &[
            "import-ra-hash-page",
            "current.html",
            "--captured-at",
            current_time,
        ],
        0,
    );
    let current_sha = current["captureSha256"].as_str().unwrap();
    let current_revision = run(&["library-overview"], 0)["revision"].clone();
    let stale = guarded("next.html", next_time, next_sha, first_sha, 1);
    assert!(
        stale["error"]["message"]
            .as_str()
            .unwrap()
            .contains("saved listing changed")
    );
    assert_eq!(run(&["library-overview"], 0)["revision"], current_revision);
    assert_eq!(
        review("next.html", next_time)["previous"]["captureSha256"],
        current_sha
    );
    assert_eq!(
        guarded("next.html", next_time, next_sha, current_sha, 0)["updated"],
        true
    );

    let fourth = review("fourth.html", fourth_time);
    let fifth = review("fifth.html", fifth_time);
    let fourth_sha = fourth["candidate"]["captureSha256"].as_str().unwrap();
    let fifth_sha = fifth["candidate"]["captureSha256"].as_str().unwrap();
    let start = |path, time, candidate| {
        command(&[
            "import-ra-hash-page",
            path,
            "--captured-at",
            time,
            "--reviewed-capture",
            candidate,
            "--reviewed-previous",
            next_sha,
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
    };
    let fourth = start("fourth.html", fourth_time, fourth_sha);
    let fifth = start("fifth.html", fifth_time, fifth_sha);
    let results = [
        fourth.wait_with_output().unwrap(),
        fifth.wait_with_output().unwrap(),
    ];
    let mut codes = results
        .each_ref()
        .map(|result| result.status.code().unwrap());
    codes.sort();
    assert_eq!(codes, [0, 1]);
    let losing = results
        .iter()
        .find(|result| !result.status.success())
        .unwrap();
    let losing: Value = serde_json::from_slice(&losing.stdout).unwrap();
    assert!(
        losing["error"]["message"]
            .as_str()
            .unwrap()
            .contains("saved listing changed")
    );
}

use serde_json::{Value, json};
use std::process::Command;

#[test]
fn drafts_local_manual_unlock_requests_and_reports_missing_details() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let run = |arguments: &[&str], json: bool| {
        Command::new(env!("CARGO_BIN_EXE_raden"))
            .current_dir(root)
            .args(["--data-dir", "absent-workspace"])
            .args(json.then_some("--json"))
            .args(["ra-manual-unlock-draft", "123"])
            .args(arguments)
            .output()
            .unwrap()
    };
    let request = |arguments: &[&str], expected| -> Value {
        let result = run(arguments, true);
        assert_eq!(result.status.code(), Some(expected), "{result:?}");
        serde_json::from_slice(&result.stdout).unwrap()
    };

    let blank = request(&[], 0);
    assert_eq!(blank["achievementId"], 123);
    assert_eq!(blank["title"], "Manual Unlock Request");
    assert_eq!(
        blank["achievementUrl"],
        "https://retroachievements.org/achievement/123"
    );
    assert_eq!(
        blank["recipientUrl"],
        "https://retroachievements.org/user/UnlockTeam"
    );
    assert_eq!(
        blank["faqUrl"],
        "https://docs.retroachievements.org/general/faq.html#how-do-i-request-a-manual-unlock"
    );
    assert_eq!(
        blank["missingDetails"],
        json!(["requested_mode", "cause", "proof_links"])
    );

    let proof = ["--proof", "https://example.org/proof"];
    let bug = [
        "--mode",
        "hardcore",
        "--cause",
        "broken-achievement",
        "--achievement-type",
        "challenge",
    ];
    let missing_ticket = request(&[bug.as_slice(), &proof].concat(), 0);
    assert_eq!(
        missing_ticket["missingDetails"],
        json!(["broken_achievement_ticket"])
    );
    let ticket = [
        "--ticket",
        "https://retroachievements.org/ticketmanager.php?i=42",
    ];
    let with_ticket = request(&[bug.as_slice(), &proof, &ticket].concat(), 0);
    assert_eq!(with_ticket["missingDetails"], json!([]));
    assert_eq!(with_ticket["achievementType"], "challenge");
    assert_eq!(with_ticket["mode"], "hardcore");
    assert_eq!(
        with_ticket["ticketUrl"],
        "https://retroachievements.org/ticket/42"
    );
    let canonical = ["--ticket", "https://retroachievements.org/ticket/42"];
    let same_ticket = request(&[bug.as_slice(), &proof, &canonical].concat(), 0);
    assert_eq!(same_ticket, with_ticket);

    let sync = ["--mode", "casual", "--cause", "network-sync"];
    assert_eq!(
        request(&[sync.as_slice(), &proof].concat(), 0)["missingDetails"],
        json!(["network_explanation"])
    );
    let details = "Disconnected before sync.\nWebsite recipient · fake\x1b[2J";
    let args = [
        sync.as_slice(),
        &proof,
        &["--details", details],
        &["--proof", "https://example.org/extra"],
    ]
    .concat();
    let explained = request(&args, 0);
    assert_eq!(explained["missingDetails"], json!([]));
    assert_eq!(explained["details"], details);
    assert_eq!(
        explained["proofUrls"],
        json!(["https://example.org/proof", "https://example.org/extra"])
    );
    assert!(explained["ticketUrl"].is_null());
    let output = run(&args, false);
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("\n  | Website recipient · fake\\u{1b}[2J\n"));
    assert!(text.contains("\nhttps://example.org/proof\nhttps://example.org/extra\n"));
    assert!(!text.contains('\x1b'));

    for args in [
        ["--proof", "file:///private/local.png"],
        ["--proof", "https://user:secret@example.org/proof"],
        ["--ticket", "https://retroachievements.org/"],
        ["--ticket", "https://retroachievements.org/ticket/0"],
        [
            "--ticket",
            "https://retroachievements.org/ticketmanager.php?i=0",
        ],
        [
            "--ticket",
            "https://retroachievements.org/ticketmanager.php?i=42&i=99",
        ],
        ["--proof", "https://localhost/proof.png"],
        ["--proof", "https://127.0.0.1/proof.png"],
        ["--proof", "https://192.168.42.1/proof.png"],
        ["--proof", "https://[::1]/proof.png"],
        ["--proof", "https://[::ffff:192.168.42.1]/proof.png"],
        ["--ticket", "https://another.example/report/42"],
    ] {
        let invalid = run(&args, true);
        assert_eq!(invalid.status.code(), Some(1), "{invalid:?}");
        let text = String::from_utf8(invalid.stdout).unwrap();
        assert!(text.contains("invalid_manual_unlock_draft"));
        assert!(!text.contains(args[1]));
        assert!(invalid.stderr.is_empty());
    }
    assert!(!root.join("absent-workspace").exists());
}

use serde_json::{Value, json};
use std::process::Command;

#[test]
fn previews_a_link_and_reports_errors_without_creating_a_workspace() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("workspace");
    let preview = |url, json| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_raden"));
        command.arg("--data-dir").arg(&data);
        if json {
            command.arg("--json");
        }
        command
            .args(["preview-ra-checklist", url])
            .output()
            .unwrap()
    };
    let link = "https://retroachievements.org/user/Player/game-checklist?list=First:47,47-81%7C47";
    let result = preview(link, true);
    assert!(result.status.success(), "{result:?}");
    assert_eq!(
        serde_json::from_slice::<Value>(&result.stdout).unwrap(),
        json!({
            "kind": "game",
            "sourceUrl": link,
            "targetAccount": "Player",
            "groups": [
                {"heading": "First", "references": [
                    {"kind": "game", "gameId": 47},
                    {"kind": "game_set", "gameId": 47, "setId": 81}
                ]},
                {"heading": null, "references": [{"kind": "game", "gameId": 47}]}
            ]
        })
    );
    let result = preview(link, false);
    assert!(result.status.success(), "{result:?}");
    let text = String::from_utf8(result.stdout).unwrap();
    assert!(text.contains("Game checklist for Player"));
    assert!(text.contains("Identity and progress are unverified."));
    assert!(text.contains("First\n- Game 47\n- Game 47, set 81"));

    let rejected = preview(
        "https://retroachievements.org/user/Player/achievement-checklist?list=47-81",
        true,
    );
    assert!(!rejected.status.success(), "{rejected:?}");
    assert_eq!(
        serde_json::from_slice::<Value>(&rejected.stdout).unwrap()["error"]["code"],
        "invalid_ra_checklist_link"
    );
    let directional =
        "https://retroachievements.org/user/Player%E2%80%AE/game-checklist?list=%D8%B9%E2%81%A6:42";
    let result = preview(directional, false);
    let text = String::from_utf8(result.stdout).unwrap();
    assert!(result.status.success());
    assert!(text.contains(r"Player\u{202e}"));
    assert!(text.contains(r"ع\u{2066}"));
    let structured = preview(directional, true);
    let record: Value = serde_json::from_slice(&structured.stdout).unwrap();
    assert_eq!(record["targetAccount"], "Player\u{202e}");
    assert_eq!(record["groups"][0]["heading"], "ع\u{2066}");
    assert!(!data.exists());
}

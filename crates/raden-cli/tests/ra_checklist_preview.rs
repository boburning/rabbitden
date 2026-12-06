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

#[test]
fn exports_only_the_selected_public_checklist_fields() {
    let temp = tempfile::tempdir().unwrap();
    let workspace = temp.path().join("untouched");
    let selection_file = temp.path().join("selection.json");
    let run = |as_json, args: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_raden"));
        command
            .current_dir(temp.path())
            .arg("--data-dir")
            .arg(&workspace);
        if as_json {
            command.arg("--json");
        }
        command.args(args).output().unwrap()
    };
    let write = |value: &Value| std::fs::write(&selection_file, value.to_string()).unwrap();
    let game = json!({
        "kind":"game", "targetAccount":"Example_Player",
        "groups":[
            {"heading":"  Act 1: café & +",
             "references":[{"kind":"game","gameId":42},{"kind":"game_set","gameId":42,"setId":105}]},
            {"heading":null,"references":[{"kind":"game","gameId":42}]}
        ]
    });
    let achievement = json!({
        "kind":"achievement", "targetAccount":"Example",
        "groups":[{"heading":"Roadmap: 50%","references":[{"kind":"achievement","achievementId":7}]}]
    });

    for selection in [&game, &achievement] {
        write(selection);
        let exported = run(true, &["export-ra-checklist-link", "selection.json"]);
        assert!(exported.status.success(), "{exported:?}");
        let preview: Value = serde_json::from_slice(&exported.stdout).unwrap();
        assert_eq!(preview["targetAccount"], selection["targetAccount"]);
        assert_eq!(preview["groups"], selection["groups"]);
        assert_eq!(preview["kind"], selection["kind"]);
        let link = preview["sourceUrl"].as_str().unwrap();
        assert!(link.starts_with("https://retroachievements.org/user/"));
        assert!(link.contains("?list=%7C"));
        let reopened = run(true, &["preview-ra-checklist", link]);
        assert!(reopened.status.success(), "{reopened:?}");
        assert_eq!(
            serde_json::from_slice::<Value>(&reopened.stdout).unwrap(),
            preview
        );
        let plain = run(false, &["export-ra-checklist-link", "selection.json"]);
        assert!(plain.status.success(), "{plain:?}");
        let text = String::from_utf8(plain.stdout).unwrap();
        assert!(text.contains(selection["targetAccount"].as_str().unwrap()));
        assert!(text.contains(&format!("Share link\n{link}")));
        assert_eq!(
            std::fs::read_to_string(&selection_file).unwrap(),
            selection.to_string()
        );
    }

    let mut invalid_account = game.clone();
    invalid_account["targetAccount"] = json!("Example + 漢字");
    write(&invalid_account);
    let rejected = run(true, &["export-ra-checklist-link", "selection.json"]);
    assert!(!rejected.status.success(), "{rejected:?}");
    let error: Value = serde_json::from_slice(&rejected.stdout).unwrap();
    assert_eq!(error["error"]["code"], "invalid_ra_checklist_link");
    assert!(error.get("sourceUrl").is_none());

    for (field, value) in [
        ("heading", json!("An ambiguous | heading")),
        ("privateNotes", json!("Personal notes stay private")),
        (
            "references",
            json!([
                {"kind":"game_set","gameId":42,"setId":105},
                {"kind":"game_set","gameId":7,"setId":105}
            ]),
        ),
    ] {
        let mut invalid = game.clone();
        invalid["groups"][0][field] = value;
        write(&invalid);
        let rejected = run(true, &["export-ra-checklist-link", "selection.json"]);
        assert!(!rejected.status.success(), "{rejected:?}");
        let payload: Value = serde_json::from_slice(&rejected.stdout).unwrap();
        assert_eq!(payload["error"]["code"], "invalid_ra_checklist_link");
        assert!(payload.get("sourceUrl").is_none());
    }

    let mut invalid = achievement;
    invalid["groups"][0]["references"][0] = json!({"kind":"game","gameId":7});
    write(&invalid);
    let rejected = run(true, &["export-ra-checklist-link", "selection.json"]);
    assert!(!rejected.status.success(), "{rejected:?}");
    let error: Value = serde_json::from_slice(&rejected.stdout).unwrap();
    assert_eq!(error["error"]["code"], "invalid_ra_checklist_link");
    assert!(!workspace.exists());
}

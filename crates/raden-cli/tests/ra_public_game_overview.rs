use serde_json::{Value, json};
use std::{fs, process::Command};
use tempfile::TempDir;

#[test]
fn reports_release_and_selectable_set_identity_from_the_default_game_page() {
    let temp = TempDir::new().unwrap();
    let source = "https://retroachievements.org/game/81";
    let game = json!({
        "id": 81, "title": "Fixture A", "system": {"id": 4, "name": "Game Boy"},
        "developer": null, "publisher": "Fixture studio", "genre": "Puzzle",
        "achievementsPublished": 4,
        "releases": [
            {"id": 34, "title": "Fixture A", "region": "na", "releasedAt": null,
             "releasedAtGranularity": null, "isCanonicalGameTitle": true},
            {"id": 35, "title": "Fixture A Japanese release", "region": "jp",
             "releasedAt": "1990-01-01T00:00:00+00:00", "releasedAtGranularity": "year",
             "isCanonicalGameTitle": false}
        ]
    });
    let page = json!({
        "component": "game/[game]", "url": "/game/81",
        "props": {
            "game": game, "backingGame": {"id": 81},
            "initialView": "achievements", "isViewingPublishedAchievements": true,
            "selectableGameAchievementSets": [
                {"id": 123, "type": "core", "achievementSet": {"id": 123, "achievementsPublished": 4}},
                {"id": 456, "type": "will_be_bonus", "title": "Bonus",
                 "achievementSet": {"id": 789, "achievementsPublished": 0}}
            ],
            "recentVisibleComments": [{"body": "excluded-private-fixture"}]
        }
    });
    let run_capture = |command: &str, structured| {
        let mut raden = Command::new(env!("CARGO_BIN_EXE_raden"));
        if structured {
            raden.arg("--json");
        }
        raden
            .current_dir(temp.path())
            .args([
                "--data-dir",
                "unused",
                command,
                "overview.html",
                "--captured-at",
                "2026-01-01T00:00:00Z",
            ])
            .output()
            .unwrap()
    };
    let run_saved = |command: &str| run_capture(command, true);
    let inspect = |data: &Value, canonical: &str, command: &str| {
        let source = format!(
            "https://retroachievements.org{}",
            data["url"].as_str().unwrap()
        );
        let html = format!(
            r#"<html><head><link rel="canonical" href="{canonical}">
               <link rel="canonical" href="{source}" data-inertia></head><body>
               <script data-page="app" type="application/json">{data}</script></body></html>"#
        );
        fs::write(temp.path().join("overview.html"), html).unwrap();
        run_saved(command)
    };
    let run = |data: &Value, canonical: &str| inspect(data, canonical, "inspect-ra-game-overview");
    let run_selected = |data: &Value| inspect(data, source, "inspect-ra-game-set-page");
    let accepted = run(&page, source);
    assert!(accepted.status.success(), "{accepted:?}");
    assert!(!String::from_utf8_lossy(&accepted.stdout).contains("excluded-private-fixture"));
    let report: Value = serde_json::from_slice(&accepted.stdout).unwrap();
    assert_eq!(report["sourceUrl"], source);
    assert_eq!(report["gameId"], 81);
    assert!(report.get("advisories").is_none());
    assert!(report.get("contributorCredits").is_none());
    assert_eq!(report["pageSha256"].as_str().unwrap().len(), 64);
    assert_eq!(report["developer"], Value::Null);
    assert_eq!(report["publisher"], "Fixture studio");
    assert_eq!(report["releases"][0]["releasedAt"], Value::Null);
    assert_eq!(
        report["releases"][1],
        json!({
            "releaseId": 35, "title": "Fixture A Japanese release", "region": "jp",
            "releasedAt": "1990-01-01T00:00:00+00:00", "releasePrecision": "year",
            "canonicalTitle": false
        })
    );
    assert_eq!(
        report["selectableSets"][1],
        json!({
            "relationshipId": 456, "setId": 789, "sourceType": "will_be_bonus",
            "title": "Bonus", "publishedAchievements": 0
        })
    );

    assert!(
        !run(&page, "https://retroachievements.org/game/33")
            .status
            .success()
    );
    let mut shared = page.clone();
    let same_set = &mut shared["props"]["selectableGameAchievementSets"][1]["achievementSet"];
    *same_set = json!({"id": 123, "achievementsPublished": 4});
    let shared = run(&shared, source);
    assert!(shared.status.success(), "{shared:?}");
    let shared: Value = serde_json::from_slice(&shared.stdout).unwrap();
    assert_eq!(shared["selectableSets"][1]["relationshipId"], 456);
    assert_eq!(shared["selectableSets"][1]["setId"], 123);

    let mut signed_in = page.clone();
    signed_in["props"]["auth"] = json!({"user": {"id": 1}});
    assert!(!run(&signed_in, source).status.success());

    let mut selected = page.clone();
    selected["props"]["targetAchievementSetId"] = 789.into();
    assert!(!run(&selected, source).status.success());

    for (field, value) in [
        ("/url", json!("/game/81?set=789")),
        ("/props/backingGame/id", json!(789)),
        ("/props/isViewingPublishedAchievements", json!(false)),
        ("/props/game/releases/1/id", json!(34)),
        ("/props/game/releases/1/releasedAt", json!("soon")),
        ("/props/selectableGameAchievementSets/1/id", json!(123)),
        (
            "/props/selectableGameAchievementSets/1/achievementSet/id",
            json!(123),
        ),
        (
            "/props/selectableGameAchievementSets/1/achievementSet/id",
            json!(0),
        ),
    ] {
        let mut invalid = page.clone();
        *invalid.pointer_mut(field).unwrap() = value;
        let refused = run(&invalid, source);
        assert_eq!(refused.status.code(), Some(1), "{field} {refused:?}");
    }
    let mut selected = page.clone();
    selected["url"] = "/game/81?set=789".into();
    selected["props"]["targetAchievementSetId"] = 789.into();
    selected["props"]["backingGame"]["id"] = 193.into();
    selected["props"]["hasMatureContent"] = true.into();
    selected["props"]["hubs"] = json!([{"id":25577}, {"id":7869}]);
    let mut published = page.clone();
    published["props"]["aggregateCredits"] = json!({
        "achievementsAuthors": [
            {"displayName":"AuthorExample", "avatarUrl":"https://invalid.example/private-fixture", "count":30},
            {"displayName":5}, {"displayName":"  "}, {"displayName":"a\r\nb"}
        ],
        "achievementsMaintainers": [{"displayName":"MaintainerExample"}],
        "achievementsArtwork": [{"displayName":"AchievementArtExample"}],
        "achievementsDesign": [{"displayName":"DesignExample"}],
        "achievementSetArtwork": [{"displayName":"SetArtExample"}],
        "achievementSetBanner": [{"displayName":"BannerExample"}],
        "achievementsLogic": [{"displayName":"LogicExample"}],
        "achievementsTesting": [{"displayName":"TesterExample"}],
        "achievementsWriting": [{"displayName":"Writer\u{202e}Example"}],
        "hashCompatibilityTesting": [{"displayName":"HashExample"}],
        "unknownRole": [{"displayName":"PrivateFixture"}]
    });
    let default_with_credits = run(&published, source);
    assert!(
        default_with_credits.status.success(),
        "{default_with_credits:?}"
    );
    let output = String::from_utf8(default_with_credits.stdout).unwrap();
    assert!(!output.contains("private-fixture") && !output.contains("PrivateFixture"));
    let default_with_credits: Value = serde_json::from_str(&output).unwrap();
    let credits = json!([
        {"role":"achievement_author", "displayName":"AuthorExample"},
        {"role":"achievement_maintainer", "displayName":"MaintainerExample"},
        {"role":"achievement_artwork", "displayName":"AchievementArtExample"},
        {"role":"achievement_design", "displayName":"DesignExample"},
        {"role":"achievement_set_artwork", "displayName":"SetArtExample"},
        {"role":"achievement_set_banner", "displayName":"BannerExample"},
        {"role":"achievement_logic", "displayName":"LogicExample"},
        {"role":"achievement_set_playtesting", "displayName":"TesterExample"},
        {"role":"achievement_writing", "displayName":"Writer\u{202e}Example"},
        {"role":"hash_compatibility_testing", "displayName":"HashExample"}
    ]);
    assert_eq!(default_with_credits["contributorCredits"], credits);
    selected["props"]["aggregateCredits"] = published["props"]["aggregateCredits"].clone();
    let exact = run_selected(&selected);
    assert!(exact.status.success(), "{exact:?}");
    let selected_report: Value = serde_json::from_slice(&exact.stdout).unwrap();
    assert_eq!(selected_report["gameId"], 81);
    assert_eq!(selected_report["backingGameId"], 193);
    assert_eq!(selected_report["selectedSetId"], 789);
    assert_eq!(selected_report["sourceUrl"], format!("{source}?set=789"));
    assert!(selected_report.get("publishedAchievementIds").is_none());
    assert_eq!(selected_report["contributorCredits"], credits);
    assert_eq!(selected_report["selectableSets"][1]["relationshipId"], 456);
    assert_eq!(
        selected_report["advisories"],
        json!([
            {"kind":"mature_content","gameId":193,"officialUrl":"https://retroachievements.org/hub/7869"},
            {"kind":"photosensitive_epilepsy_warning","gameId":81,"officialUrl":"https://retroachievements.org/hub/25577"}
        ])
    );
    let file = temp.path().join("overview.html");
    let saved_html = fs::read_to_string(&file).unwrap();
    let plain = run_capture("inspect-ra-game-set-page", false);
    assert!(plain.status.success(), "{plain:?}");
    let plain = String::from_utf8(plain.stdout).unwrap();
    assert!(plain.contains("Contributor credits published for game 81"));
    assert!(plain.contains(r"Achievement writing · Writer\u{202e}Example"));
    assert!(!plain.contains('\u{202e}'));
    assert!(plain.contains("Published achievement IDs are unavailable in this capture."));
    let duplicate = saved_html.replace(
        r#""displayName":"AuthorExample""#,
        r#""displayName":"AuthorExample","displayName":"AnotherName""#,
    );
    assert_ne!(duplicate, saved_html);
    fs::write(&file, duplicate).unwrap();
    let output = run_saved("inspect-ra-game-set-page");
    assert!(output.status.success(), "{output:?}");
    let output: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        output["contributorCredits"],
        json!(&credits.as_array().unwrap()[1..])
    );

    for aggregate in [
        json!(["unavailable"]),
        json!({"achievementsAuthors":[{"name":"No role"}]}),
    ] {
        let mut malformed = selected.clone();
        malformed["props"]["aggregateCredits"] = aggregate;
        let report = run_selected(&malformed);
        assert!(report.status.success(), "{report:?}");
        let report: Value = serde_json::from_slice(&report.stdout).unwrap();
        assert!(report.get("contributorCredits").is_none());
    }

    let mut published = selected.clone();
    published["props"]["game"]["gameAchievementSets"] = json!([
        {"id":456,"achievementSet":{"id":789,"achievementsPublished":0,"achievements":[]}}
    ]);
    let empty = run_selected(&published);
    assert!(empty.status.success(), "{empty:?}");
    let empty: Value = serde_json::from_slice(&empty.stdout).unwrap();
    assert_eq!(empty["publishedAchievementIds"], json!([]));
    published["props"]["selectableGameAchievementSets"][1]["achievementSet"]["achievementsPublished"] =
        3.into();
    published["props"]["game"]["gameAchievementSets"][0]["achievementSet"] = json!({
        "id":789, "achievementsPublished":3,
        "achievements":[{"id":301,"title":"spoiler-fixture"},{"id":33},{"id":9}]
    });
    let evidence = run_selected(&published);
    assert!(evidence.status.success(), "{evidence:?}");
    assert!(!String::from_utf8_lossy(&evidence.stdout).contains("spoiler-fixture"));
    let evidence: Value = serde_json::from_slice(&evidence.stdout).unwrap();
    assert_eq!(evidence["publishedAchievementIds"], json!([301, 33, 9]));
    assert_eq!(evidence["selectedSetId"], 789);
    assert_eq!(evidence["backingGameId"], 193);
    let duplicate_id = fs::read_to_string(&file).unwrap().replace(
        r#""id":301,"title":"spoiler-fixture""#,
        r#""id":301,"id":55,"title":"spoiler-fixture""#,
    );
    assert!(duplicate_id.contains(r#""id":301,"id":55"#));
    fs::write(&file, duplicate_id).unwrap();
    let evidence = run_saved("inspect-ra-game-set-page");
    assert!(evidence.status.success(), "{evidence:?}");
    let evidence: Value = serde_json::from_slice(&evidence.stdout).unwrap();
    assert!(evidence.get("publishedAchievementIds").is_none());

    for (path, invalid) in [
        ("/props/game/gameAchievementSets/0/id", json!(123)),
        (
            "/props/game/gameAchievementSets/0/achievementSet/id",
            json!(123),
        ),
        (
            "/props/game/gameAchievementSets/0/achievementSet/achievementsPublished",
            json!(4),
        ),
        (
            "/props/game/gameAchievementSets/0/achievementSet/achievements",
            json!([{"id":301},{"id":9}]),
        ),
        (
            "/props/game/gameAchievementSets/0/achievementSet/achievements/0/id",
            json!(33),
        ),
        (
            "/props/game/gameAchievementSets/0/achievementSet/achievements/0/id",
            json!(0),
        ),
        (
            "/props/game/gameAchievementSets/0/achievementSet/achievements/0/id",
            json!("301"),
        ),
        ("/props/game/gameAchievementSets", json!([])),
    ] {
        let mut malformed = published.clone();
        *malformed.pointer_mut(path).unwrap() = invalid;
        let result = run_selected(&malformed);
        assert!(result.status.success(), "{path} {result:?}");
        let record: Value = serde_json::from_slice(&result.stdout).unwrap();
        assert!(record.get("publishedAchievementIds").is_none(), "{path}");
    }
    for (rows, count) in [
        (r#"{"id":17,"id":25577}"#, 1),
        (r#"{"id":25577,"id":17},{"id":25577}"#, 2),
    ] {
        let raw_capture = saved_html.replace(r#"{"id":25577}"#, rows);
        assert_ne!(raw_capture, saved_html);
        fs::write(&file, raw_capture).unwrap();
        let output = run_saved("inspect-ra-game-set-page");
        assert!(output.status.success(), "{output:?}");
        let advisories: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(
            advisories["advisories"],
            json!(&selected_report["advisories"].as_array().unwrap()[..count]),
        );
    }
    let mut incomplete = selected.clone();
    incomplete["props"]["hasMatureContent"] = "true".into();
    incomplete["props"]["hubs"] =
        json!([{"id":"25577"}, {"title":"Photosensitive Epilepsy Warning"}]);
    let incomplete = run_selected(&incomplete);
    assert!(incomplete.status.success(), "{incomplete:?}");
    let incomplete: Value = serde_json::from_slice(&incomplete.stdout).unwrap();
    assert!(incomplete.get("advisories").is_none());
    assert!(!run(&selected, source).status.success());
    assert!(!run_selected(&page).status.success());
    for (field, value) in [
        ("/url", json!("/game/81?set=790")),
        ("/url", json!("/game/81?set=789&unpublished=1")),
        ("/props/backingGame/id", json!(0)),
        (
            "/props/selectableGameAchievementSets/1/achievementSet/id",
            json!(790),
        ),
    ] {
        let mut invalid = selected.clone();
        *invalid.pointer_mut(field).unwrap() = value;
        let refused = run_selected(&invalid);
        assert_eq!(refused.status.code(), Some(1), "{field} {refused:?}");
    }
    assert!(!temp.path().join("unused").exists());
}

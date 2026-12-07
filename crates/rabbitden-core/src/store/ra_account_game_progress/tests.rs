use super::*;
use crate::{
    WorkspaceRestoreTarget, preview_workspace_replacement, preview_workspace_replacement_undo,
    preview_workspace_restore, ra_web_api::loopback_exchange, replace_workspace,
    restore_workspace_backup, undo_workspace_replacement,
};
use serde_json::Value;

const ACCOUNT: &str = "00000000000000000000000ABC";
const ANOTHER_ACCOUNT: &str = "00000000000000000000000ABD";
const GAME: u32 = 101;

async fn respond(
    library: &Library,
    client: &RaWebApi,
    account: &str,
    key: &str,
    body: &str,
) -> Result<RaAccountGameProgress> {
    let resource = "/API/API_GetGameInfoAndUserProgress.php";
    loopback_exchange(
        &format!("{resource}?{}", progress_query(account, GAME)),
        key,
        "200 OK",
        &format!("Content-Length: {}\r\n", body.len()),
        body,
        |base| async move {
            library
                .request_account_game_progress(
                    account,
                    GAME,
                    client,
                    &format!("{base}{resource}"),
                    key,
                )
                .await
        },
    )
    .await
}

fn response(award_kind: Option<&str>, awarded_at: Option<&str>) -> Value {
    serde_json::json!({
        "ID": GAME,
        "Title": "Synthetic cartridge",
        "ConsoleID": 7,
        "NumAchievements": 3,
        "NumAwardedToUser": 3,
        "NumAwardedToUserHardcore": 2,
        "HighestAwardKind": award_kind,
        "HighestAwardDate": awarded_at,
        "Achievements": {
            "100": {"ID": 100, "Title": "Beginning", "DateEarned": "2026-01-01 00:00:00", "DateEarnedHardcore": "2026-01-01 00:00:00"},
            "101": {"ID": 101, "Title": "First crossing", "DateEarned": "2026-01-02 00:00:00", "DateEarnedHardcore": "2026-01-02 00:00:00"},
            "102": {"ID": 102, "Title": "Second crossing", "DateEarned": "2026-01-03 00:00:00"}
        }
    })
}

#[tokio::test]
async fn achievement_filter_pages_within_one_saved_capture() {
    use RaAchievementProgressFilter::{All, CasualToHardcore};
    use RaAchievementProgressPageState::{Captured, SnapshotChanged};

    let scratch = tempfile::tempdir().unwrap();
    let library = LibraryLocation::Explicit(scratch.path().join("library.sqlite3"))
        .open()
        .await
        .unwrap();
    let client = RaWebApi::loopback_fixture_client().unwrap();
    let key = "synthetic-achievement-filter-key";
    let date = "2026-01-03 00:00:00";
    let mut body = response(None, None);
    body["Achievements"]["101"] = serde_json::json!({"ID": 101, "Title": "Unplayed"});
    body["Achievements"]["103"] = serde_json::json!({"ID": 103, "Title": "In Hardcore", "DateEarned": date, "DateEarnedHardcore": date});
    body["Achievements"]["104"] =
        serde_json::json!({"ID": 104, "Title": "Next in Casual", "DateEarned": date});
    body["NumAchievements"] = 5.into();
    body["NumAwardedToUser"] = 4.into();
    respond(&library, &client, ACCOUNT, key, &body.to_string())
        .await
        .unwrap();

    let read = async |filter, cursor: Option<&str>| {
        library
            .ra_achievement_progress_page(ACCOUNT, GAME, 1, filter, cursor)
            .await
            .unwrap()
            .state
    };
    let Captured { entries, .. } = read(All, None).await else {
        panic!("expected the unfiltered capture");
    };
    assert_eq!(entries[0].achievement_id, 100);
    let Captured {
        entries,
        next_cursor: Some(next),
        ..
    } = read(CasualToHardcore, None).await
    else {
        panic!("expected two filtered pages");
    };
    assert_eq!(entries[0].achievement_id, 102);
    let Captured {
        entries,
        next_cursor: None,
        ..
    } = read(CasualToHardcore, Some(&next)).await
    else {
        panic!("expected the final filtered page");
    };
    assert_eq!(entries[0].achievement_id, 104);
    assert!(matches!(read(All, Some(&next)).await, SnapshotChanged));

    body["Achievements"]["102"]["DateEarnedHardcore"] = date.into();
    body["Achievements"]["104"]["DateEarnedHardcore"] = date.into();
    body["NumAwardedToUserHardcore"] = 4.into();
    respond(&library, &client, ACCOUNT, key, &body.to_string())
        .await
        .unwrap();
    assert!(matches!(
        read(CasualToHardcore, Some(&next)).await,
        SnapshotChanged
    ));
    assert!(matches!(
        read(CasualToHardcore, None).await,
        Captured { entries, next_cursor: None, .. } if entries.is_empty()
    ));
}

#[tokio::test]
async fn workspace_replacement_and_undo_move_the_exact_achievement_snapshot() {
    let scratch = tempfile::tempdir().unwrap();
    let workspace = scratch.path().join("workspace");
    std::fs::create_dir(&workspace).unwrap();
    let location = LibraryLocation::Explicit(workspace.join("library.sqlite3"));
    let library = location.open().await.unwrap();
    let key = "synthetic-fixture-key-for-workspace-replacement";
    let client = RaWebApi::loopback_fixture_client().unwrap();
    let incoming = scratch.path().join("incoming.sqlite3");
    let preserved = scratch.path().join("preserved.sqlite3");
    let target = WorkspaceRestoreTarget::Directory(&workspace);
    let read = async || {
        serde_json::to_value(
            library
                .ra_achievement_progress(ACCOUNT, GAME, 100)
                .await
                .unwrap(),
        )
        .unwrap()
    };

    let mut locked = response(None, None);
    locked["Achievements"]["100"] =
        serde_json::json!({"ID": 100, "Title": "First Route", "Type": "missable"});
    locked["NumAwardedToUser"] = 2.into();
    locked["NumAwardedToUserHardcore"] = 1.into();
    respond(&library, &client, ACCOUNT, key, &locked.to_string())
        .await
        .unwrap();
    let earlier = read().await;
    assert_eq!(earlier["achievementType"], "missable");
    assert_eq!(earlier["title"], "First Route");
    location.backup_workspace(&incoming).await.unwrap();

    let mut updated = response(None, None);
    updated["Achievements"]["100"]["Type"] = "future_type".into();
    updated["Achievements"]["100"]["Title"] = "Second Route".into();
    respond(&library, &client, ACCOUNT, key, &updated.to_string())
        .await
        .unwrap();
    let later = read().await;
    assert!(later["achievementType"].is_null());
    assert_eq!(later["title"], "Second Route");
    assert_ne!(earlier, later);
    let mut invalid = updated;
    invalid["Achievements"]["100"]["Title"] = key.into();
    assert!(
        respond(&library, &client, ACCOUNT, key, &invalid.to_string())
            .await
            .is_err()
    );
    assert_eq!(read().await, later);
    location.backup_workspace(&preserved).await.unwrap();

    let review = preview_workspace_replacement(&incoming, &preserved, target)
        .await
        .unwrap();
    let guard = crate::paths::try_claim_ra_account_selection(library.database_path()).unwrap();
    let error = replace_workspace(&incoming, &preserved, target, &review.fingerprint)
        .await
        .unwrap_err();
    assert_eq!(error.code(), crate::ErrorCode::RaAccountSelectionBusy);
    assert_eq!(read().await, later);
    drop(guard);

    replace_workspace(&incoming, &preserved, target, &review.fingerprint)
        .await
        .unwrap();
    assert_eq!(read().await, earlier);

    let review = preview_workspace_replacement_undo(&preserved, &incoming, target)
        .await
        .unwrap();
    undo_workspace_replacement(&preserved, &incoming, target, &review.fingerprint)
        .await
        .unwrap();
    assert_eq!(read().await, later);
}

#[tokio::test]
async fn caches_the_reported_award_without_inventing_one_from_unlock_counts() {
    let scratch = tempfile::tempdir().unwrap();
    let location = LibraryLocation::Explicit(scratch.path().join("library.sqlite3"));
    let library = location.open().await.unwrap();
    assert!(
        library
            .ra_account_game_progress(ACCOUNT, GAME)
            .await
            .unwrap()
            .is_none()
    );
    let key = format!("synthetic-fixture-key-{}", std::process::id());
    let client = RaWebApi::loopback_fixture_client().unwrap();
    let without_award = response(None, None).to_string();
    let before = respond(&library, &client, ACCOUNT, &key, &without_award)
        .await
        .unwrap();
    assert_eq!(
        (
            before.published_achievements,
            before.unlocked_achievements,
            before.hardcore_unlocks
        ),
        (3, 3, 2)
    );
    assert!(before.highest_award.is_none());
    assert_eq!(before.source_url, source_url(ACCOUNT, GAME));
    assert_eq!(
        before.response_sha256,
        hex::encode(Sha256::digest(without_award.as_bytes()))
    );

    let date = "2026-01-01T00:00:00+00:00";
    let beaten = response(Some("beaten-softcore"), Some(date));
    let first = respond(&library, &client, ACCOUNT, &key, &beaten.to_string())
        .await
        .unwrap();
    let award = first.highest_award.as_ref().unwrap();
    assert_eq!(award.kind, RaOfficialAwardKind::BeatenCasual);
    assert_eq!(award.awarded_at, date);
    let mastered = response(Some("mastered"), Some(date));
    let other = respond(
        &library,
        &client,
        ANOTHER_ACCOUNT,
        &key,
        &mastered.to_string(),
    )
    .await
    .unwrap();
    assert_eq!(
        other.highest_award.unwrap().kind,
        RaOfficialAwardKind::Mastered
    );
    for (source, expected) in [
        ("completed", RaOfficialAwardKind::Completed),
        ("beaten-hardcore", RaOfficialAwardKind::BeatenHardcore),
    ] {
        let official = response(Some(source), Some(date));
        let read = respond(
            &library,
            &client,
            ANOTHER_ACCOUNT,
            &key,
            &official.to_string(),
        )
        .await
        .unwrap();
        assert_eq!(read.highest_award.unwrap().kind, expected);
    }

    let unavailable = respond(&library, &client, ACCOUNT, &key, "[]")
        .await
        .unwrap_err();
    assert_eq!(
        unavailable.code(),
        crate::ErrorCode::RaWebApiRecordUnavailable
    );
    let mut unrelated = beaten.clone();
    unrelated["ID"] = (GAME + 1).into();
    let mut reflected = beaten.clone();
    reflected["Title"] = key.clone().into();
    let mut missing_award = beaten.clone();
    missing_award
        .as_object_mut()
        .unwrap()
        .remove("HighestAwardKind");
    for body in [
        unrelated,
        reflected,
        missing_award,
        response(Some("mastered"), None),
    ] {
        let failure = respond(&library, &client, ACCOUNT, &key, &body.to_string())
            .await
            .unwrap_err();
        assert_eq!(failure.code(), crate::ErrorCode::RaWebApiInvalidResponse);
        assert!(!failure.to_string().contains(&key));
    }
    let earlier = before.fetched_at.parse().unwrap();
    let (_, earlier_details) =
        parse_progress(without_award.as_bytes(), ACCOUNT, GAME, &key, earlier).unwrap();
    assert!(
        library
            .publish_account_game_progress(&before, &earlier_details, earlier)
            .await
            .is_err()
    );
    let saved = library
        .ra_account_game_progress(&ACCOUNT.to_ascii_lowercase(), GAME)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        serde_json::to_value(&saved).unwrap(),
        serde_json::to_value(&first).unwrap()
    );
    assert!(!serde_json::to_string(&saved).unwrap().contains(&key));
    assert!(
        library
            .ra_account_game_progress(ACCOUNT, GAME + 1)
            .await
            .unwrap()
            .is_none()
    );

    let backup = scratch.path().join("progress.backup.sqlite3");
    location.backup_workspace(&backup).await.unwrap();
    let destination = scratch.path().join("restored");
    std::fs::create_dir(&destination).unwrap();
    let target = WorkspaceRestoreTarget::Directory(&destination);
    let plan = preview_workspace_restore(&backup, target).await.unwrap();
    restore_workspace_backup(&backup, target, plan.fingerprint.as_deref().unwrap())
        .await
        .unwrap();
    let restored = Library::open(destination.join("library.sqlite3"))
        .await
        .unwrap();
    let progress = restored
        .ra_account_game_progress(ACCOUNT, GAME)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        serde_json::to_value(&saved).unwrap(),
        serde_json::to_value(progress).unwrap()
    );
}

#[tokio::test]
async fn retains_exact_achievement_dates_and_replaces_only_complete_details() {
    use RaAchievementProgressState::{Listed, SnapshotUnavailable, Unlisted};

    let scratch = tempfile::tempdir().unwrap();
    let library = LibraryLocation::Explicit(scratch.path().join("library.sqlite3"))
        .open()
        .await
        .unwrap();
    let key = "synthetic-fixture-key-for-achievement-ids";
    let client = RaWebApi::loopback_fixture_client().unwrap();
    let mut legacy_summary = response(None, None);
    legacy_summary
        .as_object_mut()
        .unwrap()
        .remove("Achievements");
    let incomplete_error = respond(&library, &client, ACCOUNT, key, &legacy_summary.to_string())
        .await
        .unwrap_err();
    assert_eq!(
        incomplete_error.code(),
        crate::ErrorCode::RaWebApiInvalidResponse
    );
    assert!(
        library
            .ra_account_game_progress(ACCOUNT, GAME)
            .await
            .unwrap()
            .is_none()
    );
    assert!(matches!(
        library
            .ra_achievement_progress(ACCOUNT, GAME, 100)
            .await
            .unwrap()
            .state,
        SnapshotUnavailable
    ));

    let mut complete = response(None, None);
    complete["Achievements"]["100"] = serde_json::json!({"ID": 100, "Title": "Beginning"});
    complete["Achievements"]["101"]["Type"] = "progression".into();
    complete["Achievements"]["102"]["Type"] = Value::Null;
    let complete_body = complete.to_string();
    let summary = respond(&library, &client, ACCOUNT, key, &complete_body)
        .await
        .unwrap();
    let read = async |id| {
        library
            .ra_achievement_progress(ACCOUNT, GAME, id)
            .await
            .unwrap()
    };
    let hardcore = read(101).await;
    assert!(matches!(
        hardcore.state,
        Listed {
            title: Some(title),
            earned_at: Some(earned),
            hardcore_earned_at: Some(hardcore),
            achievement_type: Some(RaAchievementType::Progression)
        }
            if title == "First crossing" && earned == "2026-01-02 00:00:00" && hardcore == earned
    ));
    let source = hardcore.source.unwrap();
    assert_eq!(source.source_url, summary.source_url);
    assert_eq!(source.fetched_at, summary.fetched_at);
    assert_eq!(source.response_sha256, summary.response_sha256);
    assert!(matches!(
        read(102).await.state,
        Listed {
            earned_at: Some(earned),
            hardcore_earned_at: None,
            achievement_type: Some(RaAchievementType::NoType),
            ..
        }
            if earned == "2026-01-03 00:00:00"
    ));
    assert!(matches!(
        read(100).await.state,
        Listed {
            earned_at: None,
            hardcore_earned_at: None,
            achievement_type: None,
            ..
        }
    ));
    assert!(matches!(read(999).await.state, Unlisted));
    assert!(matches!(
        library
            .ra_achievement_progress(ANOTHER_ACCOUNT, GAME, 101)
            .await
            .unwrap()
            .state,
        SnapshotUnavailable
    ));

    let mut incomplete = complete.clone();
    incomplete["Achievements"]
        .as_object_mut()
        .unwrap()
        .remove("102");
    let invalid_dates = [
        "2026-02-30 00:00:00",
        "2026-01-01\n00:00:00",
        "2026-01-01 00:00: 1",
        "2026-06-30 12:22:60",
    ]
    .map(|date| {
        let mut body = complete.clone();
        body["Achievements"]["101"]["DateEarned"] = date.into();
        body.to_string()
    });
    let mut null_map = complete.clone();
    null_map["Achievements"] = Value::Null;
    let mut null_date = complete.clone();
    null_date["Achievements"]["101"]["DateEarned"] = Value::Null;
    null_date["Achievements"]["101"]["DateEarnedHardcore"] = Value::Null;
    let mut mismatched_id = complete.clone();
    mismatched_id["Achievements"]["101"]["ID"] = 102.into();
    let mut invalid_type = complete.clone();
    invalid_type["Achievements"]["101"]["Type"] = serde_json::json!([1]);
    let mut missing_title = complete.clone();
    missing_title["Achievements"]["101"]
        .as_object_mut()
        .unwrap()
        .remove("Title");
    let initial_row = format!(r#""100":{}"#, complete["Achievements"]["100"]);
    let repeated = complete_body.replace(&initial_row, &format!("{initial_row},{initial_row}"));
    assert_ne!(repeated, complete_body);
    for invalid in [
        legacy_summary.to_string(),
        incomplete.to_string(),
        null_map.to_string(),
        null_date.to_string(),
        mismatched_id.to_string(),
        invalid_type.to_string(),
        missing_title.to_string(),
        repeated,
    ]
    .into_iter()
    .chain(invalid_dates)
    {
        let error = respond(&library, &client, ACCOUNT, key, &invalid)
            .await
            .unwrap_err();
        assert_eq!(error.code(), crate::ErrorCode::RaWebApiInvalidResponse);
    }
    let preserved = read(101).await;
    assert_eq!(
        preserved.source.unwrap().response_sha256,
        summary.response_sha256
    );
    assert!(
        matches!(preserved.state, Listed { title: Some(title), .. } if title == "First crossing")
    );

    let mut replacement = complete;
    replacement["NumAchievements"] = 1.into();
    replacement["Achievements"] =
        serde_json::json!({"102": {"ID":102, "Title":"Another ending", "Type":"win_condition"}});
    let refreshed = respond(&library, &client, ACCOUNT, key, &replacement.to_string())
        .await
        .unwrap();
    assert!(matches!(read(101).await.state, Unlisted));
    let locked = read(102).await;
    assert!(matches!(
        locked.state,
        Listed {
            title: Some(title),
            earned_at: None,
            hardcore_earned_at: None,
            achievement_type: Some(RaAchievementType::WinCondition)
        } if title == "Another ending"
    ));
    assert_eq!(
        locked.source.unwrap().response_sha256,
        refreshed.response_sha256
    );
}

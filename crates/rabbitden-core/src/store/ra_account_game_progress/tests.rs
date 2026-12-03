use super::*;
use crate::{
    WorkspaceRestoreTarget, preview_workspace_restore, ra_web_api::loopback_exchange,
    restore_workspace_backup,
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
        "Achievements": {}
    })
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
    assert!(
        library
            .publish_account_game_progress(&before, earlier)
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

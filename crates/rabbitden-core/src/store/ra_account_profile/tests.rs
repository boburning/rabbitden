use super::*;
use crate::{
    WorkspaceRestoreTarget, preview_workspace_restore, ra_web_api::loopback_exchange,
    restore_workspace_backup,
};

const ACCOUNT: &str = "00000000000000000000000ABC";
const ANOTHER_ACCOUNT: &str = "00000000000000000000000ABD";

async fn respond(
    library: &Library,
    client: &RaWebApi,
    lookup: &str,
    key: &str,
    status: &str,
    body: &str,
) -> Result<RaAccountProfile> {
    let resource = "/API/API_GetUserProfile.php";
    loopback_exchange(
        &format!("{resource}?u={lookup}"),
        key,
        status,
        &format!("Content-Length: {}\r\n", body.len()),
        body,
        |base| async move {
            library
                .request_account_profile(lookup, client, &format!("{base}{resource}"), key)
                .await
        },
    )
    .await
}

fn profile_json(account: &str, name: &str, login: &str, untracked: u8) -> String {
    serde_json::json!({
        "ULID": account,
        "User": name,
        "TotalPoints": 190,
        "TotalSoftcorePoints": 80,
        "Untracked": untracked,
        "Permissions": 2,
        "UserPic": format!("/UserPic/{login}.png"),
        "Motto": "This field is outside the cached profile projection"
    })
    .to_string()
}

#[tokio::test]
async fn caches_profile_by_stable_identity_and_preserves_it_after_failed_refreshes() {
    let scratch = tempfile::tempdir().unwrap();
    let location = LibraryLocation::Explicit(scratch.path().join("library.sqlite3"));
    let library = location.open().await.unwrap();
    assert!(library.ra_account_profile(ACCOUNT).await.unwrap().is_none());
    assert!(library.selected_ra_account().await.unwrap().is_none());
    let key = format!("synthetic-fixture-key-{}", std::process::id());
    let client = RaWebApi::loopback_fixture_client().unwrap();
    let response = profile_json(
        &ACCOUNT.to_ascii_lowercase(),
        "OldDisplayName",
        "loginalias",
        1,
    );
    let first = respond(&library, &client, "LoginAlias", &key, "200 OK", &response)
        .await
        .unwrap();
    assert_eq!(first.account_ulid, ACCOUNT);
    assert_eq!(first.rank_tracking, RaRankTracking::Untracked);
    assert_eq!((first.hardcore_points, first.casual_points), (190, 80));
    assert_eq!(first.source_url, profile_source_url("LoginAlias"));
    let offline_client = RaWebApi::default();
    let cached = location
        .find_ra_account_profile(&offline_client, &ACCOUNT.to_ascii_lowercase())
        .await
        .unwrap();
    assert_eq!(cached.account_ulid, ACCOUNT);
    assert_eq!(cached.response_sha256, first.response_sha256);
    assert!(library.selected_ra_account().await.unwrap().is_none());
    library
        .select_ra_account(Some(&ACCOUNT.to_ascii_lowercase()))
        .await
        .unwrap();
    assert_eq!(
        first.response_sha256,
        hex::encode(Sha256::digest(response.as_bytes()))
    );

    let by_display = respond(
        &library,
        &client,
        "olddisplayname",
        &key,
        "200 OK",
        &response,
    )
    .await
    .unwrap();
    assert_eq!(by_display.account_ulid, ACCOUNT);

    let later = profile_json(ACCOUNT, "UpdatedDisplayName", "LoginAlias", 0);
    let updated = respond(&library, &client, ACCOUNT, &key, "200 OK", &later)
        .await
        .unwrap();
    assert_eq!(updated.display_name, "UpdatedDisplayName");
    assert_eq!(updated.rank_tracking, RaRankTracking::Tracked);
    assert!(updated.fetched_at > first.fetched_at);
    let selected = library.selected_ra_account().await.unwrap().unwrap();
    assert_eq!(selected.account_ulid, ACCOUNT);
    assert_eq!(selected.display_name, "UpdatedDisplayName");

    let other = profile_json(ANOTHER_ACCOUNT, "WrongAccount", "DifferentLogin", 0);
    let reflected = profile_json(ACCOUNT, &key, "LoginAlias", 0);
    let invalid_tracking = profile_json(ACCOUNT, "UnexpectedStatus", "LoginAlias", 2);
    let unrelated_name = respond(&library, &client, "LoginAlias", &key, "200 OK", &other)
        .await
        .unwrap_err();
    assert_eq!(
        unrelated_name.code(),
        crate::ErrorCode::RaWebApiInvalidResponse
    );
    let mut missing_id: serde_json::Value = serde_json::from_str(&later).unwrap();
    missing_id.as_object_mut().unwrap().remove("ULID");
    let missing_id = missing_id.to_string();
    for body in [
        other.as_str(),
        reflected.as_str(),
        invalid_tracking.as_str(),
        missing_id.as_str(),
        r#"["00000000000000000000000ABC","NotAProfile",190,80,0]"#,
    ] {
        let result = respond(&library, &client, ACCOUNT, &key, "200 OK", body)
            .await
            .unwrap_err();
        assert_eq!(result.code(), crate::ErrorCode::RaWebApiInvalidResponse);
        assert!(!result.to_string().contains(&key));
    }
    assert_eq!(
        respond(&library, &client, ACCOUNT, &key, "404 Not Found", "[]")
            .await
            .unwrap_err()
            .code(),
        crate::ErrorCode::RaWebApiRecordUnavailable
    );
    assert!(
        library
            .ra_account_profile(ANOTHER_ACCOUNT)
            .await
            .unwrap()
            .is_none()
    );

    let stale = first.fetched_at.parse().unwrap();
    assert!(
        library
            .publish_account_profile(&first, stale)
            .await
            .is_err()
    );
    let saved = library
        .ra_account_profile(&ACCOUNT.to_ascii_lowercase())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        serde_json::to_value(&saved).unwrap(),
        serde_json::to_value(&updated).unwrap()
    );
    assert!(!serde_json::to_string(&saved).unwrap().contains(&key));
    assert!(
        library
            .select_ra_account(Some(ANOTHER_ACCOUNT))
            .await
            .is_err()
    );
    assert_eq!(
        library
            .selected_ra_account()
            .await
            .unwrap()
            .unwrap()
            .account_ulid,
        ACCOUNT
    );

    respond(&library, &client, ANOTHER_ACCOUNT, &key, "200 OK", &other)
        .await
        .unwrap();
    assert_eq!(
        library
            .selected_ra_account()
            .await
            .unwrap()
            .unwrap()
            .account_ulid,
        ACCOUNT
    );
    library
        .select_ra_account(Some(ANOTHER_ACCOUNT))
        .await
        .unwrap();

    let backup = scratch.path().join("profile.backup.sqlite3");
    location.backup_workspace(&backup).await.unwrap();
    let directory = scratch.path().join("restored");
    std::fs::create_dir(&directory).unwrap();
    let review = preview_workspace_restore(&backup, WorkspaceRestoreTarget::Directory(&directory))
        .await
        .unwrap();
    restore_workspace_backup(
        &backup,
        WorkspaceRestoreTarget::Directory(&directory),
        review.fingerprint.as_deref().unwrap(),
    )
    .await
    .unwrap();
    let restored = Library::open(directory.join("library.sqlite3"))
        .await
        .unwrap();
    let restored_profile = restored.ra_account_profile(ACCOUNT).await.unwrap().unwrap();
    assert_eq!(
        serde_json::to_value(&saved).unwrap(),
        serde_json::to_value(restored_profile).unwrap()
    );
    assert_eq!(
        restored
            .selected_ra_account()
            .await
            .unwrap()
            .unwrap()
            .account_ulid,
        ANOTHER_ACCOUNT
    );
    restored.select_ra_account(None).await.unwrap();
    assert!(restored.selected_ra_account().await.unwrap().is_none());
    assert!(
        restored
            .ra_account_profile(ANOTHER_ACCOUNT)
            .await
            .unwrap()
            .is_some()
    );
    assert_eq!(
        library
            .selected_ra_account()
            .await
            .unwrap()
            .unwrap()
            .account_ulid,
        ANOTHER_ACCOUNT
    );
}

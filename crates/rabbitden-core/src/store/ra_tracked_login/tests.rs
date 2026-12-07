use super::*;
use crate::{
    RaAccountProfile, RaRankTracking,
    ra_web_api::{loopback_exchange, loopback_post_exchange},
};
use jiff::Timestamp;

const ACCOUNT: &str = "00000000000000000000000ABC";
const ANOTHER_ACCOUNT: &str = "00000000000000000000000ABD";
const KEY: &str = "synthetic-fixture-key";
const LOGIN_PATH: &str = "/dorequest.php";
const PROFILE_PATH: &str = "/API/API_GetUserProfile.php";
const FORM: &str = "application/x-www-form-urlencoded";
const EXPECTED_FORM: &[u8] = b"r=login2&u=playerone&p=fixture+pass%26word";
const ACCEPTED: &str = r#"{"Success":true,"User":"PlayerOne","AvatarUrl":"https://media.retroachievements.org/UserPic/PlayerOne.png","AvatarUpdatedAt":0,"Token":"FixtureToken0001","Score":0,"SoftcoreScore":0,"Messages":0,"Permissions":1,"AccountType":"Registered"}"#;

async fn selected_library(scratch: &tempfile::TempDir) -> Library {
    let library = LibraryLocation::Explicit(scratch.path().join("library.sqlite3"))
        .open()
        .await
        .unwrap();
    let profile = RaAccountProfile {
        account_ulid: ACCOUNT.into(),
        display_name: "PlayerOne".into(),
        hardcore_points: 0,
        casual_points: 0,
        rank_tracking: RaRankTracking::Tracked,
        source_url: format!("{PROFILE_URL}?u={ACCOUNT}"),
        fetched_at: "2026-01-01T00:00:00Z".into(),
        response_sha256: "0".repeat(64),
    };
    let started: Timestamp = "2026-01-01T00:00:00Z".parse().unwrap();
    library
        .publish_account_profile(&profile, started)
        .await
        .unwrap();
    library.select_ra_account(Some(ACCOUNT)).await.unwrap();
    library
}

fn profile_json(account: &str) -> String {
    serde_json::json!({
        "ULID": account,
        "User": "PlayerOne",
        "TotalPoints": 0,
        "TotalSoftcorePoints": 0,
        "Untracked": 0,
        "UserPic": "/UserPic/PlayerOne.png",
    })
    .to_string()
}

fn login_input(password: Zeroizing<Vec<u8>>) -> TrackedLoginInput<'static> {
    TrackedLoginInput {
        expected_account_ulid: ACCOUNT,
        username: "playerone",
        password,
    }
}

/// Run setup against one login response and, when given, one profile response.
async fn set_up(
    library: &Library,
    login_status: &str,
    login_body: &str,
    profile_account: Option<&str>,
) -> Result<TrackedRetroArchCredential> {
    let api = RaWebApi::loopback_fixture_client().unwrap();
    let password = Zeroizing::new(b"fixture pass&word".to_vec());
    loopback_post_exchange(
        LOGIN_PATH,
        FORM,
        EXPECTED_FORM,
        login_status,
        login_body,
        |login| async move {
            let login = format!("{login}{LOGIN_PATH}");
            let Some(account) = profile_account else {
                return library
                    .obtain_tracked_retroarch(
                        &api,
                        Some(&login),
                        "http://127.0.0.1:9/unused",
                        KEY,
                        login_input(password),
                    )
                    .await;
            };
            let profile = profile_json(account);
            loopback_exchange(
                &format!("{PROFILE_PATH}?u=PlayerOne"),
                KEY,
                "200 OK",
                &format!("Content-Length: {}\r\n", profile.len()),
                &profile,
                |base| async move {
                    library
                        .obtain_tracked_retroarch(
                            &api,
                            Some(&login),
                            &format!("{base}{PROFILE_PATH}"),
                            KEY,
                            login_input(password),
                        )
                        .await
                },
            )
            .await
        },
    )
    .await
}

#[tokio::test]
async fn keeps_the_token_only_for_the_selected_account() {
    let scratch = tempfile::tempdir().unwrap();
    let library = selected_library(&scratch).await;

    let credential = set_up(&library, "200 OK", ACCEPTED, Some(ACCOUNT))
        .await
        .unwrap();

    assert_eq!(credential.account_ulid, ACCOUNT);
    // The server's User is kept, not the typed username.
    assert_eq!(credential.user, "PlayerOne");
    assert_eq!(credential.token.as_str(), "FixtureToken0001");
    assert!(!format!("{credential:?}").contains("FixtureToken"));
    let refreshed = library.ra_account_profile(ACCOUNT).await.unwrap().unwrap();
    assert_ne!(refreshed.fetched_at, "2026-01-01T00:00:00Z");
}

#[tokio::test]
async fn another_account_fails_closed_without_saving_its_profile() {
    let scratch = tempfile::tempdir().unwrap();
    let library = selected_library(&scratch).await;

    let error = set_up(&library, "200 OK", ACCEPTED, Some(ANOTHER_ACCOUNT))
        .await
        .unwrap_err();

    assert_eq!(error.code(), crate::ErrorCode::RaLoginAccountMismatch);
    assert!(
        library
            .ra_account_profile(ANOTHER_ACCOUNT)
            .await
            .unwrap()
            .is_none()
    );
    let selected = library.selected_ra_account().await.unwrap().unwrap();
    assert_eq!(selected.account_ulid, ACCOUNT);
    assert_eq!(selected.fetched_at, "2026-01-01T00:00:00Z");
}

#[tokio::test]
async fn changing_the_selected_account_during_setup_rejects_the_response() {
    use std::time::Duration;
    use tokio::{
        io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
        net::TcpListener,
    };

    let scratch = tempfile::tempdir().unwrap();
    let library = selected_library(&scratch).await;
    let other = LibraryLocation::Explicit(scratch.path().join("library.sqlite3"))
        .open()
        .await
        .unwrap();
    let mut profile = library.selected_ra_account().await.unwrap().unwrap();
    let original_capture = profile.fetched_at.clone();
    profile.account_ulid = ANOTHER_ACCOUNT.into();
    profile.display_name = "PlayerTwo".into();
    profile.source_url = format!("{PROFILE_URL}?u={ANOTHER_ACCOUNT}");
    other
        .publish_account_profile(&profile, original_capture.parse().unwrap())
        .await
        .unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}{PROFILE_PATH}", listener.local_addr().unwrap());
    let fixture = async {
        let (mut connection, _) = listener.accept().await.unwrap();
        let mut reader = BufReader::new(&mut connection);
        let mut line = String::new();
        reader.read_line(&mut line).await.unwrap();
        assert!(
            line == format!("GET {PROFILE_PATH}?u=PlayerOne&y={KEY} HTTP/1.1\r\n"),
            "Request did not send the expected profile lookup"
        );
        loop {
            line.clear();
            assert_ne!(reader.read_line(&mut line).await.unwrap(), 0);
            if line == "\r\n" {
                break;
            }
        }
        other
            .select_ra_account(Some(ANOTHER_ACCOUNT))
            .await
            .unwrap();
        let body = profile_json(ACCOUNT);
        let response = format!(
            "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        connection.write_all(response.as_bytes()).await.unwrap();
    };
    let api = RaWebApi::loopback_fixture_client().unwrap();
    let setup = loopback_post_exchange(
        LOGIN_PATH,
        FORM,
        EXPECTED_FORM,
        "200 OK",
        ACCEPTED,
        |base| {
            let login = format!("{base}{LOGIN_PATH}");
            let library = &library;
            let api = &api;
            let endpoint = &endpoint;
            async move {
                library
                    .obtain_tracked_retroarch(
                        api,
                        Some(&login),
                        endpoint,
                        KEY,
                        login_input(Zeroizing::new(b"fixture pass&word".to_vec())),
                    )
                    .await
            }
        },
    );
    let (result, ()) = tokio::time::timeout(Duration::from_secs(5), async {
        tokio::join!(setup, fixture)
    })
    .await
    .unwrap();

    assert_eq!(
        result.unwrap_err().code(),
        crate::ErrorCode::RaLoginAccountMismatch
    );
    let selected = library.selected_ra_account().await.unwrap().unwrap();
    assert_eq!(selected.account_ulid, ANOTHER_ACCOUNT);
    let unchanged = library.ra_account_profile(ACCOUNT).await.unwrap().unwrap();
    assert_eq!(unchanged.fetched_at, original_capture);
}

#[tokio::test]
async fn clearing_the_selected_account_blocks_credential_publication() {
    let scratch = tempfile::tempdir().unwrap();
    let location = LibraryLocation::Explicit(scratch.path().join("library.sqlite3"));
    let library = selected_library(&scratch).await;
    let store = RaCredentialStore::for_workspace(&location).unwrap();
    let credential = set_up(&library, "200 OK", ACCEPTED, Some(ACCOUNT))
        .await
        .unwrap();
    location
        .open()
        .await
        .unwrap()
        .select_ra_account(None)
        .await
        .unwrap();

    let result = library.publish_tracked_retroarch(&store, credential).await;

    assert_eq!(
        result.unwrap_err().code(),
        crate::ErrorCode::RaLoginAccountMismatch
    );
    assert!(library.selected_ra_account().await.unwrap().is_none());
}

#[tokio::test]
async fn credential_publication_blocks_selection_changes_but_allows_other_writes() {
    let scratch = tempfile::tempdir().unwrap();
    let library = selected_library(&scratch).await;
    let other = LibraryLocation::Explicit(scratch.path().join("library.sqlite3"))
        .open()
        .await
        .unwrap();
    let guard = try_claim_ra_account_selection(library.database_path()).unwrap();

    let error = other.select_ra_account(None).await.unwrap_err();
    assert_eq!(error.code(), crate::ErrorCode::RaAccountSelectionBusy);
    other
        .save_launch_mode(None, Some(crate::PlayMode::Casual))
        .await
        .unwrap();
    let selected = library.selected_ra_account().await.unwrap().unwrap();
    assert_eq!(selected.account_ulid, ACCOUNT);

    drop(guard);
    other.select_ra_account(None).await.unwrap();
    assert!(library.selected_ra_account().await.unwrap().is_none());
    let mode = library.launch_mode_preference(None).await.unwrap();
    assert_eq!(mode.workspace_default, Some(crate::PlayMode::Casual));
}

#[tokio::test]
async fn rejected_credentials_stop_before_the_account_check() {
    let scratch = tempfile::tempdir().unwrap();
    let library = selected_library(&scratch).await;
    let rejected = r#"{"Success":false,"Status":401,"Code":"invalid_credentials","Error":"Invalid user/password combination. Please try again."}"#;

    let error = set_up(&library, "401 Unauthorized", rejected, None)
        .await
        .unwrap_err();

    assert_eq!(error.code(), crate::ErrorCode::RaLoginRejected);
}

#[tokio::test]
async fn setup_needs_a_selected_account_before_signing_in() {
    let scratch = tempfile::tempdir().unwrap();
    let library = LibraryLocation::Explicit(scratch.path().join("library.sqlite3"))
        .open()
        .await
        .unwrap();
    let api = RaWebApi::loopback_fixture_client().unwrap();

    // The unused endpoints would fail the test if setup sent any request.
    let error = library
        .obtain_tracked_retroarch(
            &api,
            Some("http://127.0.0.1:9/unused"),
            "http://127.0.0.1:9/unused",
            KEY,
            login_input(Zeroizing::new(b"fixture".to_vec())),
        )
        .await
        .unwrap_err();

    assert_eq!(error.code(), crate::ErrorCode::InvalidRaAccountIdentifier);
}

#[tokio::test]
async fn stale_setup_profile_stops_before_sending_the_login() {
    let scratch = tempfile::tempdir().unwrap();
    let library = selected_library(&scratch).await;
    let api = RaWebApi::loopback_fixture_client().unwrap();
    let input = TrackedLoginInput {
        expected_account_ulid: ANOTHER_ACCOUNT,
        ..login_input(Zeroizing::new(b"fixture".to_vec()))
    };

    let error = library
        .obtain_tracked_retroarch(
            &api,
            Some("http://127.0.0.1:9/unused"),
            "http://127.0.0.1:9/unused",
            KEY,
            input,
        )
        .await
        .unwrap_err();

    assert_eq!(error.code(), crate::ErrorCode::RaLoginAccountMismatch);
    let selected = library.selected_ra_account().await.unwrap().unwrap();
    assert_eq!(selected.account_ulid, ACCOUNT);
    assert_eq!(selected.fetched_at, "2026-01-01T00:00:00Z");
}

#[tokio::test]
async fn other_failures_are_never_reported_as_rejected_credentials() {
    use crate::ErrorCode;
    let scratch = tempfile::tempdir().unwrap();
    let library = selected_library(&scratch).await;
    let unresolvable = ACCEPTED.replace(r#""User":"PlayerOne""#, r#""User":"A_B""#);
    for (status, body, expected) in [
        ("429 Too Many Requests", "", ErrorCode::RaWebApiRateLimited),
        (
            "503 Service Unavailable",
            "",
            ErrorCode::RaWebApiUnavailable,
        ),
        (
            "401 Unauthorized",
            "<html>Denied</html>",
            ErrorCode::RaWebApiInvalidResponse,
        ),
        (
            "200 OK",
            r#"{"Success":false}"#,
            ErrorCode::RaWebApiUnavailable,
        ),
        (
            "200 OK",
            unresolvable.as_str(),
            ErrorCode::InvalidRaAccountIdentifier,
        ),
    ] {
        let error = set_up(&library, status, body, None).await.unwrap_err();
        assert_eq!(error.code(), expected, "{status} {body}");
    }

    // A refused connection is a transport failure, not a rejection.
    let api = RaWebApi::loopback_fixture_client().unwrap();
    let error = library
        .obtain_tracked_retroarch(
            &api,
            Some("http://127.0.0.1:9/dorequest.php"),
            "http://127.0.0.1:9/unused",
            KEY,
            login_input(Zeroizing::new(b"fixture pass&word".to_vec())),
        )
        .await
        .unwrap_err();
    assert_eq!(error.code(), ErrorCode::RaWebApiUnavailable);
    let selected = library.selected_ra_account().await.unwrap().unwrap();
    assert_eq!(selected.fetched_at, "2026-01-01T00:00:00Z");
}

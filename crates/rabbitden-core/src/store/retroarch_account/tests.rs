use super::*;
use crate::ra_web_api::{loopback_exchange, loopback_login_exchange};

const SELECTED: &str = "00000000000000000000000ABC";
const OTHER: &str = "00000000000000000000000ABD";
const KEY: &str = "local-fixture-web-key";
const USERNAME: &str = "LoginAlias";
const PASSWORD: &[u8] = b"Fake & fixture";
const ENCODED: &[u8] = b"r=login2&u=LoginAlias&p=Fake+%26+fixture";
const SIGNED_IN: &str = r#"{"Success":true,"User":"DisplayAlias","Token":"SyntheticToken77"}"#;

#[cfg(all(windows, target_arch = "x86_64"))]
async fn login_then_lookup<T, F>(
    profile_ulid: &str,
    operation: impl FnOnce(String, String) -> F,
) -> T
where
    F: std::future::Future<Output = T>,
{
    login_then_lookup_as(profile_ulid, "DisplayAlias", "LoginAlias", operation).await
}

async fn login_then_lookup_as<T, F>(
    profile_ulid: &str,
    display_name: &str,
    login_name: &str,
    operation: impl FnOnce(String, String) -> F,
) -> T
where
    F: std::future::Future<Output = T>,
{
    let profile = serde_json::json!({
        "ULID": profile_ulid, "User": display_name, "TotalPoints": 12,
        "TotalSoftcorePoints": 4, "Untracked": 0, "UserPic": format!("/UserPic/{login_name}.png"),
    })
    .to_string();
    loopback_login_exchange(ENCODED, "200 OK", SIGNED_IN, |connect| async move {
        loopback_exchange(
            "/profile?u=DisplayAlias",
            KEY,
            "200 OK",
            &format!("Content-Length: {}\r\n", profile.len()),
            &profile,
            |read| {
                operation(
                    format!("{connect}/dorequest.php"),
                    format!("{read}/profile"),
                )
            },
        )
        .await
    })
    .await
}

#[tokio::test]
async fn binds_only_the_profile_resolved_from_the_login_response() {
    let api = RaWebApi::loopback_fixture_client().unwrap();
    for (resolved, display, login) in [
        (OTHER, "DisplayAlias", "LoginAlias"),
        (SELECTED, "AnotherDisplay", "DisplayAlias"),
        (SELECTED, "DisplayAlias", "LoginAlias"),
    ] {
        let body = encode_retroarch_login(USERNAME, PASSWORD).unwrap();
        let result = login_then_lookup_as(resolved, display, login, |connect, profile| {
            let api = &api;
            async move { verified_binding(api, body, KEY, SELECTED, &connect, &profile).await }
        })
        .await;
        if resolved == OTHER || display != "DisplayAlias" {
            assert!(matches!(result, Err(Error::InvalidCredentialInput(_))));
        } else {
            let saved = result.unwrap();
            let account: StoredAccount<'_> = serde_json::from_slice(&saved).unwrap();
            assert_eq!(account.account_ulid, SELECTED);
            assert_eq!(account.display_name, "DisplayAlias");
            assert!(account.token == "SyntheticToken77");
            assert!(
                !saved
                    .windows(PASSWORD.len())
                    .any(|window| window == PASSWORD)
            );
        }
    }
}

#[tokio::test]
async fn rejected_login_stops_before_profile_lookup_and_omits_remote_error_text() {
    let api = RaWebApi::loopback_fixture_client().unwrap();
    let body = encode_retroarch_login(USERNAME, PASSWORD).unwrap();
    let result = loopback_login_exchange(
        ENCODED,
        "401 Unauthorized",
        r#"{"Success":false,"Error":"Synthetic provider diagnostic"}"#,
        |endpoint| async move {
            verified_binding(
                &api,
                body,
                KEY,
                SELECTED,
                &format!("{endpoint}/dorequest.php"),
                "http://127.0.0.1:0/profile",
            )
            .await
        },
    )
    .await;
    assert!(matches!(
        result,
        Err(Error::RaWebApi(RaWebApiFailure::AccessDenied))
    ));
    assert!(
        !result
            .unwrap_err()
            .to_string()
            .contains("Synthetic provider diagnostic")
    );
}

#[cfg(all(windows, target_arch = "x86_64"))]
#[tokio::test]
async fn windows_binding_preserves_the_saved_pair_on_mismatch_and_removes_only_its_slot() {
    let scratch = tempfile::tempdir().unwrap();
    let database = scratch.path().join("library.sqlite3");
    let location = LibraryLocation::Explicit(database.clone());
    let store = RaCredentialStore::for_workspace(&location).unwrap();
    let run = tokio::spawn(async move {
        let location = LibraryLocation::Explicit(database);
        let library = location.open().await.unwrap();
        sqlx::query(
            "INSERT INTO ra_account_profiles VALUES (?, 'SelectedAlias', 0, 0, 0, ?, ?, ?)",
        )
        .bind(SELECTED)
        .bind(format!("{PROFILE_URL}?u={SELECTED}"))
        .bind("2026-12-07T00:00:00Z")
        .bind("a".repeat(64))
        .execute(&library.pool)
        .await
        .unwrap();
        library.select_ra_account(Some(SELECTED)).await.unwrap();
        let store = RaCredentialStore::for_workspace(&location).unwrap();
        store
            .store_web_api_key(Zeroizing::new(KEY.as_bytes().to_vec()))
            .await
            .unwrap();
        let api = RaWebApi::loopback_fixture_client().unwrap();
        let run_setup = |resolved| {
            login_then_lookup(resolved, |connect, profile| {
                let location = &location;
                let api = &api;
                async move {
                    location
                        .setup_retroarch_account_at(
                            api,
                            USERNAME,
                            Zeroizing::new(PASSWORD.to_vec()),
                            (&connect, &profile),
                        )
                        .await
                }
            })
        };
        assert_eq!(
            run_setup(SELECTED).await.unwrap(),
            RetroArchAccountStatus::SavedForSelectedAccount
        );
        let binding = store.load_retroarch_account().await.unwrap().unwrap();
        assert!(run_setup(OTHER).await.is_err());
        assert!(
            store
                .load_retroarch_account()
                .await
                .unwrap()
                .unwrap()
                .as_slice()
                == binding.as_slice()
        );
        assert!(library.ra_account_profile(OTHER).await.unwrap().is_none());
        assert_eq!(
            library
                .selected_ra_account()
                .await
                .unwrap()
                .unwrap()
                .display_name,
            "SelectedAlias"
        );
        library.select_ra_account(None).await.unwrap();
        assert_eq!(
            location.retroarch_account_status().await.unwrap(),
            RetroArchAccountStatus::SavedForAnotherAccount
        );
        assert_eq!(
            location.remove_retroarch_account().await.unwrap(),
            RetroArchAccountStatus::Absent
        );
        assert_eq!(
            location.retroarch_account_status().await.unwrap(),
            RetroArchAccountStatus::Absent
        );
        assert!(store.load_web_api_key().await.unwrap().as_slice() == KEY.as_bytes());
    })
    .await;
    let cleanup_pair = location.remove_retroarch_account().await;
    let cleanup_key = store.remove_web_api_key().await;
    run.unwrap();
    cleanup_pair.unwrap();
    cleanup_key.unwrap();
}

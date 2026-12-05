#![allow(
    clippy::panic,
    clippy::unwrap_used,
    reason = "fixture failures must fail the test"
)]

use super::*;
use crate::ra_web_api::loopback_exchange;
use serde_json::json;

#[tokio::test]
async fn refresh_rematches_a_saved_hash_and_preserves_rows_on_invalid_pages() {
    let temp = tempfile::tempdir().unwrap();
    let directory = temp.path().join("games");
    tokio::fs::create_dir(&directory).await.unwrap();
    let mut image = vec![0; 16 + 16_384];
    image[..4].copy_from_slice(b"NES\x1a");
    image[4] = 1;
    tokio::fs::write(directory.join("synthetic.nes"), &image)
        .await
        .unwrap();
    let library = LibraryLocation::Explicit(temp.path().join("library.sqlite3"))
        .open()
        .await
        .unwrap();
    library.scan(&directory).await.unwrap();
    let snapshot = library.snapshot().await.unwrap();
    let copy_id = &snapshot.entries[0].id;
    let page = GameIndexPage {
        system_id: 7,
        offset: 4,
        count: 2,
    };
    let observation = library
        .identify_ra_copy(copy_id, page.system_id)
        .await
        .unwrap()
        .identity
        .unwrap()
        .observation
        .unwrap();
    tokio::fs::rename(&directory, temp.path().join("offline"))
        .await
        .unwrap();
    let lookup = || library.ra_game_ownership(copy_id, page.system_id);
    assert!(matches!(
        lookup().await.unwrap().ownership,
        RaOwnerState::Unknown
    ));

    let row = |id, system, title, hashes: &[&str]| {
        json!({
            "ID": id, "ConsoleID": system, "Title": title, "NumAchievements": 1,
            "DateModified": null, "ImageIcon": null, "Hashes": hashes
        })
    };
    let key = "synthetic-game-index-fixture-key";
    let path = "/API/API_GetGameList.php?i=7&h=1&o=4&c=2";
    let client = RaWebApi::loopback_fixture_client().unwrap();
    let fetch = |base| {
        let library = &library;
        let client = &client;
        async move {
            library
                .request_game_index(page, client, &format!("{base}{path}"), key)
                .await
        }
    };
    let matched = row(101, 7, "Synthetic indexed game", &[&observation.ra_hash]);
    let response = json!([matched]).to_string();
    let result = loopback_exchange(path, key, "200 OK", "", &response, fetch)
        .await
        .unwrap();
    assert_eq!(result.source_kind, RaCatalogSourceKind::WebApi);
    assert_eq!(result.source_url, page.source_url());
    assert_eq!(result.updated_games, 1);
    let owned = lookup().await.unwrap();
    let RaOwnerState::Matched { game } = owned.ownership else {
        panic!("Expected the same saved hash to match a refreshed index row");
    };
    assert_eq!(game.game_id, 101);
    assert_eq!(game.source_kind, RaCatalogSourceKind::WebApi);
    assert_eq!(game.capture_sha256, result.capture_sha256);
    let indexed = library.ra_indexed_game(101).await.unwrap().unwrap();
    assert_eq!(indexed.title, game.title);
    assert_eq!(indexed.capture_sha256, game.capture_sha256);
    assert!(library.ra_indexed_game(102).await.unwrap().is_none());
    assert_eq!(
        owned.identity.observation.unwrap().observed_at,
        observation.observed_at
    );

    let replacement = row(101, 7, "Changed ownership", &[]);
    for invalid in [
        json!([replacement, row(102, 4, "Wrong system", &[])]),
        json!([replacement, row(102, 7, key, &[])]),
        json!([
            replacement,
            row(102, 7, "Second", &[]),
            row(103, 7, "Oversized page", &[])
        ]),
    ] {
        let rejected = loopback_exchange(path, key, "200 OK", "", &invalid.to_string(), fetch)
            .await
            .unwrap_err();
        assert!(matches!(
            rejected,
            Error::RaWebApi(RaWebApiFailure::InvalidResponse)
        ));
    }
    let unchanged = lookup().await.unwrap();
    let RaOwnerState::Matched { game } = unchanged.ownership else {
        panic!("An invalid page must leave the previous owning game available");
    };
    assert_eq!(game.capture_sha256, result.capture_sha256);
    let empty = loopback_exchange(path, key, "200 OK", "", "[]", fetch)
        .await
        .unwrap();
    assert_eq!(empty.updated_games, 0);
    assert!(matches!(
        lookup().await.unwrap().ownership,
        RaOwnerState::Matched { .. }
    ));
    let removed = loopback_exchange(
        path,
        key,
        "200 OK",
        "",
        &json!([replacement]).to_string(),
        fetch,
    )
    .await
    .unwrap();
    assert_eq!(removed.updated_games, 1);
    assert!(matches!(
        lookup().await.unwrap().ownership,
        RaOwnerState::Unknown
    ));
    assert_eq!(
        library.ra_indexed_game(101).await.unwrap().unwrap().title,
        "Changed ownership"
    );

    let other_system = GameIndexPage {
        system_id: 4,
        ..page
    };
    let other_path = "/API/API_GetGameList.php?i=4&h=1&o=4&c=2";
    let other_response = json!([row(101, 4, "Conflicting indexed game", &[])]).to_string();
    loopback_exchange(other_path, key, "200 OK", "", &other_response, |base| {
        let library = &library;
        let client = &client;
        async move {
            library
                .request_game_index(other_system, client, &format!("{base}{other_path}"), key)
                .await
        }
    })
    .await
    .unwrap();
    assert!(matches!(
        library.ra_indexed_game(101).await.unwrap_err(),
        Error::InvalidStoredValue(_)
    ));
}

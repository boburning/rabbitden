#![allow(
    clippy::panic,
    clippy::unwrap_used,
    reason = "fixture failures must fail the test"
)]

use super::*;
use crate::ra_web_api::loopback_exchange;
use serde_json::json;
use std::io::{Cursor, Write};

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
    let indexed = library.ra_saved_game(101).await.unwrap().unwrap();
    assert_eq!(indexed.title, game.title);
    assert_eq!(indexed.capture_sha256, game.capture_sha256);
    assert!(matches!(
        indexed.source,
        RaSavedGameSource::GameIndex {
            capture_kind: RaCatalogSourceKind::WebApi,
            published_achievements: 1
        }
    ));
    assert!(library.ra_saved_game(102).await.unwrap().is_none());
    assert_eq!(
        owned.identity.observation.unwrap().observed_at,
        observation.observed_at
    );

    // A public listing can remain valid after the indexed game that owned it
    // changes. Neither the listing ID nor the saved fingerprint proves the owner.
    let listing = temp.path().join("listing.json");
    tokio::fs::write(
        &listing,
        json!({
            "formatVersion": 1, "systemId": 7, "pageGameId": 107,
            "sourceUrl": "https://retroachievements.org/game/107/hashes",
            "title": "Synthetic public listing", "listedHashCount": 1,
            "capturedAt": jiff::Timestamp::now().to_string(),
            "hashes": [{"md5": observation.ra_hash, "labels": []}]
        })
        .to_string(),
    )
    .await
    .unwrap();
    library.import_ra_capture(&listing).await.unwrap();
    let targets = || {
        library.game_retroarch_play_targets(
            101,
            &[crate::RetroArchSystem::NesFamicom],
            false,
            false,
            false,
        )
    };
    let ready = targets().await.unwrap();
    assert_eq!(ready.len(), 1);
    assert_eq!(&ready[0].copy_id, copy_id);
    assert_eq!(ready[0].source_sha256, observation.file_sha256);
    assert_eq!(ready[0].page_game_id, 107);
    assert_eq!(ready[0].ra_hash, observation.ra_hash);
    assert!(
        library
            .game_retroarch_play_targets(101, &[crate::RetroArchSystem::GameBoy], true, false, true)
            .await
            .unwrap()
            .is_empty()
    );
    let scope = crate::RetroArchPlayScope {
        copy_id: copy_id.clone(),
        source_sha256: observation.file_sha256.clone(),
        page_game_id: 107,
    };
    let order = library.reserve_retroarch_play_order().await.unwrap();
    let launch = || {
        library.guard_retroarch_launch(
            order,
            &scope,
            &observation.ra_hash,
            None,
            Some((
                crate::RetroArchSystem::NesFamicom.system_id(),
                crate::store::save_snapshots::LaunchOwner::Current(Some(101)),
            )),
        )
    };
    launch().await.unwrap().rollback().await.unwrap();

    tokio::fs::rename(temp.path().join("offline"), &directory)
        .await
        .unwrap();
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    archive
        .start_file("stored.nes", zip::write::SimpleFileOptions::default())
        .unwrap();
    archive.write_all(&image).unwrap();
    let archive = archive.finish().unwrap().into_inner();
    tokio::fs::write(directory.join("wrapped.nes"), archive)
        .await
        .unwrap();
    library.scan(&directory).await.unwrap();
    let wrapped_id = library
        .snapshot()
        .await
        .unwrap()
        .entries
        .into_iter()
        .find(|entry| entry.file_name == "wrapped.nes")
        .unwrap()
        .id;
    let wrapped = library
        .identify_ra_copy(&wrapped_id, page.system_id)
        .await
        .unwrap();
    assert_eq!(
        wrapped.identity.unwrap().observation.unwrap().ra_hash,
        observation.ra_hash
    );
    let ready = targets().await.unwrap();
    assert_eq!(ready.len(), 1);
    assert_eq!(&ready[0].copy_id, copy_id);

    let alternate = directory.join("alternate.NES");
    tokio::fs::write(&alternate, &image).await.unwrap();
    library.scan(&directory).await.unwrap();
    assert_eq!(targets().await.unwrap().len(), 1);
    let alternate_id = library
        .snapshot()
        .await
        .unwrap()
        .entries
        .into_iter()
        .find(|entry| entry.file_name == "alternate.NES")
        .unwrap()
        .id;
    library
        .identify_ra_copy(&alternate_id, page.system_id)
        .await
        .unwrap();
    assert_eq!(targets().await.unwrap().len(), 2);
    image[16] = 1;
    tokio::fs::write(&alternate, &image).await.unwrap();
    library.scan(&directory).await.unwrap();
    assert_eq!(targets().await.unwrap().len(), 1);

    let second_listing = |hash: &str, time| {
        json!({
            "formatVersion": 1, "systemId": 7, "pageGameId": 108,
            "sourceUrl": "https://retroachievements.org/game/108/hashes",
            "title": "Another synthetic public listing", "listedHashCount": 1,
            "capturedAt": time,
            "hashes": [{"md5": hash, "labels": []}]
        })
        .to_string()
    };
    tokio::fs::write(
        &listing,
        second_listing(&observation.ra_hash, "2026-11-20T00:00:00Z"),
    )
    .await
    .unwrap();
    library.import_ra_capture(&listing).await.unwrap();
    assert!(targets().await.unwrap().is_empty());
    tokio::fs::write(
        &listing,
        second_listing("a12b34c56789abcdeffedcba98765432", "2026-11-21T00:00:00Z"),
    )
    .await
    .unwrap();
    library.import_ra_capture(&listing).await.unwrap();
    assert_eq!(targets().await.unwrap().len(), 1);

    let duplicate_owner =
        |hashes: &[&str]| json!([row(102, 7, "Second owner", hashes)]).to_string();
    loopback_exchange(
        path,
        key,
        "200 OK",
        "",
        &duplicate_owner(&[&observation.ra_hash]),
        fetch,
    )
    .await
    .unwrap();
    assert!(targets().await.unwrap().is_empty());
    loopback_exchange(path, key, "200 OK", "", &duplicate_owner(&[]), fetch)
        .await
        .unwrap();
    assert_eq!(targets().await.unwrap().len(), 1);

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
    let no_owner = lookup().await.unwrap();
    assert!(matches!(no_owner.ownership, RaOwnerState::Unknown));
    assert!(matches!(
        no_owner.identity.state,
        crate::RaIdentityState::ListedCompatible { listing } if listing.page_game_id == 107
    ));
    assert!(matches!(launch().await, Err(Error::LibraryChanged)));
    assert!(targets().await.unwrap().is_empty());
    assert_eq!(
        library.ra_saved_game(101).await.unwrap().unwrap().title,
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
        library.ra_saved_game(101).await.unwrap_err(),
        Error::InvalidStoredValue(_)
    ));
}

#[cfg(feature = "ra-public-html")]
#[tokio::test]
async fn keeps_the_public_game_identity_after_removal_and_undo() {
    let temp = tempfile::tempdir().unwrap();
    let library = LibraryLocation::Explicit(temp.path().join("library.sqlite3"))
        .open()
        .await
        .unwrap();
    let page = temp.path().join("game.html");
    let data = json!({
        "component": "game/[game]", "url": "/game/81",
        "props": {
            "game": { "id": 81, "title": "Synthetic game page", "system": {"id": 4, "name": "Game Boy"},
                      "achievementsPublished": 0, "releases": [] },
            "backingGame": {"id": 81}, "initialView": "achievements",
            "isViewingPublishedAchievements": true, "selectableGameAchievementSets": []
        }
    });
    tokio::fs::write(&page, format!(r#"<html><head><link rel="canonical" href="https://retroachievements.org/game/81"></head>
        <body><script data-page="app" type="application/json">{data}</script></body></html>"#)).await.unwrap();

    let saved = library
        .save_ra_library_game(81, &page, "2026-01-01T00:00:00Z")
        .await
        .unwrap();
    let opened = library.ra_saved_game(81).await.unwrap().unwrap();
    assert_eq!(opened.title, saved.title);
    assert_eq!(opened.capture_sha256, saved.page_sha256);
    assert!(matches!(opened.source, RaSavedGameSource::SavedLibraryPage));

    assert!(library.ra_home_game_choice().await.unwrap().is_none());
    let choice = library
        .set_ra_home_game_choice(Some(81))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(choice.game_id, saved.game_id);
    assert!(matches!(
        library.set_ra_home_game_choice(Some(82)).await.unwrap_err(),
        Error::InvalidLibraryPage(_)
    ));
    let reopened = LibraryLocation::Explicit(temp.path().join("library.sqlite3"))
        .open()
        .await
        .unwrap();
    assert_eq!(
        reopened
            .ra_home_game_choice()
            .await
            .unwrap()
            .unwrap()
            .game_id,
        81
    );
    assert!(
        library
            .remove_reviewed_ra_library_game(81, "older selection")
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        reopened
            .ra_home_game_choice()
            .await
            .unwrap()
            .unwrap()
            .game_id,
        81
    );

    let removal = library.remove_ra_library_game(81).await.unwrap().unwrap();
    assert!(reopened.ra_home_game_choice().await.unwrap().is_none());
    assert!(matches!(
        library.set_ra_home_game_choice(Some(81)).await.unwrap_err(),
        Error::InvalidLibraryPage(_)
    ));
    assert!(!removal.in_library);
    let after_removal = library.ra_saved_game(81).await.unwrap().unwrap();
    assert_eq!(after_removal.game_id, opened.game_id);
    assert_eq!(after_removal.capture_sha256, opened.capture_sha256);
    assert!(matches!(
        after_removal.source,
        RaSavedGameSource::SavedLibraryPage
    ));

    let removal_id = removal.removal_id.unwrap();
    library
        .undo_ra_library_game_removal(81, &removal_id)
        .await
        .unwrap();
    assert!(reopened.ra_home_game_choice().await.unwrap().is_none());
    library.set_ra_home_game_choice(Some(81)).await.unwrap();
    assert!(
        library
            .set_ra_home_game_choice(None)
            .await
            .unwrap()
            .is_none()
    );
    assert!(reopened.ra_home_game_choice().await.unwrap().is_none());
    let restored = library.ra_saved_game(81).await.unwrap().unwrap();
    assert_eq!(restored.capture_sha256, opened.capture_sha256);
    assert!(
        library
            .ra_library_game_membership(81)
            .await
            .unwrap()
            .unwrap()
            .in_library
    );
}

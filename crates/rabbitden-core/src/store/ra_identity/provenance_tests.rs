use super::*;
use crate::{RaOwnerState, schema::MIGRATIONS, storage::DocumentTree};
use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};
use std::fs;

#[tokio::test]
async fn upgrade_keeps_old_desktop_and_provider_evidence_but_requires_a_new_check() {
    let temp = tempfile::tempdir().unwrap();
    let database = temp.path().join("library.sqlite3");
    let mut old = SqliteConnection::connect_with(
        &SqliteConnectOptions::new()
            .filename(&database)
            .create_if_missing(true),
    )
    .await
    .unwrap();
    MIGRATIONS.run_to(26, &mut old).await.unwrap();
    let tree = DocumentTree::new("example.documents", &[0x31]).unwrap();
    let locator = serde_json::to_string(&tree).unwrap();
    let sha256 = "1".repeat(64);
    let ra_hash = "2".repeat(32);
    let provider_copy = "3".repeat(32);
    sqlx::query("INSERT INTO library_roots (id, locator, added_at, storage_kind) VALUES ('desktop', ?, '2026-12-03T00:00:00Z', 'desktop_directory'), ('provider', ?, '2026-12-03T00:00:00Z', 'android_document_tree')")
        .bind(temp.path().to_str().unwrap()).bind(&locator).execute(&mut old).await.unwrap();
    sqlx::query("INSERT INTO library_entries (id, root_id, path, relative_path, file_name, size_bytes, sha256, availability, first_seen_at, scanned_at, seen_in_scan) VALUES ('copy', 'desktop', ?, 'fixture.nes', 'fixture.nes', 16400, ?, 'present', '2026-12-03T00:00:00Z', '2026-12-03T00:00:00Z', 'fixture')")
        .bind(temp.path().join("fixture.nes").to_str().unwrap()).bind(&sha256).execute(&mut old).await.unwrap();
    sqlx::query("INSERT INTO provider_document_observations (root_id, document_id, copy_id, size_bytes, sha256, observed_at) VALUES ('provider', ?, ?, 16400, ?, '2026-12-03T00:00:00Z')")
        .bind(vec![0x61u8, 0]).bind(&provider_copy).bind(&sha256).execute(&mut old).await.unwrap();
    for (query, copy) in [
        (
            "INSERT INTO ra_copy_hash_observations (copy_id, system_id, file_sha256, ra_hash, engine_version, observed_at) VALUES (?, 7, ?, ?, ?, '2026-12-03T00:00:00Z')",
            "copy",
        ),
        (
            "INSERT INTO ra_provider_hash_observations (copy_id, system_id, file_sha256, ra_hash, engine_version, observed_at) VALUES (?, 7, ?, ?, ?, '2026-12-03T00:00:00Z')",
            provider_copy.as_str(),
        ),
    ] {
        sqlx::query(query)
            .bind(copy)
            .bind(&sha256)
            .bind(&ra_hash)
            .bind(VERSION)
            .execute(&mut old)
            .await
            .unwrap();
    }
    old.close().await.unwrap();

    let library = Library::open(&database).await.unwrap();
    let desktop = library
        .ra_game_ownership("copy", NES_SYSTEM_ID)
        .await
        .unwrap();
    assert!(matches!(desktop.ownership, RaOwnerState::HashUnavailable));
    let provider = library
        .android_ra_identity("provider", &[0x61], NES_SYSTEM_ID)
        .await
        .unwrap()
        .unwrap();
    for identity in [desktop.identity, provider] {
        assert!(matches!(identity.state, RaIdentityState::ReaderChanged));
        let saved = identity.observation.unwrap();
        assert_eq!(saved.ra_hash, ra_hash);
        assert_eq!(saved.file_sha256, sha256);
        assert_eq!(saved.engine_version, VERSION);
        assert!(saved.reader_version.is_empty());
        assert!(saved.validator_version.is_empty());
        assert_eq!(saved.observed_at, "2026-12-03T00:00:00Z");
    }
}

#[tokio::test]
async fn changed_rules_stay_stale_until_a_successful_budgeted_recheck() {
    let temp = tempfile::tempdir().unwrap();
    let originals = temp.path().join("originals");
    fs::create_dir(&originals).unwrap();
    let mut image = vec![0; 16 + 16_384];
    image[..4].copy_from_slice(b"NES\x1a");
    image[4] = 1;
    let source = originals.join("fixture.nes");
    fs::write(&source, &image).unwrap();
    let library = Library::open(temp.path().join("workspace/library.sqlite3"))
        .await
        .unwrap();
    library.scan(&originals).await.unwrap();
    let copy = library.snapshot().await.unwrap().entries.remove(0).id;
    let before = library.library_overview().await.unwrap().revision;
    let checked = library
        .identify_ra_copy(&copy, NES_SYSTEM_ID)
        .await
        .unwrap();
    let observation = checked.identity.unwrap().observation.unwrap();
    assert_eq!(observation.reader_version, READER_VERSION);
    assert_eq!(observation.validator_version, VALIDATOR_REVISION);
    assert_eq!(
        library.library_overview().await.unwrap().revision,
        (before.parse::<u64>().unwrap() + 1).to_string()
    );

    for update in [
        "UPDATE ra_copy_hash_observations SET reader_version = 'old' WHERE copy_id = ?",
        "UPDATE ra_copy_hash_observations SET validator_version = 'old' WHERE copy_id = ?",
    ] {
        sqlx::query(update)
            .bind(&copy)
            .execute(&library.pool)
            .await
            .unwrap();
        let stale = library
            .ra_game_ownership(&copy, NES_SYSTEM_ID)
            .await
            .unwrap();
        assert!(matches!(
            stale.identity.state,
            RaIdentityState::ReaderChanged
        ));
        assert!(matches!(stale.ownership, RaOwnerState::HashUnavailable));
        let limited = library.clone().with_ra_read_limit_overrides(
            ArchiveReadLimits {
                decoded_bytes: 1024,
                ..ArchiveReadLimits::default()
            }
            .into(),
        );
        let failed = limited
            .identify_ra_copy(&copy, NES_SYSTEM_ID)
            .await
            .unwrap();
        assert!(matches!(
            failed.probe.result,
            RaHashStatus::ArchiveRejected {
                reason: ArchiveReadError::ResourceLimit {
                    resource: ArchiveResource::DecodedBytes,
                    limit: 1024
                }
            }
        ));
        assert!(failed.identity.is_none());
        let still_stale = library.ra_identity(&copy, NES_SYSTEM_ID).await.unwrap();
        assert!(matches!(still_stale.state, RaIdentityState::ReaderChanged));
        assert_eq!(
            still_stale.observation.unwrap().ra_hash,
            observation.ra_hash
        );
        let fresh = library
            .identify_ra_copy(&copy, NES_SYSTEM_ID)
            .await
            .unwrap()
            .identity
            .unwrap();
        assert!(matches!(fresh.state, RaIdentityState::Unknown));
    }
    assert_eq!(fs::read(source).unwrap(), image);
}

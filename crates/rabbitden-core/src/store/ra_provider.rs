use super::{
    provider_document_key,
    ra_identity::{
        ArchiveReadError, ArchiveReadLimits, ArchiveResource, CartridgeSystem,
        hash_verified_cartridge, match_ra_observation, probe, supports_cartridge_system, unmatched,
    },
};
use crate::{
    Error, Library, RaHashStatus, RaIdentification, RaIdentity, RaObservation, Result, jobs,
};
use sha2::{Digest, Sha256};
use sqlx::SqliteConnection;
use std::io::Read;

mod nes;
mod preparation;
pub use nes::{AndroidNesCheck, PreparedAndroidNesCheck};
pub use preparation::{AndroidPreparedCartridge, AndroidRaPreparation, PreparedAndroidRaOutput};

struct ProviderProbeSource {
    copy_id: String,
    locator: String,
    size_bytes: i64,
    sha256: String,
}

impl ProviderProbeSource {
    fn matches(&self, current: &Self) -> bool {
        self.copy_id == current.copy_id
            && self.locator == current.locator
            && self.size_bytes == current.size_bytes
            && self.sha256 == current.sha256
    }
}

/// A bounded document read awaiting the platform's final provider check.
/// The prepared result belongs to the library that observed the document.
pub struct PreparedAndroidRaCheck<'library> {
    library: &'library Library,
    root_id: String,
    key: Vec<u8>,
    system_id: u32,
    source: ProviderProbeSource,
    result: RaHashStatus,
}

impl Library {
    /// Verify a freshly opened Android document against a saved provider observation.
    /// The platform owns the retained grant and must check the provider for an error
    /// after reading and before calling `complete`. The core never reopens a URI.
    pub async fn prepare_android_ra_check(
        &self,
        root_id: &str,
        document_id: &[u16],
        system_id: u32,
        reader: impl Read + Send + 'static,
    ) -> Result<Option<PreparedAndroidRaCheck<'_>>> {
        let key = provider_document_key(document_id)?;
        let mut read = self.pool.acquire().await?;
        let source = provider_probe_source(&mut read, root_id, &key).await?;
        drop(read);
        let Some(source) = source else {
            return Ok(None);
        };
        let limits = self.ra_read_limits.resolve(ArchiveReadLimits::default());
        let (source, result) = if let Some(cartridge) = CartridgeSystem::for_system(system_id) {
            tokio::task::spawn_blocking(move || {
                let result = analyze_provider_cartridge(reader, &source, cartridge, limits)?;
                Ok::<_, Error>((source, result))
            })
            .await??
        } else {
            (source, RaHashStatus::UnsupportedSystem)
        };
        Ok(Some(PreparedAndroidRaCheck {
            library: self,
            root_id: root_id.into(),
            key,
            system_id,
            source,
            result,
        }))
    }

    /// Interpret the saved provider hash against the current workspace catalog.
    /// This reads stored observations and does not require a live document grant.
    pub async fn android_ra_identity(
        &self,
        root_id: &str,
        document_id: &[u16],
        system_id: u32,
    ) -> Result<Option<RaIdentity>> {
        let key = provider_document_key(document_id)?;
        let mut read = self.pool.begin().await?;
        let Some(source) = provider_probe_source(&mut read, root_id, &key).await? else {
            return Ok(None);
        };
        let identity = interpret_provider(&mut read, &source, system_id).await?;
        read.commit().await?;
        Ok(Some(identity))
    }
}

impl PreparedAndroidRaCheck<'_> {
    /// Publish a provider check only after the platform confirms its descriptor had no error.
    pub async fn complete(self) -> Result<RaIdentification> {
        let Self {
            library,
            root_id,
            key,
            system_id,
            source,
            result,
        } = self;
        let copy_id = &source.copy_id;
        let mut transaction = if matches!(result, RaHashStatus::Computed { .. }) {
            library.pool.begin_with("BEGIN IMMEDIATE").await?
        } else {
            library.pool.begin().await?
        };
        let current = provider_probe_source(&mut transaction, &root_id, &key).await?;
        if !current.is_some_and(|current| source.matches(&current)) {
            return Ok(unmatched(copy_id, system_id, RaHashStatus::CopyChanged));
        }
        if !publish_provider_hash(&mut transaction, copy_id, system_id, &result).await? {
            return Ok(unmatched(copy_id, system_id, result));
        }
        let identity = interpret_provider(&mut transaction, &source, system_id).await?;
        transaction.commit().await?;
        Ok(RaIdentification {
            probe: probe(copy_id, system_id, result),
            identity: Some(identity),
        })
    }
}

async fn publish_provider_hash(
    connection: &mut SqliteConnection,
    copy_id: &str,
    system_id: u32,
    result: &RaHashStatus,
) -> Result<bool> {
    let RaHashStatus::Computed {
        ra_hash,
        file_sha256,
        engine_version,
        reader_version,
        validator_version,
    } = result
    else {
        return Ok(false);
    };
    let system = i64::from(system_id);
    let observed_at = jobs::now();
    sqlx::query!(
        "INSERT INTO ra_provider_hash_observations
             (copy_id, system_id, file_sha256, ra_hash, engine_version, reader_version, validator_version, observed_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (copy_id, system_id) DO UPDATE SET
               file_sha256 = excluded.file_sha256, ra_hash = excluded.ra_hash,
               engine_version = excluded.engine_version,
               reader_version = excluded.reader_version, validator_version = excluded.validator_version,
               observed_at = excluded.observed_at",
        copy_id,
        system,
        file_sha256,
        ra_hash,
        engine_version,
        reader_version,
        validator_version,
        observed_at,
    )
    .execute(&mut *connection)
    .await?;
    crate::inventory::advance_revision(connection).await?;
    Ok(true)
}

async fn provider_probe_source(
    read: &mut SqliteConnection,
    root_id: &str,
    key: &[u8],
) -> Result<Option<ProviderProbeSource>> {
    Ok(sqlx::query_as!(
        ProviderProbeSource,
        "SELECT p.copy_id, r.locator, p.size_bytes, p.sha256
         FROM provider_document_observations p JOIN library_roots r ON r.id = p.root_id
         WHERE p.root_id = ? AND p.document_id = ? AND r.storage_kind = 'android_document_tree'",
        root_id,
        key,
    )
    .fetch_optional(read)
    .await?)
}

async fn interpret_provider(
    read: &mut SqliteConnection,
    source: &ProviderProbeSource,
    system_id: u32,
) -> Result<RaIdentity> {
    let system = i64::from(system_id);
    let observation = sqlx::query_as!(
        RaObservation,
        r#"SELECT ra_hash, file_sha256, engine_version, reader_version, validator_version,
                  observed_at, 0 AS "raw_input!: bool"
           FROM ra_provider_hash_observations WHERE copy_id = ? AND system_id = ?"#,
        source.copy_id,
        system,
    )
    .fetch_optional(&mut *read)
    .await?;
    let state = if supports_cartridge_system(system_id) {
        match_ra_observation(read, system_id, &source.sha256, observation.as_ref()).await?
    } else {
        crate::RaIdentityState::UnsupportedSystem
    };
    Ok(RaIdentity {
        copy_id: source.copy_id.clone(),
        system_id,
        observation,
        state,
    })
}

fn analyze_provider_cartridge(
    reader: impl Read,
    source: &ProviderProbeSource,
    cartridge: CartridgeSystem,
    limits: ArchiveReadLimits,
) -> Result<RaHashStatus> {
    Ok(match read_provider_cartridge(reader, source, limits)? {
        Ok(bytes) => hash_verified_cartridge(cartridge, &bytes, &source.sha256, limits, false),
        Err(reason) => reason,
    })
}

fn read_provider_cartridge(
    reader: impl Read,
    source: &ProviderProbeSource,
    limits: ArchiveReadLimits,
) -> Result<std::result::Result<Vec<u8>, RaHashStatus>> {
    let size = u64::try_from(source.size_bytes)
        .map_err(|_| Error::InvalidStoredValue("Invalid provider copy size".into()))?;
    let source_limit = limits.source_bytes.min(isize::MAX as u64 - 1);
    if size > source_limit {
        return Ok(Err(RaHashStatus::ArchiveRejected {
            reason: ArchiveReadError::ResourceLimit {
                resource: ArchiveResource::SourceBytes,
                limit: source_limit,
            },
        }));
    }
    let mut bytes = Vec::with_capacity(size as usize + 1);
    reader
        .take(size + 1)
        .read_to_end(&mut bytes)
        .map_err(Error::ProviderRead)?;
    if bytes.len() as u64 != size || hex::encode(Sha256::digest(&bytes)) != source.sha256 {
        return Ok(Err(RaHashStatus::CopyChanged));
    }
    Ok(Ok(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{fingerprint::fingerprint_reader, storage::DocumentTree};
    use std::{
        io::{self, Cursor},
        sync::mpsc,
        time::Duration,
    };
    use tokio::sync::oneshot;

    const GAME_BOY_ADVANCE_SYSTEM_ID: u32 = 5;
    const NES_SYSTEM_ID: u32 = 7;
    const DOCUMENT_ID: &[u16] = &[0x61, 0xd800];

    fn image() -> Vec<u8> {
        let mut image = vec![0; 16 + 16_384];
        image[..4].copy_from_slice(b"NES\x1a");
        image[4] = 1;
        image
    }

    async fn record(library: &Library, root: &str, bytes: &[u8]) -> String {
        let fingerprint = fingerprint_reader(bytes, None, || Ok(())).unwrap();
        library
            .record_android_document(root, DOCUMENT_ID, &fingerprint)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn provider_archive_probe_keeps_the_outer_fingerprint() {
        use flate2::{Compression, write::GzEncoder};
        use std::io::Write;

        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path().join("workspace/library.sqlite3"))
            .await
            .unwrap();
        let tree = DocumentTree::new("example.documents", &[0x31]).unwrap();
        let root = library.register_android_tree(&tree, None).await.unwrap();
        let mut cartridge = vec![0; 32_768];
        cartridge[0xb2] = 0x96;
        cartridge[0xbd] = 0x51;
        cartridge[32_767] = 0x37;
        let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(&cartridge).unwrap();
        let archive = encoder.finish().unwrap();
        let copy = record(&library, &root, &archive).await;

        let prepared = library
            .prepare_android_ra_check(
                &root,
                DOCUMENT_ID,
                GAME_BOY_ADVANCE_SYSTEM_ID,
                Cursor::new(archive.clone()),
            )
            .await
            .unwrap()
            .unwrap();
        let result = prepared.complete().await.unwrap();
        let observed = result.identity.unwrap().observation.unwrap();
        assert_eq!(result.probe.copy_id, copy);
        assert_eq!(observed.ra_hash, "9885e5e72c2c56fb7eee11515adab17f");
        assert_eq!(observed.file_sha256, hex::encode(Sha256::digest(&archive)));

        // The archive observation cannot authorize raw or changed provider bytes.
        let replaced = library
            .prepare_android_ra_check(
                &root,
                DOCUMENT_ID,
                GAME_BOY_ADVANCE_SYSTEM_ID,
                Cursor::new(cartridge),
            )
            .await
            .unwrap()
            .unwrap()
            .complete()
            .await
            .unwrap();
        assert!(matches!(replaced.probe.result, RaHashStatus::CopyChanged));
        let retained = library
            .android_ra_identity(&root, DOCUMENT_ID, GAME_BOY_ADVANCE_SYSTEM_ID)
            .await
            .unwrap()
            .unwrap()
            .observation
            .unwrap();
        assert_eq!(retained.observed_at, observed.observed_at);
        assert_eq!(retained.file_sha256, observed.file_sha256);
    }

    #[tokio::test]
    async fn provider_preparation_rechecks_the_saved_copy_before_releasing_output() {
        use flate2::{Compression, write::GzEncoder};
        use std::io::Write;

        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path().join("workspace/library.sqlite3"))
            .await
            .unwrap();
        let tree = DocumentTree::new("example.documents", &[0x31]).unwrap();
        let root = library.register_android_tree(&tree, None).await.unwrap();
        let original = image();
        let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(&original).unwrap();
        let archive = encoder.finish().unwrap();
        let copy_id = record(&library, &root, &archive).await;
        let capture = temp.path().join("capture.json");
        std::fs::write(
            &capture,
            serde_json::to_vec(&serde_json::json!({
                "formatVersion": 1,
                "systemId": NES_SYSTEM_ID,
                "pageGameId": 101,
                "sourceUrl": "https://retroachievements.org/game/101/hashes",
                "title": "Synthetic fixture",
                "capturedAt": "2026-01-01T00:00:00Z",
                "listedHashCount": 1,
                "hashes": [{
                    "md5": "ce338fe6899778aacfc28414f2d9498b",
                    "labels": ["synthetic"]
                }]
            }))
            .unwrap(),
        )
        .unwrap();
        library.import_ra_capture(&capture).await.unwrap();
        let prepare = || {
            library.prepare_android_ra_output(
                &root,
                DOCUMENT_ID,
                NES_SYSTEM_ID,
                101,
                Cursor::new(archive.clone()),
            )
        };
        let AndroidRaPreparation::Prepared { copy } =
            prepare().await.unwrap().unwrap().complete().await.unwrap()
        else {
            panic!("expected prepared cartridge");
        };
        assert_eq!(copy.copy_id, copy_id);
        assert_eq!(copy.bytes(), original);
        assert_eq!(copy.source_sha256, hex::encode(Sha256::digest(&archive)));
        let prepared = prepare().await.unwrap().unwrap();
        assert_eq!(record(&library, &root, &original).await, copy_id);
        assert!(matches!(
            prepared.complete().await.unwrap(),
            AndroidRaPreparation::CopyRejected {
                reason: RaHashStatus::CopyChanged
            }
        ));
    }

    #[tokio::test]
    async fn provider_nes_probe_requires_the_scoped_saved_bytes() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path().join("workspace/library.sqlite3"))
            .await
            .unwrap();
        let tree = DocumentTree::new("example.documents", &[0x31]).unwrap();
        let root = library.register_android_tree(&tree, None).await.unwrap();
        let other_tree = DocumentTree::new("example.documents", &[0x32]).unwrap();
        let other_root = library
            .register_android_tree(&other_tree, None)
            .await
            .unwrap();
        let original = image();
        let copy = record(&library, &root, &original).await;

        let before = library
            .prepare_android_ra_check(&other_root, DOCUMENT_ID, NES_SYSTEM_ID, io::empty())
            .await
            .unwrap();
        assert!(before.is_none());
        let prepared = library
            .prepare_android_ra_check(
                &root,
                DOCUMENT_ID,
                NES_SYSTEM_ID,
                Cursor::new(original.clone()),
            )
            .await
            .unwrap()
            .unwrap();
        let before_host_check = library
            .android_ra_identity(&root, DOCUMENT_ID, NES_SYSTEM_ID)
            .await
            .unwrap()
            .unwrap();
        assert!(matches!(
            before_host_check.state,
            crate::RaIdentityState::Unobserved
        ));
        let verified = prepared.complete().await.unwrap();
        assert_eq!(verified.probe.copy_id, copy);
        assert!(
            matches!(verified.probe.result, RaHashStatus::Computed { ra_hash, .. }
            if ra_hash == "ce338fe6899778aacfc28414f2d9498b")
        );
        assert!(matches!(
            verified.identity.unwrap().state,
            crate::RaIdentityState::Unknown
        ));

        let mut changed = original.clone();
        changed[16] = 1;
        let mut longer = original.clone();
        longer.push(1);
        for bytes in [changed, longer] {
            let changed = library
                .prepare_android_ra_check(&root, DOCUMENT_ID, NES_SYSTEM_ID, Cursor::new(bytes))
                .await
                .unwrap()
                .unwrap();
            let changed = changed.complete().await.unwrap();
            assert!(matches!(changed.probe.result, RaHashStatus::CopyChanged));
            assert!(changed.identity.is_none());
        }
    }

    #[tokio::test]
    async fn saved_provider_check_uses_revised_catalog_without_reading_document() {
        let temp = tempfile::tempdir().unwrap();
        let database = temp.path().join("workspace/library.sqlite3");
        let library = Library::open(&database).await.unwrap();
        let tree = DocumentTree::new("example.documents", &[0x31]).unwrap();
        let root = library.register_android_tree(&tree, None).await.unwrap();
        let original = image();
        let copy = record(&library, &root, &original).await;
        let prepared = library
            .prepare_android_ra_check(
                &root,
                DOCUMENT_ID,
                NES_SYSTEM_ID,
                Cursor::new(original.clone()),
            )
            .await
            .unwrap()
            .unwrap();
        let checked = prepared.complete().await.unwrap().identity.unwrap();
        assert!(matches!(checked.state, crate::RaIdentityState::Unknown));
        let observation = checked.observation.unwrap();
        drop(library);

        let library = Library::open(&database).await.unwrap();
        let capture_path = temp.path().join("capture.json");
        let mut capture = serde_json::json!({
            "formatVersion": 1,
            "systemId": 7,
            "pageGameId": 101,
            "sourceUrl": "https://retroachievements.org/game/101/hashes",
            "title": "Synthetic provider catalog",
            "capturedAt": "2026-01-01T00:00:00Z",
            "listedHashCount": 1,
            "hashes": [{ "md5": observation.ra_hash, "labels": [] }]
        });
        let save_capture = |capture: &serde_json::Value| {
            std::fs::write(&capture_path, serde_json::to_vec(capture).unwrap()).unwrap();
        };
        save_capture(&capture);
        library.import_ra_capture(&capture_path).await.unwrap();
        let matched = library
            .android_ra_identity(&root, DOCUMENT_ID, NES_SYSTEM_ID)
            .await
            .unwrap()
            .unwrap();
        assert!(
            matches!(matched.state, crate::RaIdentityState::ListedCompatible { listing } if listing.page_game_id == 101)
        );
        assert_eq!(matched.copy_id, copy);
        assert_eq!(
            matched.observation.unwrap().observed_at,
            observation.observed_at
        );

        let archive = temp.path().join("android-workspace.sqlite3");
        crate::LibraryLocation::Explicit(database)
            .backup_workspace(&archive)
            .await
            .unwrap();
        let restored_path = temp.path().join("restored");
        std::fs::create_dir(&restored_path).unwrap();
        let target = crate::WorkspaceRestoreTarget::Directory(&restored_path);
        let plan = crate::preview_workspace_restore(&archive, target)
            .await
            .unwrap();
        crate::restore_workspace_backup(&archive, target, plan.fingerprint.as_deref().unwrap())
            .await
            .unwrap();
        let restored = Library::open(restored_path.join("library.sqlite3"))
            .await
            .unwrap();
        let restored_identity = restored
            .android_ra_identity(&root, DOCUMENT_ID, NES_SYSTEM_ID)
            .await
            .unwrap()
            .unwrap();
        assert!(
            matches!(restored_identity.state, crate::RaIdentityState::ListedCompatible { listing } if listing.page_game_id == 101)
        );
        assert_eq!(restored_identity.copy_id, copy);
        assert_eq!(
            restored_identity.observation.unwrap().observed_at,
            observation.observed_at
        );

        capture["capturedAt"] = "2026-01-02T00:00:00Z".into();
        capture["listedHashCount"] = 0.into();
        capture["hashes"] = serde_json::json!([]);
        save_capture(&capture);
        library.import_ra_capture(&capture_path).await.unwrap();
        let withdrawn = library
            .android_ra_identity(&root, DOCUMENT_ID, NES_SYSTEM_ID)
            .await
            .unwrap()
            .unwrap();
        assert!(matches!(withdrawn.state, crate::RaIdentityState::Unknown));

        let mut replacement = original;
        replacement[16] = 1;
        assert_eq!(record(&library, &root, &replacement).await, copy);
        let stale = library
            .android_ra_identity(&root, DOCUMENT_ID, NES_SYSTEM_ID)
            .await
            .unwrap()
            .unwrap();
        assert!(matches!(stale.state, crate::RaIdentityState::CopyChanged));
        assert_eq!(
            stale.observation.unwrap().observed_at,
            observation.observed_at
        );
    }

    struct DelayedReader {
        input: Cursor<Vec<u8>>,
        started: Option<oneshot::Sender<()>>,
        proceed: mpsc::Receiver<()>,
    }

    impl Read for DelayedReader {
        fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
            if let Some(started) = self.started.take() {
                started.send(()).unwrap();
                self.proceed.recv_timeout(Duration::from_secs(5)).unwrap();
            }
            self.input.read(output)
        }
    }

    #[tokio::test]
    async fn provider_nes_probe_rechecks_an_observation_replaced_during_read() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path().join("workspace/library.sqlite3"))
            .await
            .unwrap();
        let tree = DocumentTree::new("example.documents", &[0x31]).unwrap();
        let root = library.register_android_tree(&tree, None).await.unwrap();
        let original = image();
        let copy = record(&library, &root, &original).await;
        let (start, started) = oneshot::channel();
        let (proceed, wait) = mpsc::channel();
        let read = DelayedReader {
            input: Cursor::new(original.clone()),
            started: Some(start),
            proceed: wait,
        };
        let old_probe = {
            let library = library.clone();
            let root = root.clone();
            tokio::spawn(async move {
                let prepared = library
                    .prepare_android_ra_check(&root, DOCUMENT_ID, NES_SYSTEM_ID, read)
                    .await
                    .unwrap()
                    .unwrap();
                prepared.complete().await.unwrap()
            })
        };
        started.await.unwrap();
        let mut replacement = original;
        replacement[16] = 1;
        assert_eq!(record(&library, &root, &replacement).await, copy);
        proceed.send(()).unwrap();
        let old_probe = old_probe.await.unwrap();
        assert!(matches!(old_probe.probe.result, RaHashStatus::CopyChanged));
        assert!(old_probe.identity.is_none());
        let saved = library
            .android_ra_identity(&root, DOCUMENT_ID, NES_SYSTEM_ID)
            .await
            .unwrap()
            .unwrap();
        assert!(saved.observation.is_none());
    }
}

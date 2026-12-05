use super::{
    ArchiveReadLimits, CartridgeSystem, Error, Library, RaHashStatus, RaIdentity, Result,
    SqliteConnection, interpret_provider, provider_document_key, provider_probe_source,
    publish_provider_hash,
};
use crate::{
    AndroidTreeAddress,
    emulators::NES_FAMICOM_SYSTEM_ID,
    fingerprint::LocalFingerprint,
    inventory,
    store::{ra_identity::hash_cartridge_image, record_provider_document},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{io::Read, path::Path};

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Deserialize, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum AndroidNesCheck {
    CopyUnavailable,
    CopyChanged,
    ReadLimitExceeded,
    RejectedCartridge,
    Checked,
}

struct InventoryDocument {
    display_name: String,
    declared_size: Option<i64>,
}

pub struct PreparedAndroidNesCheck<'library> {
    library: &'library Library,
    root_id: String,
    key: Vec<u8>,
    revision: i64,
    outcome: std::result::Result<(LocalFingerprint, RaHashStatus), AndroidNesCheck>,
}

impl Library {
    /// Resolve the retained tree only for a raw NES document in its saved inventory.
    pub async fn android_nes_address(
        &self,
        root_id: &str,
        document_id: &[u16],
    ) -> Result<Option<AndroidTreeAddress>> {
        let key = provider_document_key(document_id)?;
        let mut read = self.pool.acquire().await?;
        if nes_document(&mut read, root_id, &key).await?.is_none() {
            return Ok(None);
        }
        drop(read);
        self.android_tree_address(root_id).await.map(Some)
    }

    /// Check one raw NES cartridge from the current retained Android inventory.
    /// The platform owns the reader and must confirm its descriptor before publication.
    pub async fn prepare_android_nes_check(
        &self,
        root_id: &str,
        document_id: &[u16],
        reader: impl Read + Send + 'static,
    ) -> Result<PreparedAndroidNesCheck<'_>> {
        let key = provider_document_key(document_id)?;
        let mut read = self.pool.begin().await?;
        let revision = inventory::published_revision(&mut read).await?;
        let document = nes_document(&mut read, root_id, &key).await?;
        read.commit().await?;
        let outcome = if let Some(document) = document {
            let limits = self.ra_read_limits.resolve(ArchiveReadLimits::default());
            tokio::task::spawn_blocking(move || check_bytes(reader, document, limits)).await??
        } else {
            Err(AndroidNesCheck::CopyUnavailable)
        };
        Ok(PreparedAndroidNesCheck {
            library: self,
            root_id: root_id.into(),
            key,
            revision,
            outcome,
        })
    }

    /// Read the last saved check for an NES file still in the retained inventory.
    pub async fn android_nes_identity(
        &self,
        root_id: &str,
        document_id: &[u16],
    ) -> Result<Option<RaIdentity>> {
        let key = provider_document_key(document_id)?;
        let mut read = self.pool.begin().await?;
        if nes_document(&mut read, root_id, &key).await?.is_none() {
            return Ok(None);
        }
        let Some(source) = provider_probe_source(&mut read, root_id, &key).await? else {
            return Ok(None);
        };
        let identity = interpret_provider(&mut read, &source, NES_FAMICOM_SYSTEM_ID).await?;
        read.commit().await?;
        Ok(Some(identity))
    }
}

impl PreparedAndroidNesCheck<'_> {
    /// Publish the exact checked bytes and their RA observation together.
    pub async fn complete(self) -> Result<AndroidNesCheck> {
        let (fingerprint, result) = match self.outcome {
            Ok(checked) => checked,
            Err(reason) => return Ok(reason),
        };
        let mut write = self.library.pool.begin_with("BEGIN IMMEDIATE").await?;
        if inventory::published_revision(&mut write).await? != self.revision {
            return Ok(AndroidNesCheck::CopyChanged);
        }
        let copy_id =
            record_provider_document(&mut write, &self.root_id, &self.key, &fingerprint).await?;
        if !publish_provider_hash(&mut write, &copy_id, NES_FAMICOM_SYSTEM_ID, &result).await? {
            return Ok(AndroidNesCheck::RejectedCartridge);
        }
        write.commit().await?;
        Ok(AndroidNesCheck::Checked)
    }
}

async fn nes_document(
    read: &mut SqliteConnection,
    root_id: &str,
    key: &[u8],
) -> Result<Option<InventoryDocument>> {
    let doc = sqlx::query_as!(
        InventoryDocument,
        "SELECT display_name, declared_size FROM android_inventory_files
         WHERE root_id = ? AND document_id = ?",
        root_id,
        key,
    )
    .fetch_optional(read)
    .await?;
    Ok(doc.filter(|doc| {
        Path::new(&doc.display_name)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("nes"))
    }))
}

fn check_bytes(
    reader: impl Read,
    document: InventoryDocument,
    limits: ArchiveReadLimits,
) -> Result<std::result::Result<(LocalFingerprint, RaHashStatus), AndroidNesCheck>> {
    let declared_size = document
        .declared_size
        .map(u64::try_from)
        .transpose()
        .map_err(|_| Error::InvalidStoredValue("Invalid Android cartridge size".into()))?;
    let limit = limits
        .source_bytes
        .min(limits.decoded_bytes)
        .min(isize::MAX as u64 - 1);
    if declared_size.is_some_and(|size| size > limit) {
        return Ok(Err(AndroidNesCheck::ReadLimitExceeded));
    }
    let expected_limit = declared_size.unwrap_or(limit);
    let mut bytes = Vec::new();
    reader
        .take(expected_limit + 1)
        .read_to_end(&mut bytes)
        .map_err(Error::ProviderRead)?;
    let size_bytes = bytes.len() as u64;
    if size_bytes > limit {
        return Ok(Err(AndroidNesCheck::ReadLimitExceeded));
    }
    if declared_size.is_some_and(|size| size != size_bytes) {
        return Ok(Err(AndroidNesCheck::CopyChanged));
    }
    let sha256 = hex::encode(Sha256::digest(&bytes));
    let result = hash_cartridge_image(CartridgeSystem::Nes, &bytes, &sha256, limits, false);
    if !matches!(result, RaHashStatus::Computed { .. }) {
        return Ok(Err(AndroidNesCheck::RejectedCartridge));
    }
    Ok(Ok((LocalFingerprint { size_bytes, sha256 }, result)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AndroidInventoryFile, storage::DocumentTree};
    use std::io::Cursor;

    const DOCUMENT: &[u16] = &[0x61, 0xd800];

    fn cartridge(fill: u8) -> Vec<u8> {
        let mut bytes = vec![fill; 16 + 16 * 1024];
        bytes[..16].fill(0);
        bytes[..5].copy_from_slice(b"NES\x1a\x01");
        bytes
    }

    fn inventory_file(size: usize) -> Result<AndroidInventoryFile> {
        Ok(AndroidInventoryFile {
            document_id: DOCUMENT.to_vec(),
            display_name: "Cartridge.nes".into(),
            declared_size: Some(size as u64),
        })
    }

    #[tokio::test]
    async fn only_completed_current_provider_checks_replace_the_saved_observation() {
        let directory = tempfile::tempdir().unwrap();
        let database = directory.path().join("library.sqlite3");
        let library = Library::open(&database).await.unwrap();
        let tree = DocumentTree::new("com.example.documents", &[0x62]).unwrap();
        let bytes = cartridge(0);
        let root = library
            .publish_android_tree_inventory(
                &tree,
                Some("Cartridges"),
                directory.path(),
                [inventory_file(bytes.len())],
            )
            .await
            .unwrap();

        assert!(
            library
                .android_nes_address(&root, DOCUMENT)
                .await
                .unwrap()
                .is_some()
        );
        assert!(
            library
                .android_nes_address(&root, &[0x65])
                .await
                .unwrap()
                .is_none()
        );

        let abandoned = library
            .prepare_android_nes_check(&root, DOCUMENT, Cursor::new(bytes.clone()))
            .await
            .unwrap();
        drop(abandoned);
        assert!(
            library
                .android_nes_identity(&root, DOCUMENT)
                .await
                .unwrap()
                .is_none()
        );
        let prepared = library
            .prepare_android_nes_check(&root, DOCUMENT, Cursor::new(bytes.clone()))
            .await
            .unwrap();
        assert!(matches!(
            prepared.complete().await.unwrap(),
            AndroidNesCheck::Checked
        ));
        let first = library
            .android_nes_identity(&root, DOCUMENT)
            .await
            .unwrap()
            .unwrap();
        let observation = first.observation.unwrap();
        assert_eq!(observation.file_sha256, hex::encode(Sha256::digest(&bytes)));

        let next_bytes = cartridge(1);
        let concurrent = library
            .prepare_android_nes_check(&root, DOCUMENT, Cursor::new(next_bytes.clone()))
            .await
            .unwrap();
        library
            .publish_android_inventory(&root, directory.path(), [inventory_file(bytes.len())])
            .await
            .unwrap();
        assert!(matches!(
            concurrent.complete().await.unwrap(),
            AndroidNesCheck::CopyChanged
        ));

        let invalid = vec![0; bytes.len()];
        let rejected = library
            .prepare_android_nes_check(&root, DOCUMENT, Cursor::new(invalid))
            .await
            .unwrap();
        assert!(matches!(
            rejected.complete().await.unwrap(),
            AndroidNesCheck::RejectedCartridge
        ));
        drop(library);
        let library = Library::open(&database).await.unwrap();
        let saved = library
            .android_nes_identity(&root, DOCUMENT)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            saved.observation.unwrap().file_sha256,
            observation.file_sha256
        );

        let next = library
            .prepare_android_nes_check(&root, DOCUMENT, Cursor::new(next_bytes.clone()))
            .await
            .unwrap();
        assert!(matches!(
            next.complete().await.unwrap(),
            AndroidNesCheck::Checked
        ));
        let next = library
            .android_nes_identity(&root, DOCUMENT)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(next.copy_id, first.copy_id);
        let next = next.observation.unwrap();
        assert_ne!(next.ra_hash, observation.ra_hash);
        assert_eq!(next.file_sha256, hex::encode(Sha256::digest(&next_bytes)));
    }
}

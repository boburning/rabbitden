use super::{MAX_PBP_BYTES, validate_pbp};
use crate::{
    AndroidTreeAddress, Error, Library, Result,
    fingerprint::LocalFingerprint,
    inventory,
    store::{
        android_inventory::{InventoryDocument, inventory_document, tree_address},
        provider_document_key, record_provider_document,
    },
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::SqliteConnection;
use std::{io::Read, path::Path};

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Deserialize, Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum AndroidPspHomebrewCheck {
    CopyUnavailable,
    CopyChanged,
    ReadLimitExceeded,
    UnsupportedPackage,
    Verified {
        copy_id: String,
        sha256: String,
        size_bytes: u32,
    },
}

pub struct PreparedAndroidPspHomebrewCheck<'library> {
    library: &'library Library,
    root_id: String,
    key: Vec<u8>,
    revision: i64,
    checked: std::result::Result<CheckedPackage, AndroidPspHomebrewCheck>,
}

struct CheckedPackage {
    bytes: Vec<u8>,
    fingerprint: LocalFingerprint,
}

impl Library {
    pub async fn android_psp_homebrew_address(
        &self,
        root_id: &str,
        document_id: &[u16],
    ) -> Result<Option<(AndroidTreeAddress, i64)>> {
        let key = provider_document_key(document_id)?;
        let mut read = self.pool.begin().await?;
        let revision = inventory::published_revision(&mut read).await?;
        if psp_homebrew_document(&mut read, root_id, &key)
            .await?
            .is_none()
        {
            return Ok(None);
        }
        let address = tree_address(&mut read, root_id).await?;
        read.commit().await?;
        Ok(Some((address, revision)))
    }

    /// Check the selected PBP from a retained descriptor. The platform validates the
    /// completed provider read before committing its current fingerprint.
    pub async fn prepare_android_psp_homebrew_check(
        &self,
        root_id: &str,
        document_id: &[u16],
        revision: i64,
        reader: impl Read + Send + 'static,
    ) -> Result<PreparedAndroidPspHomebrewCheck<'_>> {
        let key = provider_document_key(document_id)?;
        let mut read = self.pool.begin().await?;
        let checked = if inventory::published_revision(&mut read).await? != revision {
            Err(AndroidPspHomebrewCheck::CopyChanged)
        } else {
            match psp_homebrew_document(&mut read, root_id, &key).await? {
                Some(document) => {
                    read.commit().await?;
                    tokio::task::spawn_blocking(move || check_bytes(reader, document)).await??
                }
                None => Err(AndroidPspHomebrewCheck::CopyUnavailable),
            }
        };
        Ok(PreparedAndroidPspHomebrewCheck {
            library: self,
            root_id: root_id.into(),
            key,
            revision,
            checked,
        })
    }
}

impl PreparedAndroidPspHomebrewCheck<'_> {
    pub async fn complete(self) -> Result<AndroidPspHomebrewCheck> {
        let fingerprint = match self.checked {
            Ok(package) => package.fingerprint,
            Err(outcome) => return Ok(outcome),
        };
        let size_bytes = u32::try_from(fingerprint.size_bytes)
            .map_err(|_| Error::InvalidStoredValue("Checked PSP package size overflowed".into()))?;
        let mut write = self.library.pool.begin_with("BEGIN IMMEDIATE").await?;
        if inventory::published_revision(&mut write).await? != self.revision {
            return Ok(AndroidPspHomebrewCheck::CopyChanged);
        }
        let copy_id =
            record_provider_document(&mut write, &self.root_id, &self.key, &fingerprint).await?;
        inventory::advance_revision(&mut write).await?;
        write.commit().await?;
        Ok(AndroidPspHomebrewCheck::Verified {
            copy_id,
            sha256: fingerprint.sha256,
            size_bytes,
        })
    }

    /// Reuse the bounded validation for a selected copy without updating its observation.
    /// Call only after the provider has confirmed that its descriptor read succeeded.
    pub async fn export_bytes(self, expected_sha256: &str) -> Result<Option<Vec<u8>>> {
        let package = match self.checked {
            Ok(package) if package.fingerprint.sha256 == expected_sha256 => package,
            Err(AndroidPspHomebrewCheck::CopyUnavailable) => return Ok(None),
            _ => return Err(Error::LibraryChanged),
        };
        let mut read = self.library.pool.acquire().await?;
        if inventory::published_revision(&mut read).await? != self.revision {
            return Err(Error::LibraryChanged);
        }
        Ok(Some(package.bytes))
    }
}

async fn psp_homebrew_document(
    read: &mut SqliteConnection,
    root_id: &str,
    key: &[u8],
) -> Result<Option<InventoryDocument>> {
    let document = inventory_document(read, root_id, key).await?;
    Ok(document.filter(|document| {
        Path::new(&document.display_name)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("pbp"))
    }))
}

fn check_bytes(
    reader: impl Read,
    document: InventoryDocument,
) -> Result<std::result::Result<CheckedPackage, AndroidPspHomebrewCheck>> {
    let declared_size = document
        .declared_size
        .map(u64::try_from)
        .transpose()
        .map_err(|_| Error::InvalidStoredValue("Invalid Android PSP package size".into()))?;
    let limit = MAX_PBP_BYTES as u64;
    if declared_size.is_some_and(|size| size > limit) {
        return Ok(Err(AndroidPspHomebrewCheck::ReadLimitExceeded));
    }
    let mut bytes = Vec::new();
    reader
        .take(declared_size.unwrap_or(limit) + 1)
        .read_to_end(&mut bytes)
        .map_err(Error::ProviderRead)?;
    let size_bytes = bytes.len() as u64;
    if size_bytes > limit {
        return Ok(Err(AndroidPspHomebrewCheck::ReadLimitExceeded));
    }
    if declared_size.is_some_and(|expected| expected != size_bytes) {
        return Ok(Err(AndroidPspHomebrewCheck::CopyChanged));
    }
    if validate_pbp(&bytes).is_err() {
        return Ok(Err(AndroidPspHomebrewCheck::UnsupportedPackage));
    }
    let fingerprint = LocalFingerprint {
        size_bytes,
        sha256: hex::encode(Sha256::digest(&bytes)),
    };
    Ok(Ok(CheckedPackage { bytes, fingerprint }))
}

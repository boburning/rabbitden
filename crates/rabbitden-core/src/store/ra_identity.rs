use crate::{Error, Library, Result, scanner::read_verified_copy};
use rabbitden_rcheevos::{MAX_INES_BYTES, NesHashError, VERSION, hash_ines};
use serde::Serialize;
use std::path::Path;

const NES_SYSTEM_ID: u32 = 7;

/// An on-demand identification observation for a selected library copy.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaHashProbe {
    pub copy_id: String,
    pub system_id: u32,
    pub result: RaHashStatus,
}

#[derive(Debug, Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RaHashStatus {
    /// The engine calculated a hash. A source catalog must supply its game mapping.
    Unknown {
        ra_hash: String,
        file_sha256: String,
        engine_version: &'static str,
    },
    UnsupportedSystem,
    UnsupportedFormat,
    RejectedImage,
    EngineRejected,
    CopyUnavailable,
    CopyChanged,
}

#[derive(PartialEq, Eq)]
struct ProbeSource {
    locator: String,
    relative_path: String,
    size_bytes: i64,
    sha256: String,
    availability: String,
}

impl Library {
    /// Probe a present desktop copy by logical ID and an explicitly selected RA system.
    pub async fn probe_ra_hash(&self, copy_id: &str, system_id: u32) -> Result<RaHashProbe> {
        let result = match self.probe_source(copy_id).await? {
            None => RaHashStatus::CopyUnavailable,
            Some(_) if system_id != NES_SYSTEM_ID => RaHashStatus::UnsupportedSystem,
            Some(source) if source.availability != "present" => RaHashStatus::CopyUnavailable,
            Some(source) => {
                let (source, result) = tokio::task::spawn_blocking(move || {
                    let result = analyze_nes(&source);
                    (source, result)
                })
                .await?;
                self.confirm_probe_source(copy_id, &source, result?).await?
            }
        };
        Ok(RaHashProbe {
            copy_id: copy_id.into(),
            system_id,
            result,
        })
    }

    async fn probe_source(&self, copy_id: &str) -> Result<Option<ProbeSource>> {
        Ok(sqlx::query_as!(
            ProbeSource,
            "SELECT root.locator, entry.relative_path, entry.size_bytes, entry.sha256, entry.availability
             FROM library_entries entry JOIN library_roots root ON root.id = entry.root_id
             WHERE entry.id = ? AND root.storage_kind = 'desktop_directory'",
            copy_id,
        )
        .fetch_optional(&self.pool)
        .await?)
    }

    async fn confirm_probe_source(
        &self,
        copy_id: &str,
        source: &ProbeSource,
        result: RaHashStatus,
    ) -> Result<RaHashStatus> {
        // Rebind and scan publication can replace a copy's source during the read.
        if self.probe_source(copy_id).await?.as_ref() == Some(source) {
            Ok(result)
        } else {
            Ok(RaHashStatus::CopyChanged)
        }
    }
}

fn analyze_nes(source: &ProbeSource) -> Result<RaHashStatus> {
    let size = u64::try_from(source.size_bytes)
        .map_err(|_| Error::InvalidStoredValue("Negative library copy size".into()))?;
    if size > MAX_INES_BYTES as u64 {
        return Ok(RaHashStatus::UnsupportedFormat);
    }
    let Some(bytes) = read_verified_copy(
        Path::new(&source.locator),
        Path::new(&source.relative_path),
        size,
        &source.sha256,
        MAX_INES_BYTES,
    )?
    else {
        return Ok(RaHashStatus::CopyChanged);
    };
    Ok(match hash_ines(&bytes) {
        Ok(ra_hash) => RaHashStatus::Unknown {
            ra_hash,
            file_sha256: source.sha256.clone(),
            engine_version: VERSION,
        },
        Err(NesHashError::UnsupportedFormat) => RaHashStatus::UnsupportedFormat,
        Err(NesHashError::MalformedImage) => RaHashStatus::RejectedImage,
        Err(NesHashError::EngineRejected) => RaHashStatus::EngineRejected,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[tokio::test]
    async fn rebind_during_a_probe_cannot_publish_the_old_hash_for_the_copy_id() {
        let temp = tempfile::tempdir().unwrap();
        let original = temp.path().join("original");
        let replacement = temp.path().join("replacement");
        fs::create_dir(&original).unwrap();
        fs::create_dir(&replacement).unwrap();
        let mut image = vec![0; 16 + 16_384];
        image[..4].copy_from_slice(b"NES\x1a");
        image[4] = 1;
        let original_file = original.join("copy.nes");
        fs::write(&original_file, &image).unwrap();
        image[16] = 9;
        fs::write(replacement.join("copy.nes"), image).unwrap();

        let library = Library::open(temp.path().join("workspace/library.sqlite3"))
            .await
            .unwrap();
        let scan = library.scan(&original).await.unwrap();
        let copy_id = library.snapshot().await.unwrap().entries.remove(0).id;
        let old_source = library.probe_source(&copy_id).await.unwrap().unwrap();
        let old_result = analyze_nes(&old_source).unwrap();
        assert!(matches!(old_result, RaHashStatus::Unknown { .. }));

        library
            .rebind_root(&scan.root_id, &replacement)
            .await
            .unwrap();
        assert_eq!(library.snapshot().await.unwrap().entries[0].id, copy_id);
        assert_eq!(fs::read(&original_file).unwrap()[16], 0);
        assert!(matches!(
            library
                .confirm_probe_source(&copy_id, &old_source, old_result)
                .await
                .unwrap(),
            RaHashStatus::CopyChanged
        ));
        assert!(matches!(
            library
                .probe_ra_hash(&copy_id, NES_SYSTEM_ID)
                .await
                .unwrap()
                .result,
            RaHashStatus::Unknown { .. }
        ));
    }
}

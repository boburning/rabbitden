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
        let source = sqlx::query_as!(
            ProbeSource,
            "SELECT root.locator, entry.relative_path, entry.size_bytes, entry.sha256, entry.availability
             FROM library_entries entry JOIN library_roots root ON root.id = entry.root_id
             WHERE entry.id = ? AND root.storage_kind = 'desktop_directory'",
            copy_id,
        )
        .fetch_optional(&self.pool)
        .await?;
        let result = match source {
            None => RaHashStatus::CopyUnavailable,
            Some(_) if system_id != NES_SYSTEM_ID => RaHashStatus::UnsupportedSystem,
            Some(source) if source.availability != "present" => RaHashStatus::CopyUnavailable,
            Some(source) => tokio::task::spawn_blocking(move || analyze_nes(source)).await??,
        };
        Ok(RaHashProbe {
            copy_id: copy_id.into(),
            system_id,
            result,
        })
    }
}

fn analyze_nes(source: ProbeSource) -> Result<RaHashStatus> {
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
            file_sha256: source.sha256,
            engine_version: VERSION,
        },
        Err(NesHashError::UnsupportedFormat) => RaHashStatus::UnsupportedFormat,
        Err(NesHashError::MalformedImage) => RaHashStatus::RejectedImage,
        Err(NesHashError::EngineRejected) => RaHashStatus::EngineRejected,
    })
}

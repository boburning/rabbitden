use super::ra_catalog::{
    RaCatalogSourceKind, invalid, normalize_ra_hash, parse_capture_time, read_capture,
    require_capture_advances, valid_labels,
};
use crate::{Error, Library, Result};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, path::Path};
#[cfg(feature = "ra-web-api")]
use {
    super::ra_catalog::MAX_CAPTURE_BYTES,
    crate::{
        LibraryLocation, RaWebApiFailure, ra_credentials::RaCredentialStore, ra_web_api::RaWebApi,
    },
};

const MAX_FILES: usize = 1024;

#[cfg(feature = "ra-web-api")]
mod download;
#[cfg(feature = "ra-web-api")]
pub(super) use download::{
    CatalogPatchReference, CatalogPatchSelection, catalog_patch_reference_is_current,
    discover_catalog_patch_in, preparation_patch_reference_in,
};
#[cfg(feature = "ra-web-api")]
pub use download::{RaPatchArchiveReceipt, RaPatchDownload, RaPatchTransferFailure};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Capture {
    format_version: u32,
    game_id: u32,
    source_url: String,
    status_code: u16,
    received_count: usize,
    captured_at: String,
    response: ApiResponse,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct ApiResponse {
    results: Vec<ApiFile>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct ApiFile {
    #[serde(rename = "MD5")]
    ra_hash: String,
    name: String,
    labels: Vec<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    patch_url: Option<String>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaSupportedFileSource {
    pub game_id: u32,
    pub source_url: String,
    pub captured_at: String,
    pub capture_sha256: String,
    pub source_kind: RaCatalogSourceKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum RaPatchListing {
    SupportedGameFiles,
    SupportedGameHashes,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaSupportedFileImport {
    pub source: RaSupportedFileSource,
    pub received_files: usize,
    pub updated: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaSupportedFiles {
    pub source: RaSupportedFileSource,
    pub files: Vec<RaSupportedFile>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaSupportedFile {
    pub ra_hash: String,
    pub name: String,
    pub labels: Vec<String>,
    pub patch: RaPatchReference,
}

#[derive(Debug, Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RaPatchReference {
    Absent,
    Unqualified,
    Rapatches { archive_url: String },
}

#[cfg(feature = "ra-web-api")]
impl LibraryLocation {
    /// Refresh one game's data with this workspace's device-local key.
    pub async fn refresh_ra_supported_files(
        &self,
        api: &RaWebApi,
        game_id: u32,
    ) -> Result<RaSupportedFileImport> {
        if game_id == 0 {
            return Err(invalid("Expected a positive RetroAchievements game ID"));
        }
        let key = RaCredentialStore::for_workspace(self)?
            .load_web_api_key()
            .await?;
        let key_text = std::str::from_utf8(&key)
            .map_err(|_| Error::InvalidCredentialInput("Replace the locally stored Web API key"))?;
        self.open()
            .await?
            .request_supported_files(game_id, api, &source_url(game_id), key_text)
            .await
    }
}

impl Library {
    /// Import the bounded, complete API response for one requested game, without network I/O.
    pub async fn import_ra_supported_files(
        &self,
        path: impl AsRef<Path>,
    ) -> Result<RaSupportedFileImport> {
        let bytes = read_capture(path.as_ref()).await?;
        let mut capture = parse_capture(&bytes)?;
        capture.validate_envelope()?;
        capture.response.validate()?;
        self.publish_supported_files(
            capture.game_id,
            parse_capture_time(&capture.captured_at)?,
            hex::encode(Sha256::digest(&bytes)),
            RaCatalogSourceKind::OfflineCapture,
            capture.response,
        )
        .await
    }

    #[cfg(feature = "ra-web-api")]
    async fn request_supported_files(
        &self,
        game_id: u32,
        api: &RaWebApi,
        url: &str,
        key: &str,
    ) -> Result<RaSupportedFileImport> {
        let started = Timestamp::now();
        let bytes = api.get(url, key, MAX_CAPTURE_BYTES).await?;
        let document: serde_json::Value =
            serde_json::from_slice(&bytes).map_err(|_| RaWebApiFailure::InvalidResponse)?;
        if !response_shape(&document) {
            return Err(RaWebApiFailure::InvalidResponse.into());
        }
        let mut response: ApiResponse =
            serde_json::from_slice(&bytes).map_err(|_| RaWebApiFailure::InvalidResponse)?;
        response
            .validate()
            .map_err(|_| RaWebApiFailure::InvalidResponse)?;
        if response.results.iter().any(|file| file.contains_key(key)) {
            return Err(RaWebApiFailure::InvalidResponse.into());
        }
        self.publish_supported_files(
            game_id,
            started,
            hex::encode(Sha256::digest(&bytes)),
            RaCatalogSourceKind::WebApi,
            response,
        )
        .await
    }

    async fn publish_supported_files(
        &self,
        game_id: u32,
        observed_at: Timestamp,
        capture_sha256: String,
        source_kind: RaCatalogSourceKind,
        response: ApiResponse,
    ) -> Result<RaSupportedFileImport> {
        let captured_at = format!("{observed_at:.9}");
        let queried_id = i64::from(game_id);
        let stored_kind = source_kind.name();
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let previous = sqlx::query!(
            "SELECT captured_at, capture_sha256, source_kind
             FROM ra_supported_file_captures WHERE game_id = ?",
            queried_id
        )
        .fetch_optional(&mut *write)
        .await?;
        let updated = match previous {
            Some(previous)
                if source_kind == RaCatalogSourceKind::OfflineCapture
                    && previous.source_kind == stored_kind
                    && previous.capture_sha256 == capture_sha256 =>
            {
                false
            }
            Some(previous) => {
                require_capture_advances(&previous.captured_at, observed_at)?;
                true
            }
            None => true,
        };
        if updated {
            sqlx::query!(
                "DELETE FROM ra_supported_file_captures WHERE game_id = ?",
                queried_id
            )
            .execute(&mut *write)
            .await?;
            sqlx::query!(
                "INSERT INTO ra_supported_file_captures (game_id, captured_at, capture_sha256, source_kind)
                 VALUES (?, ?, ?, ?)",
                queried_id,
                captured_at,
                capture_sha256,
                stored_kind
            )
            .execute(&mut *write)
            .await?;
            for file in &response.results {
                let labels = serde_json::to_string(&file.labels)?;
                let patch_url = file
                    .patch_url
                    .as_deref()
                    .filter(|url| is_rapatches_archive(url));
                let has_patch_reference = file.patch_url.is_some();
                sqlx::query!(
                    "INSERT INTO ra_supported_files
                     (game_id, ra_hash, name, labels, patch_url, has_patch_reference)
                     VALUES (?, ?, ?, ?, ?, ?)",
                    queried_id,
                    file.ra_hash,
                    file.name,
                    labels,
                    patch_url,
                    has_patch_reference
                )
                .execute(&mut *write)
                .await?;
            }
        }
        write.commit().await?;
        Ok(RaSupportedFileImport {
            source: RaSupportedFileSource {
                game_id,
                source_url: source_url(game_id),
                captured_at,
                capture_sha256,
                source_kind,
            },
            received_files: response.results.len(),
            updated,
        })
    }

    /// Read one captured game's files and provenance in the same snapshot.
    pub async fn ra_supported_files(&self, game_id: u32) -> Result<Option<RaSupportedFiles>> {
        let mut read = self.pool.begin().await?;
        let result = supported_files_in(&mut read, game_id).await?;
        read.commit().await?;
        Ok(result)
    }
}

pub(super) async fn supported_files_in(
    read: &mut sqlx::SqliteConnection,
    game_id: u32,
) -> Result<Option<RaSupportedFiles>> {
    if game_id == 0 {
        return Err(invalid("Expected a positive RetroAchievements game ID"));
    }
    let queried_id = i64::from(game_id);
    let source = sqlx::query!(
        "SELECT captured_at, capture_sha256, source_kind
             FROM ra_supported_file_captures WHERE game_id = ?",
        queried_id
    )
    .fetch_optional(&mut *read)
    .await?;
    let Some(source) = source else {
        return Ok(None);
    };
    let limit = (MAX_FILES + 1) as i64;
    let rows = sqlx::query!(
        "SELECT ra_hash, name, labels, patch_url, has_patch_reference
             FROM ra_supported_files WHERE game_id = ? ORDER BY ra_hash LIMIT ?",
        queried_id,
        limit
    )
    .fetch_all(&mut *read)
    .await?;
    if rows.len() > MAX_FILES {
        return Err(Error::InvalidStoredValue(
            "Supported-file capture exceeded its file bound".into(),
        ));
    }
    let files = rows
        .into_iter()
        .map(|row| {
            // A structurally valid backup can contain rows that bypassed the importer.
            let patch = match row.patch_url.filter(|url| is_rapatches_archive(url)) {
                Some(archive_url) => RaPatchReference::Rapatches { archive_url },
                None if row.has_patch_reference != 0 => RaPatchReference::Unqualified,
                None => RaPatchReference::Absent,
            };
            Ok(RaSupportedFile {
                ra_hash: row.ra_hash,
                name: row.name,
                labels: serde_json::from_str(&row.labels)?,
                patch,
            })
        })
        .collect::<Result<_>>()?;
    Ok(Some(RaSupportedFiles {
        source: RaSupportedFileSource {
            game_id,
            source_url: source_url(game_id),
            captured_at: source.captured_at,
            capture_sha256: source.capture_sha256,
            source_kind: RaCatalogSourceKind::from_stored(&source.source_kind)?,
        },
        files,
    }))
}

impl Capture {
    fn validate_envelope(&self) -> Result<()> {
        if self.format_version != 1
            || self.game_id == 0
            || self.status_code != 200
            || self.source_url != source_url(self.game_id)
        {
            return Err(invalid(
                "Expected format 1, HTTP 200, and the credential-free Supported Game Files API URL",
            ));
        }
        if self.response.results.len() != self.received_count {
            return Err(invalid("Invalid supported-file response count"));
        }
        Ok(())
    }
}

impl ApiResponse {
    fn validate(&mut self) -> Result<()> {
        if self.results.len() > MAX_FILES {
            return Err(invalid("Invalid supported-file response count"));
        }
        let mut seen = HashSet::new();
        for file in &mut self.results {
            if !normalize_ra_hash(&mut file.ra_hash)
                || !seen.insert(file.ra_hash.as_str())
                || file.name.trim().is_empty()
                || file.name.len() > 1024
                || file.name.chars().any(char::is_control)
                || !valid_labels(&file.labels)
            {
                return Err(invalid("Invalid or duplicate supported file"));
            }
        }
        Ok(())
    }
}

#[cfg(feature = "ra-web-api")]
impl ApiFile {
    fn contains_key(&self, key: &str) -> bool {
        self.ra_hash
            .as_bytes()
            .windows(key.len())
            .any(|encoded| encoded.eq_ignore_ascii_case(key.as_bytes()))
            || self.name.contains(key)
            || self.labels.iter().any(|label| label.contains(key))
            || self
                .patch_url
                .as_deref()
                .is_some_and(|url| archive_contains_key(url, key))
    }
}

fn response_shape(document: &serde_json::Value) -> bool {
    document
        .get("Results")
        .and_then(serde_json::Value::as_array)
        .is_some_and(|rows| rows.iter().all(serde_json::Value::is_object))
}

fn parse_capture(bytes: &[u8]) -> Result<Capture> {
    let bad_shape =
        || invalid("Expected a Supported Game Files JSON object and a Results array of objects");
    let document: serde_json::Value = serde_json::from_slice(bytes).map_err(|_| bad_shape())?;
    if !document.get("response").is_some_and(response_shape) {
        return Err(bad_shape());
    }
    // Typed deserialization also rejects duplicate keys rather than normalizing them.
    serde_json::from_slice(bytes).map_err(|_| invalid("Invalid supported-file capture JSON"))
}

fn source_url(game_id: u32) -> String {
    format!("https://retroachievements.org/API/API_GetGameHashes.php?i={game_id}")
}

pub(super) fn is_rapatches_archive(url: &str) -> bool {
    rapatches_archive_path(url).is_some_and(|path| {
        path.split('/')
            .all(|segment| decode_archive_segment(segment).is_some())
    })
}

#[cfg(feature = "ra-web-api")]
fn archive_contains_key(url: &str, key: &str) -> bool {
    if url.contains(key) {
        return true;
    }
    let Some(path) = rapatches_archive_path(url) else {
        return false;
    };
    let mut decoded = zeroize::Zeroizing::new(String::with_capacity(url.len()));
    decoded.push_str(&url[..url.len() - path.len()]);
    for segment in path.split('/') {
        let Some(segment) = decode_archive_segment(segment) else {
            return false;
        };
        decoded.push_str(&segment);
        decoded.push('/');
    }
    decoded.pop();
    decoded.contains(key)
}

fn rapatches_archive_path(url: &str) -> Option<&str> {
    // A retained link is a source declaration. Downloading and validating an
    // archive requires a separate operation.
    const PREFIXES: &[&str] = &[
        "https://github.com/RetroAchievements/RAPatches/raw/main/",
        "https://github.com/RetroAchievements/RAPatches/raw/refs/heads/main/",
        "https://raw.githubusercontent.com/RetroAchievements/RAPatches/main/",
        "https://raw.githubusercontent.com/RetroAchievements/RAPatches/refs/heads/main/",
    ];
    PREFIXES
        .iter()
        .find_map(|prefix| url.strip_prefix(prefix))
        .filter(|path| path.ends_with(".zip") || path.ends_with(".7z"))
}

fn decode_archive_segment(segment: &str) -> Option<String> {
    let mut decoded = Vec::with_capacity(segment.len());
    let mut bytes = segment.bytes();
    while let Some(byte) = bytes.next() {
        let decoded_byte = if byte == b'%' {
            let mut hex = || {
                bytes
                    .next()
                    .and_then(|digit| char::from(digit).to_digit(16))
            };
            (hex()? * 16 + hex()?) as u8
        } else if byte.is_ascii_alphanumeric() || b"-._~!$&'()*+,;=:@".contains(&byte) {
            byte
        } else {
            return None;
        };
        decoded.push(decoded_byte);
    }
    String::from_utf8(decoded).ok().filter(|name| {
        !matches!(name.as_str(), "" | "." | "..")
            && !name.chars().any(|character| {
                character.is_control() || matches!(character, '/' | '\\' | '?' | '#' | '%')
            })
    })
}

#[cfg(all(test, feature = "ra-web-api"))]
mod tests;

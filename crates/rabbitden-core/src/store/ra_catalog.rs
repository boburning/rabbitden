use crate::{Error, Library, Result};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::SqliteConnection;
use std::{
    collections::{BTreeMap, HashSet},
    path::Path,
};
use tokio::io::AsyncReadExt;

use super::{ra_identity::supports_cartridge_system, ra_supported_files::is_rapatches_archive};

#[cfg(feature = "ra-public-html")]
mod android;
#[cfg(feature = "ra-public-html")]
mod hash_page_review;
#[cfg(feature = "ra-public-html")]
mod public_html;

#[cfg(feature = "ra-public-html")]
pub use android::PreparedAndroidRaHashPage;
#[cfg(feature = "ra-public-html")]
pub use hash_page_review::{RaRawCopyMatch, RaRawCopyMatchPage};
#[cfg(feature = "ra-public-html")]
pub use public_html::game_overview::{
    RaPublicGameCredit, RaPublicGameCreditRole, RaPublicGameCredits, RaPublicGameOverview,
    RaPublicGameRelease, RaPublicGameSetOverview, inspect_ra_public_game_credits,
    inspect_ra_public_game_overview, inspect_ra_public_game_set_page,
};
#[cfg(feature = "ra-public-html")]
pub(super) use public_html::system_games::PublicCatalogValidator;
#[cfg(feature = "ra-public-html")]
pub use public_html::system_games::{
    RaPublicSystemCatalogScope, RaPublicSystemGameCatalog, RaPublicSystemGamePage,
    inspect_ra_public_system_game_catalog, inspect_ra_public_system_game_page,
};

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPublicSystemGame {
    pub game_id: u32,
    pub title: String,
    pub published_achievements: u32,
    pub hashes_page_url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub game_icon_path: Option<String>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPublicSystemCatalogPage {
    pub page: u32,
    pub source_url: String,
    pub page_sha256: String,
}

pub(super) const MAX_CAPTURE_BYTES: usize = 256 * 1024;
const MAX_CAPTURE_HASHES: usize = 1024;
#[cfg(any(feature = "ra-public-html", feature = "ra-web-api"))]
pub(crate) const MEDIA_ORIGIN: &str = "https://media.retroachievements.org";

#[cfg(any(feature = "ra-public-html", feature = "ra-web-api"))]
pub(super) fn valid_game_icon_path(path: &str) -> bool {
    path.strip_prefix("/Images/")
        .and_then(|asset| asset.strip_suffix(".png"))
        .is_some_and(|asset| {
            (1..=12).contains(&asset.len()) && asset.bytes().all(|byte| byte.is_ascii_digit())
        })
}

#[cfg(feature = "ra-public-html")]
const MAX_PUBLIC_HTML_BYTES: usize = 2 * 1024 * 1024;
#[cfg(feature = "ra-public-html")]
const PUBLIC_HTML_SIZE_ERROR: &str = "The saved hash page exceeds 2 MiB";

#[derive(Deserialize, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum AndroidRaHashPageImport {
    CopyUnavailable,
    CopyChanged,
    Refused { reason: String },
    Imported { page_game_id: u32, updated: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum RaCatalogSourceKind {
    OfflineCapture,
    WebApi,
}

impl RaCatalogSourceKind {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::OfflineCapture => "offline_capture",
            Self::WebApi => "web_api",
        }
    }

    pub(super) fn from_stored(kind: &str) -> Result<Self> {
        match kind {
            "offline_capture" => Ok(Self::OfflineCapture),
            "web_api" => Ok(Self::WebApi),
            _ => Err(Error::InvalidStoredValue(
                "Unknown RetroAchievements catalog source kind".into(),
            )),
        }
    }
}

/// Offline transcription of the supported section of one RetroAchievements game hash listing.
#[derive(Deserialize)]
#[cfg_attr(feature = "ra-public-html", derive(Serialize))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Capture {
    format_version: u32,
    system_id: u32,
    page_game_id: u32,
    source_url: String,
    title: String,
    captured_at: String,
    listed_hash_count: usize,
    hashes: Vec<CapturedHash>,
}

#[derive(Deserialize)]
#[cfg_attr(feature = "ra-public-html", derive(Serialize))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CapturedHash {
    md5: String,
    labels: Vec<String>,
    patch_url: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaCaptureImport {
    pub system_id: u32,
    pub page_game_id: u32,
    pub source_url: String,
    pub captured_at: String,
    pub capture_sha256: String,
    pub hash_count: usize,
    pub updated: bool,
}

#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaListingMatch {
    pub page_game_id: u32,
    pub title: String,
    pub source_url: String,
    pub captured_at: String,
    pub capture_sha256: String,
    pub labels: Vec<String>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaHashPageReview {
    pub system_id: u32,
    pub page_game_id: u32,
    pub source_url: String,
    pub candidate: RaHashPageEvidence,
    pub previous: Option<RaHashPageEvidence>,
    pub would_update: bool,
    pub added: Vec<RaSupportedHash>,
    pub removed: Vec<RaSupportedHash>,
    pub changed: Vec<RaSupportedHashChange>,
    pub raw_copy_matches: RaHashPageRawCopyMatches,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RaHashPageRawCopyMatches {
    WorkspaceUnavailable,
    SystemUnavailable,
    Available {
        #[cfg_attr(feature = "bindings", specta(type = BTreeMap<String, u32>))]
        counts_by_hash: BTreeMap<String, u64>,
    },
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaHashPageEvidence {
    pub title: String,
    pub captured_at: String,
    pub capture_sha256: String,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub hash_count: usize,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaSupportedHash {
    pub ra_hash: String,
    pub labels: Vec<String>,
    pub patch_url: Option<String>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaSupportedHashChange {
    pub before: RaSupportedHash,
    pub after: RaSupportedHash,
}

/// Fingerprints captured when reviewing a public Supported Game Hashes page.
#[derive(Clone, Copy)]
pub struct RaHashPageImportGuard<'a> {
    pub candidate_sha256: &'a str,
    pub previous_sha256: Option<&'a str>,
}

impl RaHashPageImportGuard<'_> {
    fn check_candidate(self, actual: &str) -> Result<()> {
        let is_fingerprint =
            |value: &str| value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit());
        if !is_fingerprint(self.candidate_sha256)
            || self
                .previous_sha256
                .is_some_and(|value| !is_fingerprint(value))
        {
            return Err(invalid(
                "Use the SHA-256 fingerprints shown in the hash-page review",
            ));
        }
        if !actual.eq_ignore_ascii_case(self.candidate_sha256) {
            return Err(invalid(
                "The candidate listing changed. Review the hash page again before importing.",
            ));
        }
        Ok(())
    }

    fn check_previous(self, saved: Option<&str>, candidate: &str) -> Result<()> {
        let is_reviewed_previous = match (saved, self.previous_sha256) {
            (Some(saved), Some(previous)) => saved.eq_ignore_ascii_case(previous),
            (None, None) => true,
            _ => false,
        };
        // An identical candidate may already have been saved by a successful attempt.
        if is_reviewed_previous || saved == Some(candidate) {
            return Ok(());
        }
        Err(invalid(
            "The saved listing changed. Review the hash page again before importing.",
        ))
    }
}

impl Library {
    /// Import an operator-supplied, complete snapshot for one supported game listing.
    pub async fn import_ra_capture(&self, path: impl AsRef<Path>) -> Result<RaCaptureImport> {
        let bytes = read_capture(path.as_ref()).await?;
        let capture_sha256 = hex::encode(Sha256::digest(&bytes));
        let capture =
            serde_json::from_slice(&bytes).map_err(|_| invalid("Invalid capture JSON"))?;
        self.publish_ra_capture(capture, capture_sha256, None, None)
            .await
    }

    /// Import the supported rows from a saved public hash page without retaining the HTML.
    #[cfg(feature = "ra-public-html")]
    pub async fn import_ra_hash_page(
        &self,
        path: impl AsRef<Path>,
        captured_at: &str,
    ) -> Result<RaCaptureImport> {
        self.import_saved_hash_page(path.as_ref(), captured_at, None)
            .await
    }

    /// Import only the reviewed candidate over the reviewed saved listing.
    #[cfg(feature = "ra-public-html")]
    pub async fn import_reviewed_ra_hash_page(
        &self,
        path: impl AsRef<Path>,
        captured_at: &str,
        guard: RaHashPageImportGuard<'_>,
    ) -> Result<RaCaptureImport> {
        self.import_saved_hash_page(path.as_ref(), captured_at, Some(guard))
            .await
    }

    #[cfg(feature = "ra-public-html")]
    async fn import_saved_hash_page(
        &self,
        path: &Path,
        captured_at: &str,
        guard: Option<RaHashPageImportGuard<'_>>,
    ) -> Result<RaCaptureImport> {
        let (capture, capture_sha256) = read_saved_hash_page(path, captured_at).await?;
        self.publish_ra_capture(capture, capture_sha256, None, guard)
            .await
    }

    async fn publish_ra_capture(
        &self,
        mut capture: Capture,
        capture_sha256: String,
        inventory_revision: Option<i64>,
        guard: Option<RaHashPageImportGuard<'_>>,
    ) -> Result<RaCaptureImport> {
        capture.validate()?;
        if let Some(guard) = guard {
            guard.check_candidate(&capture_sha256)?;
        }

        let system_id = i64::from(capture.system_id);
        let page_game_id = i64::from(capture.page_game_id);
        let observed_at = parse_capture_time(&capture.captured_at)?;
        let captured_at = format!("{observed_at:.9}");
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        if let Some(revision) = inventory_revision
            && crate::inventory::published_revision(&mut write).await? != revision
        {
            return Err(Error::LibraryChanged);
        }
        let existing = sqlx::query!(
            "SELECT captured_at, capture_sha256 FROM ra_catalog_captures WHERE system_id = ? AND page_game_id = ?",
            system_id,
            page_game_id,
        )
        .fetch_optional(&mut *write)
        .await?;
        if let Some(guard) = guard {
            guard.check_previous(
                existing.as_ref().map(|row| row.capture_sha256.as_str()),
                &capture_sha256,
            )?;
        }
        let updated = capture_updates(
            existing
                .as_ref()
                .map(|row| (row.captured_at.as_str(), row.capture_sha256.as_str())),
            observed_at,
            &capture_sha256,
        )?;
        if updated {
            capture
                .replace(&mut write, &captured_at, &capture_sha256)
                .await?;
            crate::inventory::advance_revision(&mut write).await?;
        }
        write.commit().await?;
        Ok(RaCaptureImport {
            system_id: capture.system_id,
            page_game_id: capture.page_game_id,
            source_url: capture.source_url,
            captured_at,
            capture_sha256,
            hash_count: capture.hashes.len(),
            updated,
        })
    }
}

#[cfg(feature = "ra-public-html")]
async fn read_saved_hash_page(path: &Path, captured_at: &str) -> Result<(Capture, String)> {
    let time = parse_capture_time(captured_at)?;
    let bytes = read_capture_file(path, MAX_PUBLIC_HTML_BYTES, PUBLIC_HTML_SIZE_ERROR).await?;
    decode_saved_hash_page(&bytes, time)
}

#[cfg(feature = "ra-public-html")]
fn decode_saved_hash_page(bytes: &[u8], time: Timestamp) -> Result<(Capture, String)> {
    let capture = public_html::read(bytes, format!("{time:.9}"))?;
    let capture_sha256 = hex::encode(Sha256::digest(serde_json::to_vec(&capture)?));
    Ok((capture, capture_sha256))
}

impl Capture {
    fn validate(&mut self) -> Result<()> {
        if !supports_cartridge_system(self.system_id) {
            return Err(invalid(
                "Expected format 1 or 2, a supported system, and a positive game ID",
            ));
        }
        self.validate_listing()
    }

    fn validate_listing(&mut self) -> Result<()> {
        if !matches!(self.format_version, 1 | 2) || self.system_id == 0 || self.page_game_id == 0 {
            return Err(invalid(
                "Expected format 1 or 2 and positive system and game IDs",
            ));
        }
        if self.source_url != source_url(i64::from(self.page_game_id)) {
            return Err(invalid(
                "Use the default, unfiltered Supported Game Hashes URL",
            ));
        }
        if !valid_game_title(&self.title)
            || self.hashes.len() != self.listed_hash_count
            || self.hashes.len() > MAX_CAPTURE_HASHES
        {
            return Err(invalid("Invalid title or hash count"));
        }
        let mut seen = HashSet::new();
        for hash in &mut self.hashes {
            if !normalize_ra_hash(&mut hash.md5)
                || !seen.insert(hash.md5.as_str())
                || !valid_labels(&hash.labels)
            {
                return Err(invalid("Invalid or duplicate hash, or invalid label"));
            }
            if hash
                .patch_url
                .as_deref()
                .is_some_and(|url| self.format_version == 1 || !is_rapatches_archive(url))
            {
                return Err(invalid(
                    "Use a format 2 capture with a RAPatches archive URL",
                ));
            }
        }
        Ok(())
    }

    async fn replace(
        &self,
        write: &mut SqliteConnection,
        captured_at: &str,
        capture_sha256: &str,
    ) -> Result<()> {
        let system_id = i64::from(self.system_id);
        let page_game_id = i64::from(self.page_game_id);
        sqlx::query!(
            "DELETE FROM ra_catalog_captures WHERE system_id = ? AND page_game_id = ?",
            system_id,
            page_game_id,
        )
        .execute(&mut *write)
        .await?;
        sqlx::query!(
            "INSERT INTO ra_catalog_captures (system_id, page_game_id, title, captured_at, capture_sha256)
             VALUES (?, ?, ?, ?, ?)",
            system_id, page_game_id, self.title, captured_at, capture_sha256,
        )
        .execute(&mut *write)
        .await?;
        for hash in &self.hashes {
            let labels = serde_json::to_string(&hash.labels)?;
            sqlx::query!(
                "INSERT INTO ra_catalog_hashes (system_id, page_game_id, ra_hash, labels, patch_url)
                 VALUES (?, ?, ?, ?, ?)",
                system_id, page_game_id, hash.md5, labels, hash.patch_url,
            )
            .execute(&mut *write)
            .await?;
        }
        Ok(())
    }
}

pub(super) async fn matches(
    read: &mut SqliteConnection,
    system_id: i64,
    ra_hash: &str,
) -> Result<Vec<RaListingMatch>> {
    sqlx::query!(
        "SELECT c.page_game_id, c.title, c.captured_at, c.capture_sha256, h.labels
         FROM ra_catalog_hashes h JOIN ra_catalog_captures c USING (system_id, page_game_id)
         WHERE h.system_id = ? AND h.ra_hash = ? ORDER BY h.page_game_id LIMIT 2",
        system_id,
        ra_hash,
    )
    .fetch_all(read)
    .await?
    .into_iter()
    .map(|row| {
        Ok(RaListingMatch {
            page_game_id: u32::try_from(row.page_game_id)
                .map_err(|_| Error::InvalidStoredValue("Invalid RA listing page ID".into()))?,
            title: row.title,
            source_url: source_url(row.page_game_id),
            captured_at: row.captured_at,
            capture_sha256: row.capture_sha256,
            labels: serde_json::from_str(&row.labels)?,
        })
    })
    .collect()
}

pub(super) fn source_url(page_game_id: i64) -> String {
    format!("https://retroachievements.org/game/{page_game_id}/hashes")
}

pub(super) fn valid_game_title(title: &str) -> bool {
    !title.trim().is_empty() && title.len() <= 512 && !title.chars().any(char::is_control)
}

pub(super) fn valid_labels(labels: &[String]) -> bool {
    labels.len() <= 32
        && labels.iter().all(|label| {
            !label.is_empty()
                && label.len() <= 64
                && label.bytes().all(|byte| {
                    byte.is_ascii_lowercase()
                        || byte.is_ascii_digit()
                        || byte == b'-'
                        || byte == b'_'
                })
        })
}

pub(super) fn normalize_ra_hash(hash: &mut str) -> bool {
    hash.make_ascii_lowercase();
    hash.len() == 32 && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub(super) fn parse_capture_time(value: &str) -> Result<Timestamp> {
    let captured: Timestamp = value.parse().map_err(|_| invalid("Invalid capture time"))?;
    if captured > Timestamp::now() {
        return Err(invalid("Capture time is in the future"));
    }
    Ok(captured)
}

pub(super) fn capture_updates(
    existing: Option<(&str, &str)>,
    captured: Timestamp,
    digest: &str,
) -> Result<bool> {
    let Some((previous, previous_digest)) = existing else {
        return Ok(true);
    };
    if previous_digest == digest {
        return Ok(false);
    }
    require_capture_advances(previous, captured)?;
    Ok(true)
}

pub(super) fn require_capture_advances(previous: &str, captured: Timestamp) -> Result<()> {
    let previous: Timestamp = previous
        .parse()
        .map_err(|_| Error::InvalidStoredValue("Invalid RA capture time".into()))?;
    if previous >= captured {
        return Err(invalid(
            "A different capture already exists at this time or later",
        ));
    }
    Ok(())
}

pub(super) fn invalid(reason: &'static str) -> Error {
    Error::InvalidRaCapture(reason)
}

pub(super) async fn read_capture(path: &Path) -> Result<Vec<u8>> {
    read_capture_file(path, MAX_CAPTURE_BYTES, "The capture exceeds 256 KiB").await
}

async fn read_capture_file(path: &Path, limit: usize, size_error: &'static str) -> Result<Vec<u8>> {
    let io = |source| Error::Io {
        path: path.into(),
        source,
    };
    if !tokio::fs::metadata(path).await.map_err(io)?.is_file() {
        return Err(invalid("Choose a regular capture file"));
    }
    let mut bytes = Vec::new();
    tokio::fs::File::open(path)
        .await
        .map_err(io)?
        .take((limit + 1) as u64)
        .read_to_end(&mut bytes)
        .await
        .map_err(io)?;
    if bytes.len() > limit {
        return Err(invalid(size_error));
    }
    Ok(bytes)
}

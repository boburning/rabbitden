use super::ra_catalog::{
    capture_updates, invalid, normalize_ra_hash, parse_capture_time, read_capture, valid_labels,
};
use crate::{Library, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, path::Path};

const MAX_FILES: usize = 1024;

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
#[serde(rename_all = "camelCase")]
pub struct RaSupportedFileSource {
    pub game_id: u32,
    pub source_url: String,
    pub captured_at: String,
    pub capture_sha256: String,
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

impl Library {
    /// Import the bounded, complete API response for one requested game, without network I/O.
    pub async fn import_ra_supported_files(
        &self,
        path: impl AsRef<Path>,
    ) -> Result<RaSupportedFileImport> {
        let bytes = read_capture(path.as_ref()).await?;
        let mut capture: Capture = serde_json::from_slice(&bytes)
            .map_err(|_| invalid("Invalid supported-file capture JSON"))?;
        capture.validate()?;
        let observed_at = parse_capture_time(&capture.captured_at)?;
        let captured_at = format!("{observed_at:.9}");
        let capture_sha256 = hex::encode(Sha256::digest(&bytes));
        let game_id = i64::from(capture.game_id);
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let previous = sqlx::query!(
            "SELECT captured_at, capture_sha256 FROM ra_supported_file_captures WHERE game_id = ?",
            game_id
        )
        .fetch_optional(&mut *write)
        .await?;
        let updated = capture_updates(
            previous
                .as_ref()
                .map(|row| (row.captured_at.as_str(), row.capture_sha256.as_str())),
            observed_at,
            &capture_sha256,
        )?;
        if updated {
            sqlx::query!(
                "DELETE FROM ra_supported_file_captures WHERE game_id = ?",
                game_id
            )
            .execute(&mut *write)
            .await?;
            sqlx::query!(
                "INSERT INTO ra_supported_file_captures (game_id, captured_at, capture_sha256)
                 VALUES (?, ?, ?)",
                game_id,
                captured_at,
                capture_sha256
            )
            .execute(&mut *write)
            .await?;
            for file in &capture.response.results {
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
                    game_id,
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
                game_id: capture.game_id,
                source_url: capture.source_url,
                captured_at,
                capture_sha256,
            },
            received_files: capture.response.results.len(),
            updated,
        })
    }

    /// Read one captured game's files and provenance in the same snapshot.
    pub async fn ra_supported_files(&self, game_id: u32) -> Result<Option<RaSupportedFiles>> {
        if game_id == 0 {
            return Err(invalid("Expected a positive RetroAchievements game ID"));
        }
        let queried_id = i64::from(game_id);
        let mut read = self.pool.begin().await?;
        let source = sqlx::query!(
            "SELECT captured_at, capture_sha256 FROM ra_supported_file_captures WHERE game_id = ?",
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
            return Err(crate::Error::InvalidStoredValue(
                "Supported-file capture exceeded its file bound".into(),
            ));
        }
        let files = rows
            .into_iter()
            .map(|row| {
                let patch = match row.patch_url {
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
        read.commit().await?;
        Ok(Some(RaSupportedFiles {
            source: RaSupportedFileSource {
                game_id,
                source_url: source_url(game_id),
                captured_at: source.captured_at,
                capture_sha256: source.capture_sha256,
            },
            files,
        }))
    }
}

impl Capture {
    fn validate(&mut self) -> Result<()> {
        if self.format_version != 1
            || self.game_id == 0
            || self.status_code != 200
            || self.source_url != source_url(self.game_id)
        {
            return Err(invalid(
                "Expected format 1, HTTP 200, and the credential-free Supported Game Files API URL",
            ));
        }
        if self.response.results.len() != self.received_count || self.received_count > MAX_FILES {
            return Err(invalid("Invalid supported-file response count"));
        }
        let mut seen = HashSet::new();
        for file in &mut self.response.results {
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

fn source_url(game_id: u32) -> String {
    format!("https://retroachievements.org/API/API_GetGameHashes.php?i={game_id}")
}

fn is_rapatches_archive(url: &str) -> bool {
    // Recognize only the documented main-branch archive forms. The retained
    // reference is metadata and does not authorize fetching or following a redirect.
    let path = url
        .strip_prefix("https://github.com/RetroAchievements/RAPatches/raw/main/")
        .or_else(|| {
            url.strip_prefix("https://raw.githubusercontent.com/RetroAchievements/RAPatches/main/")
        });
    path.is_some_and(|path| {
        (path.ends_with(".zip") || path.ends_with(".7z"))
            && path.split('/').all(|segment| {
                !matches!(segment, "" | "." | "..")
                    && segment.split("%20").all(|part| {
                        part.bytes()
                            .all(|byte| byte.is_ascii_alphanumeric() || b"-._~+()".contains(&byte))
                    })
            })
    })
}

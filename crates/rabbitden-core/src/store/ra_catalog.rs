use crate::{Error, Library, Result};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::SqliteConnection;
use std::{collections::HashSet, path::Path};
use tokio::io::AsyncReadExt;

use super::ra_identity::NES_SYSTEM_ID;

const MAX_CAPTURE_BYTES: u64 = 256 * 1024;

/// Offline transcription of one complete RetroAchievements Supported Game Files page.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Capture {
    format_version: u32,
    system_id: u32,
    game_id: u32,
    title: String,
    captured_at: String,
    listed_hash_count: usize,
    hashes: Vec<CapturedHash>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CapturedHash {
    md5: String,
    labels: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaCaptureImport {
    pub system_id: u32,
    pub game_id: u32,
    pub source_url: String,
    pub captured_at: String,
    pub capture_sha256: String,
    pub hash_count: usize,
    pub updated: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaGameMatch {
    pub game_id: i64,
    pub title: String,
    pub source_url: String,
    pub captured_at: String,
    pub capture_sha256: String,
    pub labels: Vec<String>,
}

impl Library {
    /// Import an operator-supplied, complete snapshot for one NES game.
    pub async fn import_ra_capture(&self, path: impl AsRef<Path>) -> Result<RaCaptureImport> {
        let bytes = read_capture(path.as_ref()).await?;
        let capture_sha256 = hex::encode(Sha256::digest(&bytes));
        let mut capture: Capture =
            serde_json::from_slice(&bytes).map_err(|_| invalid("Invalid capture JSON"))?;
        capture.validate()?;

        let system_id = i64::from(capture.system_id);
        let game_id = i64::from(capture.game_id);
        let observed_at: Timestamp = capture
            .captured_at
            .parse()
            .map_err(|_| invalid("Invalid capture time"))?;
        if observed_at > Timestamp::now() {
            return Err(invalid("Capture time is in the future"));
        }
        let captured_at = format!("{observed_at:.9}");
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let existing = sqlx::query!(
            "SELECT captured_at, capture_sha256 FROM ra_catalog_captures WHERE system_id = ? AND game_id = ?",
            system_id,
            game_id,
        )
        .fetch_optional(&mut *write)
        .await?;
        let updated = match existing {
            Some(row) if row.capture_sha256 == capture_sha256 => false,
            existing => {
                if let Some(row) = existing {
                    let previous: Timestamp = row
                        .captured_at
                        .parse()
                        .map_err(|_| Error::InvalidStoredValue("Invalid RA capture time".into()))?;
                    if previous >= observed_at {
                        return Err(invalid(
                            "A different capture already exists at this time or later",
                        ));
                    }
                }
                capture
                    .replace(&mut write, &captured_at, &capture_sha256)
                    .await?;
                true
            }
        };
        write.commit().await?;
        Ok(RaCaptureImport {
            system_id: capture.system_id,
            game_id: capture.game_id,
            source_url: source_url(game_id),
            captured_at,
            capture_sha256,
            hash_count: capture.hashes.len(),
            updated,
        })
    }
}

impl Capture {
    fn validate(&mut self) -> Result<()> {
        if self.format_version != 1 || self.system_id != NES_SYSTEM_ID || self.game_id == 0 {
            return Err(invalid(
                "Expected format 1 and one NES/Famicom game with a positive ID",
            ));
        }
        if self.title.trim().is_empty()
            || self.title.len() > 512
            || self.title.chars().any(char::is_control)
            || self.hashes.is_empty()
            || self.hashes.len() != self.listed_hash_count
            || self.hashes.len() > 1024
        {
            return Err(invalid("Invalid title or hash count"));
        }
        let mut seen = HashSet::new();
        for hash in &mut self.hashes {
            hash.md5.make_ascii_lowercase();
            if hash.md5.len() != 32
                || !hash.md5.bytes().all(|byte| byte.is_ascii_hexdigit())
                || !seen.insert(hash.md5.as_str())
                || hash.labels.len() > 32
                || hash.labels.iter().any(|label| {
                    label.is_empty()
                        || label.len() > 64
                        || !label.bytes().all(|byte| {
                            byte.is_ascii_lowercase()
                                || byte.is_ascii_digit()
                                || byte == b'-'
                                || byte == b'_'
                        })
                })
            {
                return Err(invalid("Invalid or duplicate hash, or invalid label"));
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
        let game_id = i64::from(self.game_id);
        sqlx::query!(
            "DELETE FROM ra_catalog_captures WHERE system_id = ? AND game_id = ?",
            system_id,
            game_id,
        )
        .execute(&mut *write)
        .await?;
        sqlx::query!(
            "INSERT INTO ra_catalog_captures (system_id, game_id, title, captured_at, capture_sha256)
             VALUES (?, ?, ?, ?, ?)",
            system_id, game_id, self.title, captured_at, capture_sha256,
        )
        .execute(&mut *write)
        .await?;
        for hash in &self.hashes {
            let labels = serde_json::to_string(&hash.labels)?;
            sqlx::query!(
                "INSERT INTO ra_catalog_hashes (system_id, game_id, ra_hash, labels) VALUES (?, ?, ?, ?)",
                system_id, game_id, hash.md5, labels,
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
) -> Result<Vec<(RaGameMatch, bool)>> {
    sqlx::query!(
        r#"SELECT g.game_id, g.title, g.captured_at, g.capture_sha256, h.labels,
                (NOT EXISTS (SELECT 1 FROM json_each(h.labels) WHERE value = 'main')
                 AND EXISTS (
                     SELECT 1 FROM ra_catalog_hashes sibling, json_each(sibling.labels)
                     WHERE sibling.system_id = h.system_id AND sibling.game_id = h.game_id
                       AND value = 'main'
                 )) AS "alternate!: bool"
         FROM ra_catalog_hashes h JOIN ra_catalog_captures g USING (system_id, game_id)
         WHERE h.system_id = ? AND h.ra_hash = ? ORDER BY h.game_id LIMIT 2"#,
        system_id,
        ra_hash,
    )
    .fetch_all(read)
    .await?
    .into_iter()
    .map(|row| {
        Ok((
            RaGameMatch {
                game_id: row.game_id,
                title: row.title,
                source_url: source_url(row.game_id),
                captured_at: row.captured_at,
                capture_sha256: row.capture_sha256,
                labels: serde_json::from_str(&row.labels)?,
            },
            row.alternate,
        ))
    })
    .collect()
}

fn source_url(game_id: i64) -> String {
    format!("https://retroachievements.org/game/{game_id}/hashes")
}

fn invalid(reason: &'static str) -> Error {
    Error::InvalidRaCapture(reason)
}

async fn read_capture(path: &Path) -> Result<Vec<u8>> {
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
        .take(MAX_CAPTURE_BYTES + 1)
        .read_to_end(&mut bytes)
        .await
        .map_err(io)?;
    if bytes.len() as u64 > MAX_CAPTURE_BYTES {
        return Err(invalid("The capture exceeds 256 KiB"));
    }
    Ok(bytes)
}

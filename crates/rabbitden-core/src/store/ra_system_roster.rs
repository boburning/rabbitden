use super::ra_catalog::{
    capture_updates, invalid, parse_capture_time, read_capture, valid_game_title,
};
use crate::{Library, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

const ENDPOINT: &str = "https://retroachievements.org/API/API_GetConsoleIDs.php";

fn unfiltered_source(url: &str) -> bool {
    matches!(
        url.strip_prefix(ENDPOINT),
        Some("" | "?a=0" | "?g=0" | "?a=0&g=0" | "?g=0&a=0")
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Capture {
    format_version: u32,
    source_url: String,
    captured_at: String,
    status_code: u16,
    record_count: usize,
    response: Vec<ProviderSystem>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ProviderSystem {
    #[serde(rename = "ID")]
    id: u32,
    name: String,
    active: bool,
    is_game_system: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RaSystemRosterEntry {
    pub id: u32,
    pub name: String,
    pub active: bool,
    pub is_game_system: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaSystemRoster {
    pub source_url: String,
    pub captured_at: String,
    pub capture_sha256: String,
    pub systems: Vec<RaSystemRosterEntry>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaSystemRosterImport {
    pub updated: bool,
    pub roster: RaSystemRoster,
}

impl Library {
    /// Read the latest accepted system roster from the workspace.
    pub async fn ra_system_roster(&self) -> Result<Option<RaSystemRoster>> {
        let saved = sqlx::query!(
            "SELECT source_url, captured_at, capture_sha256, systems FROM ra_system_roster WHERE id = 1"
        )
        .fetch_optional(&self.pool)
        .await?;
        saved
            .map(|row| {
                Ok(RaSystemRoster {
                    source_url: row.source_url,
                    captured_at: row.captured_at,
                    capture_sha256: row.capture_sha256,
                    systems: serde_json::from_str(&row.systems)?,
                })
            })
            .transpose()
    }

    /// Import the complete, unfiltered roster from a saved RetroAchievements response.
    pub async fn import_ra_system_roster(
        &self,
        path: impl AsRef<Path>,
    ) -> Result<RaSystemRosterImport> {
        let bytes = read_capture(path.as_ref()).await?;
        let malformed = || invalid("Invalid system roster capture JSON");
        let shape: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| malformed())?;
        if !shape
            .get("response")
            .and_then(serde_json::Value::as_array)
            .is_some_and(|rows| rows.iter().all(serde_json::Value::is_object))
        {
            return Err(malformed());
        }
        let capture: Capture = serde_json::from_slice(&bytes).map_err(|_| malformed())?;
        if capture.format_version != 1
            || capture.status_code != 200
            || !unfiltered_source(&capture.source_url)
            || capture.record_count != capture.response.len()
            || capture.response.is_empty()
        {
            return Err(invalid(
                "Expected a complete, successful, unfiltered system roster capture",
            ));
        }
        let observed_at = parse_capture_time(&capture.captured_at)?;
        let captured_at = format!("{observed_at:.9}");
        let capture_sha256 = hex::encode(Sha256::digest(&bytes));
        let mut systems: Vec<_> = capture
            .response
            .into_iter()
            .map(|row| RaSystemRosterEntry {
                id: row.id,
                name: row.name,
                active: row.active,
                is_game_system: row.is_game_system,
            })
            .collect();
        systems.sort_unstable_by_key(|row| row.id);
        if systems.iter().any(|row| !valid_game_title(&row.name))
            || systems.windows(2).any(|pair| pair[0].id == pair[1].id)
        {
            return Err(invalid(
                "The system roster contains an invalid name or repeated system ID",
            ));
        }
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let existing =
            sqlx::query!("SELECT captured_at, capture_sha256 FROM ra_system_roster WHERE id = 1")
                .fetch_optional(&mut *write)
                .await?;
        let updated = capture_updates(
            existing
                .as_ref()
                .map(|row| (row.captured_at.as_str(), row.capture_sha256.as_str())),
            observed_at,
            &capture_sha256,
        )?;
        if updated {
            let systems_json = serde_json::to_string(&systems)?;
            sqlx::query!(
                "INSERT INTO ra_system_roster (id, source_url, captured_at, capture_sha256, systems)
                 VALUES (1, ?, ?, ?, ?)
                 ON CONFLICT (id) DO UPDATE SET source_url = excluded.source_url,
                     captured_at = excluded.captured_at, capture_sha256 = excluded.capture_sha256,
                     systems = excluded.systems",
                capture.source_url,
                captured_at,
                capture_sha256,
                systems_json,
            )
            .execute(&mut *write)
            .await?;
        }
        write.commit().await?;
        Ok(RaSystemRosterImport {
            updated,
            roster: RaSystemRoster {
                source_url: capture.source_url,
                captured_at,
                capture_sha256,
                systems,
            },
        })
    }
}

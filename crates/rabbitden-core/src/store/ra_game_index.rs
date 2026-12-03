use super::{
    ra_catalog::{
        capture_updates, invalid, normalize_ra_hash, parse_capture_time, read_capture,
        valid_game_title,
    },
    ra_identity::interpret,
};
use crate::{Error, Library, RaIdentity, RaIdentityState, Result};
use jiff::{Timestamp, civil::DateTime};
use serde::{Deserialize, Deserializer, Serialize, de};
use sha2::{Digest, Sha256};
use sqlx::SqliteConnection;
use std::{collections::HashSet, path::Path};

const MAX_GAMES: usize = 50;
const GAME_LIST_URL: &str = "https://retroachievements.org/API/API_GetGameList.php";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct IndexCapture {
    format_version: u32,
    system_id: u32,
    offset: u32,
    requested_count: u16,
    received_count: usize,
    status_code: u16,
    source_url: String,
    captured_at: String,
    response: Vec<IndexedGame>,
}

// Use the Web API's response field names. Additional upstream fields are not retained.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "PascalCase")]
struct IndexedGame {
    #[serde(rename = "ID", deserialize_with = "api_number")]
    id: u32,
    #[serde(rename = "ConsoleID", deserialize_with = "api_number")]
    console_id: u32,
    title: String,
    #[serde(deserialize_with = "api_number")]
    num_achievements: u32,
    #[serde(deserialize_with = "Option::deserialize")]
    date_modified: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    image_icon: Option<String>,
    hashes: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaGameIndexImport {
    pub system_id: u32,
    pub updated_games: usize,
    pub received_games: usize,
    pub captured_at: String,
    pub source_url: String,
    pub capture_sha256: String,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaGameOwnership {
    pub identity: RaIdentity,
    pub ownership: RaOwnerState,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RaOwnerState {
    HashUnavailable,
    Unknown,
    MultipleGames,
    Matched { game: RaGameOwner },
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaGameOwner {
    pub game_id: u32,
    pub title: String,
    pub published_achievements: u32,
    pub achievements_modified_at: Option<String>,
    pub icon_path: Option<String>,
    pub source_url: String,
    pub captured_at: String,
    pub capture_sha256: String,
}

impl Library {
    /// Import a single captured Web API system-index page. Rows absent from the page stay cached.
    pub async fn import_ra_game_index(&self, path: impl AsRef<Path>) -> Result<RaGameIndexImport> {
        let bytes = read_capture(path.as_ref()).await?;
        let digest = hex::encode(Sha256::digest(&bytes));
        let mut capture: IndexCapture = serde_json::from_slice(&bytes)
            .map_err(|_| invalid("Invalid game index capture JSON"))?;
        capture.validate()?;
        let captured = parse_capture_time(&capture.captured_at)?;
        let captured_at = format!("{captured:.9}");
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let mut updated_games = 0;
        for game in &capture.response {
            if apply_game(
                &mut write,
                game,
                &capture.source_url,
                captured,
                &captured_at,
                &digest,
            )
            .await?
            {
                updated_games += 1;
            }
        }
        write.commit().await?;
        Ok(RaGameIndexImport {
            system_id: capture.system_id,
            source_url: capture.source_url,
            captured_at,
            capture_sha256: digest,
            received_games: capture.response.len(),
            updated_games,
        })
    }

    /// Report a saved copy's indexed owning game and its separate public listing result.
    pub async fn ra_game_ownership(
        &self,
        copy_id: &str,
        system_id: u32,
    ) -> Result<RaGameOwnership> {
        let mut read = self.pool.begin().await?;
        let identity = interpret(&mut read, copy_id, system_id).await?;
        let ownership = match (&identity.state, &identity.observation) {
            (
                RaIdentityState::Unknown
                | RaIdentityState::MultipleListings
                | RaIdentityState::ListedCompatible { .. },
                Some(observation),
            ) => find_owner(&mut read, system_id, &observation.ra_hash).await?,
            _ => RaOwnerState::HashUnavailable,
        };
        read.commit().await?;
        Ok(RaGameOwnership {
            identity,
            ownership,
        })
    }
}

impl IndexCapture {
    fn validate(&mut self) -> Result<()> {
        let count = usize::from(self.requested_count);
        if self.format_version != 1
            || self.system_id == 0
            || self.status_code != 200
            || !(1..=MAX_GAMES).contains(&count)
            || self.response.len() > count
            || self.response.len() != self.received_count
        {
            return Err(invalid(
                "Expected one successful, bounded system index page",
            ));
        }
        let expected_url = format!(
            "{GAME_LIST_URL}?i={}&h=1&o={}&c={}",
            self.system_id, self.offset, self.requested_count
        );
        if self.source_url != expected_url {
            return Err(invalid(
                "Use the credential-free game index URL for this page",
            ));
        }
        let mut ids = HashSet::new();
        for game in &mut self.response {
            if game.console_id != self.system_id || game.id == 0 || !ids.insert(game.id) {
                return Err(invalid("Unexpected system or invalid or duplicate game ID"));
            }
            game.validate()?;
        }
        Ok(())
    }
}

impl IndexedGame {
    fn validate(&mut self) -> Result<()> {
        if self.image_icon.as_deref() == Some("") {
            self.image_icon = None;
        }
        if !valid_game_title(&self.title) {
            return Err(invalid("Invalid game title"));
        }
        self.date_modified = self
            .date_modified
            .take()
            .filter(|date| !date.is_empty())
            .map(|date| {
                date.parse::<DateTime>()
                    .map(|date| date.to_string())
                    .map_err(|_| invalid("Invalid achievement modification date"))
            })
            .transpose()?;
        if self
            .image_icon
            .as_deref()
            .is_some_and(|path| !valid_icon_path(path))
        {
            return Err(invalid("Invalid icon path"));
        }
        let mut seen = HashSet::new();
        for hash in &mut self.hashes {
            if !normalize_ra_hash(hash) || !seen.insert(hash.as_str()) {
                return Err(invalid("Invalid or duplicate game hash"));
            }
        }
        self.hashes.sort_unstable();
        Ok(())
    }
}

fn api_number<'de, D: Deserializer<'de>>(deserializer: D) -> std::result::Result<u32, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Number {
        Integer(u32),
        Decimal(String),
    }
    match Number::deserialize(deserializer)? {
        Number::Integer(value) => Ok(value),
        Number::Decimal(value) if value.bytes().all(|byte| byte.is_ascii_digit()) => {
            value.parse().map_err(de::Error::custom)
        }
        _ => Err(de::Error::custom("expected an unsigned game index number")),
    }
}

fn valid_icon_path(path: &str) -> bool {
    let Some(file) = path.strip_prefix("/Images/") else {
        return false;
    };
    !file.is_empty()
        && file.len() <= 128
        && !matches!(file, "." | "..")
        && file
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
}

async fn apply_game(
    write: &mut SqliteConnection,
    game: &IndexedGame,
    source_url: &str,
    captured: Timestamp,
    captured_at: &str,
    digest: &str,
) -> Result<bool> {
    let system_id = i64::from(game.console_id);
    let game_id = i64::from(game.id);
    let published = i64::from(game.num_achievements);
    let row_sha256 = hex::encode(Sha256::digest(serde_json::to_vec(game)?));
    let existing = sqlx::query!(
        "SELECT captured_at, capture_sha256, row_sha256
         FROM ra_game_index WHERE system_id = ? AND game_id = ?",
        system_id,
        game_id,
    )
    .fetch_optional(&mut *write)
    .await?;
    // Overlapping pages can share a timestamp and game without sharing the page digest.
    if existing
        .as_ref()
        .is_some_and(|row| row.captured_at == captured_at && row.row_sha256 == row_sha256)
    {
        return Ok(false);
    }
    if !capture_updates(
        existing
            .as_ref()
            .map(|row| (row.captured_at.as_str(), row.capture_sha256.as_str())),
        captured,
        digest,
    )? {
        return Ok(false);
    }
    sqlx::query!(
        "DELETE FROM ra_game_index WHERE system_id = ? AND game_id = ?",
        system_id,
        game_id,
    )
    .execute(&mut *write)
    .await?;
    sqlx::query!(
        "INSERT INTO ra_game_index
         (system_id, game_id, title, published_achievements, achievements_modified_at,
          icon_path, source_url, captured_at, capture_sha256, row_sha256)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        system_id,
        game_id,
        game.title,
        published,
        game.date_modified,
        game.image_icon,
        source_url,
        captured_at,
        digest,
        row_sha256,
    )
    .execute(&mut *write)
    .await?;
    for hash in &game.hashes {
        sqlx::query!(
            "INSERT INTO ra_game_index_hashes (system_id, game_id, ra_hash) VALUES (?, ?, ?)",
            system_id,
            game_id,
            hash,
        )
        .execute(&mut *write)
        .await?;
    }
    Ok(true)
}

async fn find_owner(
    read: &mut SqliteConnection,
    system_id: u32,
    hash: &str,
) -> Result<RaOwnerState> {
    let system = i64::from(system_id);
    let mut owners = sqlx::query!(
        "SELECT g.game_id, g.title, g.published_achievements, g.achievements_modified_at,
                g.icon_path, g.source_url, g.captured_at, g.capture_sha256
         FROM ra_game_index_hashes h JOIN ra_game_index g USING (system_id, game_id)
         WHERE h.system_id = ? AND h.ra_hash = ? ORDER BY h.game_id LIMIT 2",
        system,
        hash,
    )
    .fetch_all(read)
    .await?;
    if owners.len() > 1 {
        return Ok(RaOwnerState::MultipleGames);
    }
    let Some(owner) = owners.pop() else {
        return Ok(RaOwnerState::Unknown);
    };
    let game_id = u32::try_from(owner.game_id)
        .map_err(|_| Error::InvalidStoredValue("Invalid RA game ID".into()))?;
    let published_achievements = u32::try_from(owner.published_achievements)
        .map_err(|_| Error::InvalidStoredValue("Invalid RA achievement count".into()))?;
    Ok(RaOwnerState::Matched {
        game: RaGameOwner {
            game_id,
            title: owner.title,
            published_achievements,
            achievements_modified_at: owner.achievements_modified_at,
            icon_path: owner.icon_path,
            source_url: owner.source_url,
            captured_at: owner.captured_at,
            capture_sha256: owner.capture_sha256,
        },
    })
}

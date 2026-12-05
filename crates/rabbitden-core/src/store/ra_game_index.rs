#[cfg(feature = "ra-public-html")]
use super::ra_library_game_membership::read_membership;
use super::{
    ra_catalog::{
        RaCatalogSourceKind, invalid, normalize_ra_hash, parse_capture_time, read_capture,
        require_capture_advances, valid_game_title,
    },
    ra_game_sets::{RaGameSets, read_game_sets},
    ra_identity::interpret,
};
use crate::{Error, Library, RaIdentity, RaIdentityState, Result};
use jiff::{Timestamp, civil::DateTime};
use serde::{Deserialize, Deserializer, Serialize, de};
use sha2::{Digest, Sha256};
use sqlx::SqliteConnection;
use std::{collections::HashSet, path::Path};
#[cfg(feature = "ra-web-api")]
use {
    super::ra_catalog::MAX_CAPTURE_BYTES,
    crate::{
        LibraryLocation, RaWebApiFailure, ra_credentials::RaCredentialStore, ra_web_api::RaWebApi,
    },
};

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

#[derive(Clone, Copy)]
struct GameIndexPage {
    system_id: u32,
    offset: u32,
    count: u16,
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
    pub source_kind: RaCatalogSourceKind,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaGameOwnership {
    pub identity: RaIdentity,
    pub ownership: RaOwnerState,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaCopyGameSets {
    #[serde(flatten)]
    pub game_ownership: RaGameOwnership,
    pub catalog: Option<RaGameSets>,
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
    pub source_kind: RaCatalogSourceKind,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RaSavedGameSource {
    GameIndex {
        capture_kind: RaCatalogSourceKind,
        published_achievements: u32,
    },
    SavedLibraryPage,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaSavedGame {
    pub game_id: u32,
    pub title: String,
    pub source_url: String,
    pub captured_at: String,
    pub capture_sha256: String,
    pub source: RaSavedGameSource,
}

struct GameIndexRow {
    game_id: i64,
    title: String,
    published_achievements: i64,
    achievements_modified_at: Option<String>,
    icon_path: Option<String>,
    source_url: String,
    captured_at: String,
    capture_sha256: String,
    source_kind: String,
}

impl TryFrom<GameIndexRow> for RaGameOwner {
    type Error = Error;

    fn try_from(row: GameIndexRow) -> Result<Self> {
        Ok(Self {
            game_id: u32::try_from(row.game_id)
                .map_err(|_| Error::InvalidStoredValue("Invalid RA game ID".into()))?,
            title: row.title,
            published_achievements: u32::try_from(row.published_achievements)
                .map_err(|_| Error::InvalidStoredValue("Invalid RA achievement count".into()))?,
            achievements_modified_at: row.achievements_modified_at,
            icon_path: row.icon_path,
            source_url: row.source_url,
            captured_at: row.captured_at,
            capture_sha256: row.capture_sha256,
            source_kind: RaCatalogSourceKind::from_stored(&row.source_kind)?,
        })
    }
}

#[cfg(feature = "ra-web-api")]
impl LibraryLocation {
    /// Fetch one bounded RetroAchievements system-index page with the local API key.
    pub async fn refresh_ra_game_index(
        &self,
        api: &RaWebApi,
        system_id: u32,
        offset: u32,
        count: u16,
    ) -> Result<RaGameIndexImport> {
        let page = GameIndexPage {
            system_id,
            offset,
            count,
        };
        page.validate()?;
        let key = RaCredentialStore::for_workspace(self)?
            .load_web_api_key()
            .await?;
        let key = std::str::from_utf8(&key)
            .map_err(|_| Error::InvalidCredentialInput("Replace the locally stored Web API key"))?;
        self.open()
            .await?
            .request_game_index(page, api, &page.source_url(), key)
            .await
    }
}

impl Library {
    /// Import a single captured Web API system-index page. Rows absent from the page stay cached.
    pub async fn import_ra_game_index(&self, path: impl AsRef<Path>) -> Result<RaGameIndexImport> {
        let bytes = read_capture(path.as_ref()).await?;
        let mut capture: IndexCapture = serde_json::from_slice(&bytes)
            .map_err(|_| invalid("Invalid game index capture JSON"))?;
        let page = capture.validate()?;
        let captured = parse_capture_time(&capture.captured_at)?;
        self.publish_game_index(
            page,
            &capture.response,
            captured,
            hex::encode(Sha256::digest(&bytes)),
            RaCatalogSourceKind::OfflineCapture,
        )
        .await
    }

    #[cfg(feature = "ra-web-api")]
    async fn request_game_index(
        &self,
        page: GameIndexPage,
        api: &RaWebApi,
        url: &str,
        key: &str,
    ) -> Result<RaGameIndexImport> {
        let started = Timestamp::now();
        let bytes = api.get(url, key, MAX_CAPTURE_BYTES).await?;
        let document: Vec<serde_json::Value> =
            serde_json::from_slice(&bytes).map_err(|_| RaWebApiFailure::InvalidResponse)?;
        if !document.iter().all(serde_json::Value::is_object) {
            return Err(RaWebApiFailure::InvalidResponse.into());
        }
        let mut games: Vec<IndexedGame> =
            serde_json::from_slice(&bytes).map_err(|_| RaWebApiFailure::InvalidResponse)?;
        page.validate_games(&mut games)
            .map_err(|_| RaWebApiFailure::InvalidResponse)?;
        if games.iter().any(|game| game.contains_key(key)) {
            return Err(RaWebApiFailure::InvalidResponse.into());
        }
        self.publish_game_index(
            page,
            &games,
            started,
            hex::encode(Sha256::digest(&bytes)),
            RaCatalogSourceKind::WebApi,
        )
        .await
    }

    async fn publish_game_index(
        &self,
        page: GameIndexPage,
        games: &[IndexedGame],
        captured: Timestamp,
        digest: String,
        source_kind: RaCatalogSourceKind,
    ) -> Result<RaGameIndexImport> {
        let captured_at = format!("{captured:.9}");
        let source_url = page.source_url();
        let provenance = IndexProvenance {
            url: &source_url,
            captured,
            captured_at: &captured_at,
            digest: &digest,
            kind: source_kind,
        };
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let mut updated_games = 0;
        for game in games {
            if apply_game(&mut write, game, &provenance).await? {
                updated_games += 1;
            }
        }
        write.commit().await?;
        Ok(RaGameIndexImport {
            system_id: page.system_id,
            source_url,
            captured_at,
            capture_sha256: digest,
            source_kind,
            received_games: games.len(),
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
        let ownership = read_game_ownership(&mut read, copy_id, system_id).await?;
        read.commit().await?;
        Ok(ownership)
    }

    /// Resolve the canonical game page from a saved index entry or a retained public game page.
    pub async fn ra_saved_game(&self, game_id: u32) -> Result<Option<RaSavedGame>> {
        if game_id == 0 {
            return Err(Error::InvalidLibraryPage(
                "Choose a positive RetroAchievements game ID",
            ));
        }
        let stored_id = i64::from(game_id);
        let mut read = self.pool.begin().await?;
        let mut matches = sqlx::query_as!(
            GameIndexRow,
            "SELECT game_id, title, published_achievements, achievements_modified_at,
                    icon_path, source_url, captured_at, capture_sha256, source_kind
             FROM ra_game_index WHERE game_id = ? ORDER BY system_id LIMIT 2",
            stored_id,
        )
        .fetch_all(&mut *read)
        .await?;
        if matches.len() > 1 {
            return Err(Error::InvalidStoredValue(
                "The saved game index lists this RetroAchievements game on multiple systems".into(),
            ));
        }
        let indexed = matches.pop().map(RaGameOwner::try_from).transpose()?;
        let game = indexed.map(|game| RaSavedGame {
            game_id: game.game_id,
            title: game.title,
            source_url: game.source_url,
            captured_at: game.captured_at,
            capture_sha256: game.capture_sha256,
            source: RaSavedGameSource::GameIndex {
                capture_kind: game.source_kind,
                published_achievements: game.published_achievements,
            },
        });
        #[cfg(feature = "ra-public-html")]
        let game = match game {
            Some(game) => Some(game),
            None => read_membership(&mut read, game_id)
                .await?
                .map(|saved| RaSavedGame {
                    game_id: saved.game_id,
                    title: saved.title,
                    source_url: saved.source_url,
                    captured_at: saved.captured_at,
                    capture_sha256: saved.page_sha256,
                    source: RaSavedGameSource::SavedLibraryPage,
                }),
        };
        read.commit().await?;
        Ok(game)
    }

    /// Read only the catalog of the game that owns the copy's saved hash.
    pub async fn ra_copy_game_sets(&self, copy_id: &str, system_id: u32) -> Result<RaCopyGameSets> {
        let mut read = self.pool.begin().await?;
        let game_ownership = read_game_ownership(&mut read, copy_id, system_id).await?;
        let catalog = match &game_ownership.ownership {
            RaOwnerState::Matched { game } => read_game_sets(&mut read, game.game_id).await?,
            _ => None,
        };
        read.commit().await?;
        Ok(RaCopyGameSets {
            game_ownership,
            catalog,
        })
    }
}

pub(super) async fn read_game_ownership(
    read: &mut SqliteConnection,
    copy_id: &str,
    system_id: u32,
) -> Result<RaGameOwnership> {
    let identity = interpret(read, copy_id, system_id).await?;
    let ownership = match (&identity.state, &identity.observation) {
        (
            RaIdentityState::Unknown
            | RaIdentityState::MultipleListings
            | RaIdentityState::ListedCompatible { .. },
            Some(observation),
        ) => find_owner(read, system_id, &observation.ra_hash).await?,
        _ => RaOwnerState::HashUnavailable,
    };
    Ok(RaGameOwnership {
        identity,
        ownership,
    })
}

impl IndexCapture {
    fn validate(&mut self) -> Result<GameIndexPage> {
        let page = GameIndexPage {
            system_id: self.system_id,
            offset: self.offset,
            count: self.requested_count,
        };
        page.validate()?;
        if self.format_version != 1
            || self.status_code != 200
            || self.response.len() != self.received_count
        {
            return Err(invalid(
                "Expected one successful, bounded system index page",
            ));
        }
        if self.source_url != page.source_url() {
            return Err(invalid(
                "Use the credential-free game index URL for this page",
            ));
        }
        page.validate_games(&mut self.response)?;
        Ok(page)
    }
}

impl GameIndexPage {
    fn source_url(self) -> String {
        format!(
            "{GAME_LIST_URL}?i={}&h=1&o={}&c={}",
            self.system_id, self.offset, self.count
        )
    }

    fn validate(self) -> Result<()> {
        if self.system_id == 0 || !(1..=MAX_GAMES).contains(&usize::from(self.count)) {
            return Err(Error::InvalidRaIndexPage);
        }
        Ok(())
    }

    fn validate_games(self, games: &mut [IndexedGame]) -> Result<()> {
        if games.len() > usize::from(self.count) {
            return Err(invalid(
                "The system index returned more games than requested",
            ));
        }
        let mut ids = HashSet::new();
        for game in games {
            if game.console_id != self.system_id || game.id == 0 || !ids.insert(game.id) {
                return Err(invalid("Unexpected system or invalid or duplicate game ID"));
            }
            game.validate()?;
        }
        Ok(())
    }
}

impl IndexedGame {
    #[cfg(feature = "ra-web-api")]
    fn contains_key(&self, key: &str) -> bool {
        std::iter::once(self.title.as_str())
            .chain(self.image_icon.as_deref())
            .chain(self.date_modified.as_deref())
            .chain(self.hashes.iter().map(String::as_str))
            .any(|value| {
                value
                    .as_bytes()
                    .windows(key.len())
                    .any(|part| part.eq_ignore_ascii_case(key.as_bytes()))
            })
    }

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

struct IndexProvenance<'a> {
    url: &'a str,
    captured: Timestamp,
    captured_at: &'a str,
    digest: &'a str,
    kind: RaCatalogSourceKind,
}

async fn apply_game(
    write: &mut SqliteConnection,
    game: &IndexedGame,
    source: &IndexProvenance<'_>,
) -> Result<bool> {
    let system_id = i64::from(game.console_id);
    let game_id = i64::from(game.id);
    let published = i64::from(game.num_achievements);
    let row_sha256 = hex::encode(Sha256::digest(serde_json::to_vec(game)?));
    let source_kind = source.kind.name();
    let existing = sqlx::query!(
        "SELECT captured_at, capture_sha256, row_sha256, source_kind
         FROM ra_game_index WHERE system_id = ? AND game_id = ?",
        system_id,
        game_id,
    )
    .fetch_optional(&mut *write)
    .await?;
    if let Some(row) = existing {
        // Overlapping captures can share a timestamp and game without sharing the page digest.
        if row.source_kind == source_kind
            && (row.captured_at == source.captured_at && row.row_sha256 == row_sha256
                || source.kind == RaCatalogSourceKind::OfflineCapture
                    && row.capture_sha256 == source.digest)
        {
            return Ok(false);
        }
        require_capture_advances(&row.captured_at, source.captured)?;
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
          icon_path, source_url, captured_at, capture_sha256, row_sha256, source_kind)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        system_id,
        game_id,
        game.title,
        published,
        game.date_modified,
        game.image_icon,
        source.url,
        source.captured_at,
        source.digest,
        row_sha256,
        source_kind,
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
    let mut owners = sqlx::query_as!(
        GameIndexRow,
        "SELECT g.game_id, g.title, g.published_achievements, g.achievements_modified_at,
                g.icon_path, g.source_url, g.captured_at, g.capture_sha256, g.source_kind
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
    Ok(RaOwnerState::Matched {
        game: owner.try_into()?,
    })
}

#[cfg(all(test, feature = "ra-web-api"))]
#[path = "ra_game_index_tests.rs"]
mod tests;

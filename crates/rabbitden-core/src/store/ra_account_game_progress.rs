use super::ra_account_profile::{normalize_ulid, valid_display_name};
use crate::{Error, Library, Result};
use jiff::Timestamp;
use serde::Serialize;
use sqlx::SqliteConnection;
#[cfg(feature = "ra-web-api")]
use {
    super::ra_catalog::{MAX_CAPTURE_BYTES, require_capture_advances},
    crate::{
        LibraryLocation, RaWebApiFailure, ra_credentials::RaCredentialStore, ra_web_api::RaWebApi,
    },
    serde::Deserialize,
    sha2::{Digest, Sha256},
};

mod achievement_details;
mod goal_snapshot;
mod set_coverage;
#[cfg(feature = "ra-web-api")]
use achievement_details::WebAchievements;
pub use achievement_details::{
    RaAchievementProgress, RaAchievementProgressEntry, RaAchievementProgressFilter,
    RaAchievementProgressPage, RaAchievementProgressPageState, RaAchievementProgressSource,
    RaAchievementProgressState, RaAchievementType,
};
pub(super) use goal_snapshot::GoalProgressEntry;
use goal_snapshot::read_goal_progress_snapshot;
pub(super) use set_coverage::{QualifiedSetProgress, qualify_saved_set_progress};
pub use set_coverage::{
    RaSavedCopySetProgress, RaSavedCopySetProgressState, RaSavedGameSetProgress,
    RaSavedGameSetProgressCatalog, RaSavedSetProgress, RaSavedSetProgressEvidence,
    RaSavedSetProgressGap, RaSavedSetProgressState,
};

const PROGRESS_URL: &str = "https://retroachievements.org/API/API_GetGameInfoAndUserProgress.php";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum RaOfficialAwardKind {
    Mastered,
    Completed,
    BeatenHardcore,
    BeatenCasual,
}

impl RaOfficialAwardKind {
    fn from_source(kind: &str) -> Option<Self> {
        match kind {
            "mastered" => Some(Self::Mastered),
            "completed" => Some(Self::Completed),
            "beaten-hardcore" => Some(Self::BeatenHardcore),
            "beaten-softcore" => Some(Self::BeatenCasual),
            _ => None,
        }
    }

    #[cfg(feature = "ra-web-api")]
    fn source_name(self) -> &'static str {
        match self {
            Self::Mastered => "mastered",
            Self::Completed => "completed",
            Self::BeatenHardcore => "beaten-hardcore",
            Self::BeatenCasual => "beaten-softcore",
        }
    }
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaOfficialAward {
    pub kind: RaOfficialAwardKind,
    pub awarded_at: String,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaAccountGameProgress {
    pub account_ulid: String,
    pub game_id: u32,
    pub system_id: u32,
    pub title: String,
    pub published_achievements: u32,
    pub unlocked_achievements: u32,
    pub hardcore_unlocks: u32,
    pub highest_award: Option<RaOfficialAward>,
    pub source_url: String,
    pub fetched_at: String,
    pub response_sha256: String,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaSelectedGameProgress {
    pub account_ulid: String,
    pub display_name: String,
    pub progress: Option<RaAccountGameProgress>,
}

#[cfg(feature = "ra-web-api")]
#[derive(Deserialize)]
struct WebGameProgress {
    #[serde(rename = "ID")]
    game_id: u32,
    #[serde(rename = "Title")]
    title: String,
    #[serde(rename = "ConsoleID")]
    system_id: u32,
    #[serde(rename = "NumAchievements")]
    published_achievements: u32,
    #[serde(rename = "NumAwardedToUser")]
    unlocked_achievements: u32,
    #[serde(rename = "NumAwardedToUserHardcore")]
    hardcore_unlocks: u32,
    #[serde(rename = "HighestAwardKind", deserialize_with = "Option::deserialize")]
    award_kind: Option<String>,
    #[serde(rename = "HighestAwardDate", deserialize_with = "Option::deserialize")]
    awarded_at: Option<String>,
    #[serde(rename = "Achievements")]
    achievements: WebAchievements,
}

#[cfg(feature = "ra-web-api")]
impl LibraryLocation {
    /// Refresh one account-game snapshot with the selected workspace's Web API key.
    pub async fn refresh_ra_account_game_progress(
        &self,
        api: &RaWebApi,
        account_ulid: &str,
        game_id: u32,
    ) -> Result<RaAccountGameProgress> {
        let account_ulid = validate_scope(account_ulid, game_id)?;
        let key = RaCredentialStore::for_workspace(self)?
            .load_web_api_key()
            .await?;
        let key = std::str::from_utf8(&key)
            .map_err(|_| Error::InvalidCredentialInput("Replace the locally stored Web API key"))?;
        self.open()
            .await?
            .request_account_game_progress(&account_ulid, game_id, api, PROGRESS_URL, key)
            .await
    }
}

impl Library {
    /// Read a saved server-reported snapshot without reaching the Web API.
    pub async fn ra_account_game_progress(
        &self,
        account_ulid: &str,
        game_id: u32,
    ) -> Result<Option<RaAccountGameProgress>> {
        let account_ulid = validate_scope(account_ulid, game_id)?;
        let mut connection = self.pool.acquire().await?;
        read_game_progress(&mut connection, account_ulid, game_id).await
    }

    /// Read the workspace selection and its saved progress from one snapshot.
    pub async fn selected_ra_account_game_progress(
        &self,
        game_id: u32,
    ) -> Result<Option<RaAccountGameProgress>> {
        let selected = self.ra_saved_game_progress(game_id).await?.ok_or(
            Error::InvalidRaAccountIdentifier(
                "Select a saved RetroAchievements profile or specify an account ULID",
            ),
        )?;
        Ok(selected.progress)
    }

    /// Read the local account display details and any saved progress together.
    pub async fn ra_saved_game_progress(
        &self,
        game_id: u32,
    ) -> Result<Option<RaSelectedGameProgress>> {
        validate_game_id(game_id)?;
        let mut read = self.pool.begin().await?;
        let selected = sqlx::query!(
            "SELECT profiles.account_ulid, profiles.display_name
             FROM ra_account_selection AS selection
             JOIN ra_account_profiles AS profiles ON profiles.account_ulid = selection.account_ulid
             WHERE selection.singleton = 1"
        )
        .fetch_optional(&mut *read)
        .await?;
        let Some(selected) = selected else {
            return Ok(None);
        };
        if normalize_ulid(&selected.account_ulid).as_deref() != Some(selected.account_ulid.as_str())
            || !valid_display_name(&selected.display_name)
        {
            return Err(Error::InvalidStoredValue(
                "Invalid selected RetroAchievements profile".into(),
            ));
        }
        let progress =
            read_game_progress(&mut read, selected.account_ulid.clone(), game_id).await?;
        read.commit().await?;
        Ok(Some(RaSelectedGameProgress {
            account_ulid: selected.account_ulid,
            display_name: selected.display_name,
            progress,
        }))
    }

    #[cfg(feature = "ra-web-api")]
    async fn request_account_game_progress(
        &self,
        account_ulid: &str,
        game_id: u32,
        api: &RaWebApi,
        endpoint: &str,
        key: &str,
    ) -> Result<RaAccountGameProgress> {
        let query = progress_query(account_ulid, game_id);
        if query
            .as_bytes()
            .windows(key.len())
            .any(|part| part.eq_ignore_ascii_case(key.as_bytes()))
        {
            return Err(Error::InvalidRaAccountIdentifier(
                "Choose an account ULID and game ID, separate from the Web API key",
            ));
        }
        let started = Timestamp::now();
        let bytes = api
            .get(&format!("{endpoint}?{query}"), key, MAX_CAPTURE_BYTES)
            .await?;
        let (progress, details) = parse_progress(&bytes, account_ulid, game_id, key, started)?;
        self.publish_account_game_progress(&progress, &details, started)
            .await?;
        Ok(progress)
    }

    #[cfg(feature = "ra-web-api")]
    async fn publish_account_game_progress(
        &self,
        progress: &RaAccountGameProgress,
        details: &WebAchievements,
        started: Timestamp,
    ) -> Result<()> {
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let game_id = i64::from(progress.game_id);
        let previous = sqlx::query!(
            "SELECT fetched_at FROM ra_account_game_progress WHERE account_ulid = ? AND game_id = ?",
            progress.account_ulid,
            game_id
        )
        .fetch_optional(&mut *write)
        .await?;
        if let Some(previous) = previous {
            require_capture_advances(&previous.fetched_at, started)?;
        }
        let award_kind = progress
            .highest_award
            .as_ref()
            .map(|award| award.kind.source_name());
        let awarded_at = progress
            .highest_award
            .as_ref()
            .map(|award| award.awarded_at.as_str());
        sqlx::query!(
            "INSERT INTO ra_account_game_progress (
                account_ulid, game_id, system_id, title, published_achievements,
                unlocked_achievements, hardcore_unlocks, award_kind, awarded_at,
                source_url, fetched_at, response_sha256, has_achievement_details
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 1)
            ON CONFLICT(account_ulid, game_id) DO UPDATE SET
                system_id = excluded.system_id,
                title = excluded.title,
                published_achievements = excluded.published_achievements,
                unlocked_achievements = excluded.unlocked_achievements,
                hardcore_unlocks = excluded.hardcore_unlocks,
                award_kind = excluded.award_kind,
                awarded_at = excluded.awarded_at,
                source_url = excluded.source_url,
                fetched_at = excluded.fetched_at,
                response_sha256 = excluded.response_sha256,
                has_achievement_details = excluded.has_achievement_details",
            progress.account_ulid,
            game_id,
            progress.system_id,
            progress.title,
            progress.published_achievements,
            progress.unlocked_achievements,
            progress.hardcore_unlocks,
            award_kind,
            awarded_at,
            progress.source_url,
            progress.fetched_at,
            progress.response_sha256
        )
        .execute(&mut *write)
        .await?;
        details
            .replace(&mut write, &progress.account_ulid, game_id)
            .await?;
        write.commit().await?;
        Ok(())
    }
}

async fn read_game_progress(
    connection: &mut SqliteConnection,
    account_ulid: String,
    game_id: u32,
) -> Result<Option<RaAccountGameProgress>> {
    let stored_game_id = i64::from(game_id);
    let row = sqlx::query!(
            "SELECT system_id, title, published_achievements, unlocked_achievements,
                    hardcore_unlocks, award_kind, awarded_at, source_url, fetched_at, response_sha256
             FROM ra_account_game_progress WHERE account_ulid = ? AND game_id = ?",
            account_ulid,
            stored_game_id
        )
        .fetch_optional(connection)
        .await?;
    row.map(|row| {
        let invalid =
            || Error::InvalidStoredValue("Invalid RetroAchievements game progress record".into());
        let highest_award = parse_award(row.award_kind.as_deref(), row.awarded_at)?;
        let count = |value| u32::try_from(value).map_err(|_| invalid());
        let system_id = count(row.system_id)?;
        if system_id == 0
            || !valid_title(&row.title)
            || row.source_url != source_url(&account_ulid, game_id)
            || row.fetched_at.parse::<Timestamp>().is_err()
            || row.response_sha256.len() != 64
            || !row
                .response_sha256
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit())
        {
            return Err(invalid());
        }
        Ok(RaAccountGameProgress {
            account_ulid,
            game_id,
            system_id,
            title: row.title,
            published_achievements: count(row.published_achievements)?,
            unlocked_achievements: count(row.unlocked_achievements)?,
            hardcore_unlocks: count(row.hardcore_unlocks)?,
            highest_award,
            source_url: row.source_url,
            fetched_at: row.fetched_at,
            response_sha256: row.response_sha256,
        })
    })
    .transpose()
}

fn validate_scope(account_ulid: &str, game_id: u32) -> Result<String> {
    validate_game_id(game_id)?;
    normalize_ulid(account_ulid).ok_or(Error::InvalidRaAccountIdentifier(
        "Choose a stable RetroAchievements account ULID",
    ))
}

fn validate_game_id(game_id: u32) -> Result<()> {
    if game_id == 0 {
        return Err(Error::InvalidRaCapture(
            "Choose a positive RetroAchievements game ID",
        ));
    }
    Ok(())
}

fn progress_query(account_ulid: &str, game_id: u32) -> String {
    format!("g={game_id}&u={account_ulid}&a=1")
}

fn source_url(account_ulid: &str, game_id: u32) -> String {
    format!("{PROGRESS_URL}?{}", progress_query(account_ulid, game_id))
}

fn valid_title(title: &str) -> bool {
    !title.trim().is_empty() && title.len() <= 512 && !title.chars().any(char::is_control)
}

fn parse_award(kind: Option<&str>, awarded_at: Option<String>) -> Result<Option<RaOfficialAward>> {
    let invalid = || Error::InvalidStoredValue("Invalid RetroAchievements award record".into());
    match (kind, awarded_at) {
        (Some(kind), Some(awarded_at)) => {
            awarded_at.parse::<Timestamp>().map_err(|_| invalid())?;
            let kind = RaOfficialAwardKind::from_source(kind).ok_or_else(invalid)?;
            Ok(Some(RaOfficialAward { kind, awarded_at }))
        }
        (None, None) => Ok(None),
        _ => Err(invalid()),
    }
}

#[cfg(feature = "ra-web-api")]
fn parse_progress(
    bytes: &[u8],
    account_ulid: &str,
    game_id: u32,
    key: &str,
    started: Timestamp,
) -> Result<(RaAccountGameProgress, WebAchievements)> {
    if bytes.iter().find(|byte| !byte.is_ascii_whitespace()) != Some(&b'{') {
        if serde_json::from_slice::<serde_json::Value>(bytes)
            .is_ok_and(|value| value.as_array().is_some_and(Vec::is_empty))
        {
            return Err(RaWebApiFailure::RecordUnavailable.into());
        }
        return Err(RaWebApiFailure::InvalidResponse.into());
    }
    let wire: WebGameProgress =
        serde_json::from_slice(bytes).map_err(|_| RaWebApiFailure::InvalidResponse)?;
    if wire.game_id != game_id
        || wire.system_id == 0
        || !valid_title(&wire.title)
        || wire.title.contains(key)
        || wire
            .awarded_at
            .as_deref()
            .is_some_and(|date| date.contains(key))
    {
        return Err(RaWebApiFailure::InvalidResponse.into());
    }
    let highest_award = parse_award(wire.award_kind.as_deref(), wire.awarded_at)
        .map_err(|_| RaWebApiFailure::InvalidResponse)?;
    wire.achievements
        .validate(wire.published_achievements, key)?;
    Ok((
        RaAccountGameProgress {
            account_ulid: account_ulid.to_owned(),
            game_id,
            system_id: wire.system_id,
            title: wire.title,
            published_achievements: wire.published_achievements,
            unlocked_achievements: wire.unlocked_achievements,
            hardcore_unlocks: wire.hardcore_unlocks,
            highest_award,
            source_url: source_url(account_ulid, game_id),
            fetched_at: format!("{started:.9}"),
            response_sha256: hex::encode(Sha256::digest(bytes)),
        },
        wire.achievements,
    ))
}

#[cfg(all(test, feature = "ra-web-api"))]
mod tests;

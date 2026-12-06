use super::{source_url, valid_title, validate_scope};
use crate::{Error, Library, Result};
use jiff::{Timestamp, civil::DateTime};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const MAX_PAGE_SIZE: u32 = 100;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaAchievementProgress {
    pub account_ulid: String,
    pub game_id: u32,
    pub achievement_id: u32,
    pub source: Option<RaAchievementProgressSource>,
    #[serde(flatten)]
    pub state: RaAchievementProgressState,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaAchievementProgressSource {
    pub source_url: String,
    pub fetched_at: String,
    pub response_sha256: String,
}

#[derive(Debug, Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RaAchievementProgressState {
    SnapshotUnavailable,
    Unlisted,
    Listed {
        title: Option<String>,
        earned_at: Option<String>,
        hardcore_earned_at: Option<String>,
        achievement_type: Option<RaAchievementType>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum RaAchievementType {
    NoType,
    Progression,
    WinCondition,
    Missable,
}

impl RaAchievementType {
    fn from_source(value: &str) -> Option<Self> {
        match value {
            "progression" => Some(Self::Progression),
            "win_condition" => Some(Self::WinCondition),
            "missable" => Some(Self::Missable),
            _ => None,
        }
    }

    pub(super) fn from_stored(value: Option<&str>) -> Result<Option<Self>> {
        match value {
            None => Ok(None),
            Some("no_type") => Ok(Some(Self::NoType)),
            Some(value) => Self::from_source(value)
                .map(Some)
                .ok_or_else(invalid_stored_progress),
        }
    }

    #[cfg(feature = "ra-web-api")]
    fn stored_name(self) -> &'static str {
        match self {
            Self::NoType => "no_type",
            Self::Progression => "progression",
            Self::WinCondition => "win_condition",
            Self::Missable => "missable",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum RaAchievementProgressFilter {
    All,
    CasualToHardcore,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaAchievementProgressPage {
    pub account_ulid: String,
    pub game_id: u32,
    #[serde(flatten)]
    pub state: RaAchievementProgressPageState,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RaAchievementProgressPageState {
    SnapshotUnavailable,
    SnapshotChanged,
    Captured {
        source: RaAchievementProgressSource,
        entries: Vec<RaAchievementProgressEntry>,
        next_cursor: Option<String>,
    },
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaAchievementProgressEntry {
    pub achievement_id: u32,
    pub title: Option<String>,
    pub earned_at: Option<String>,
    pub hardcore_earned_at: Option<String>,
    pub achievement_type: Option<RaAchievementType>,
}

impl Library {
    /// Read the latest captured result for one published achievement without a network request.
    pub async fn ra_achievement_progress(
        &self,
        account_ulid: &str,
        game_id: u32,
        achievement_id: u32,
    ) -> Result<RaAchievementProgress> {
        let account_ulid = validate_scope(account_ulid, game_id)?;
        if achievement_id == 0 {
            return Err(Error::InvalidRaCapture(
                "Choose a positive RetroAchievements achievement ID",
            ));
        }
        let game = i64::from(game_id);
        let achievement = i64::from(achievement_id);
        let row = sqlx::query!(
            r#"SELECT p.has_achievement_details, p.source_url, p.fetched_at, p.response_sha256,
                      a.achievement_id AS "matched_achievement?", a.earned_at, a.hardcore_earned_at,
                      a.source_type, a.source_title
               FROM ra_account_game_progress p
               LEFT JOIN ra_account_achievement_progress a
                 ON p.account_ulid = a.account_ulid AND p.game_id = a.game_id AND a.achievement_id = ?
               WHERE p.account_ulid = ? AND p.game_id = ?"#,
            achievement,
            account_ulid,
            game
        )
        .fetch_optional(&self.pool)
        .await?;
        let mut result = RaAchievementProgress {
            account_ulid,
            game_id,
            achievement_id,
            source: None,
            state: RaAchievementProgressState::SnapshotUnavailable,
        };
        let Some(details) = row.filter(|row| row.has_achievement_details != 0) else {
            return Ok(result);
        };
        if details.has_achievement_details != 1
            || details
                .source_title
                .as_deref()
                .is_some_and(|title| !valid_title(title))
            || !valid_dates(
                details.earned_at.as_deref(),
                details.hardcore_earned_at.as_deref(),
            )
        {
            return Err(invalid_stored_progress());
        }
        result.source = Some(checked_source(
            &result.account_ulid,
            game_id,
            details.source_url,
            details.fetched_at,
            details.response_sha256,
        )?);
        result.state = match details.matched_achievement {
            Some(_) => RaAchievementProgressState::Listed {
                title: details.source_title,
                earned_at: details.earned_at,
                hardcore_earned_at: details.hardcore_earned_at,
                achievement_type: RaAchievementType::from_stored(details.source_type.as_deref())?,
            },
            None => RaAchievementProgressState::Unlisted,
        };
        Ok(result)
    }

    /// Page through the saved published achievement IDs from one capture.
    pub async fn ra_achievement_progress_page(
        &self,
        account_ulid: &str,
        game_id: u32,
        page_size: u32,
        filter: RaAchievementProgressFilter,
        cursor: Option<&str>,
    ) -> Result<RaAchievementProgressPage> {
        use RaAchievementProgressPageState::{Captured, SnapshotChanged, SnapshotUnavailable};

        let account_ulid = validate_scope(account_ulid, game_id)?;
        if !(1..=MAX_PAGE_SIZE).contains(&page_size) {
            return Err(Error::InvalidRaCapture("Choose a page size from 1 to 100"));
        }
        let (after, expected_capture) = match cursor {
            Some(cursor) => {
                let (id, capture) = parse_cursor(cursor)?;
                (i64::from(id), Some(capture))
            }
            None => (0, None),
        };
        let game = i64::from(game_id);
        let limit = i64::from(page_size) + 1;
        let casual_to_hardcore = matches!(filter, RaAchievementProgressFilter::CasualToHardcore);
        // Keep the capture and its rows in the same SQLite read snapshot. A left
        // join differentiates a captured empty page from missing details.
        let rows = sqlx::query!(
            r#"SELECT p.source_url, p.fetched_at, p.response_sha256,
                      a.achievement_id AS "achievement_id?", a.earned_at, a.hardcore_earned_at,
                      a.source_type, a.source_title
               FROM ra_account_game_progress p
               LEFT JOIN ra_account_achievement_progress a
                 ON p.account_ulid = a.account_ulid AND p.game_id = a.game_id AND a.achievement_id > ?
                 AND (NOT ? OR (a.earned_at IS NOT NULL AND a.hardcore_earned_at IS NULL))
               WHERE p.account_ulid = ? AND p.game_id = ? AND p.has_achievement_details = 1
               ORDER BY a.achievement_id
               LIMIT ?"#,
            after,
            casual_to_hardcore,
            account_ulid,
            game,
            limit
        )
        .fetch_all(&self.pool)
        .await?;
        let state = if let Some(first) = rows.first() {
            let source = checked_source(
                &account_ulid,
                game_id,
                first.source_url.clone(),
                first.fetched_at.clone(),
                first.response_sha256.clone(),
            )?;
            let capture = capture_token(&source, casual_to_hardcore);
            if expected_capture.is_some_and(|expected| expected != capture) {
                SnapshotChanged
            } else {
                let page_size = page_size as usize;
                let has_more = rows.len() > page_size;
                let entries = rows
                    .into_iter()
                    .take(page_size)
                    .filter_map(|row| row.achievement_id.map(|id| (id, row)))
                    .map(|(id, row)| {
                        let achievement_id = u32::try_from(id)
                            .ok()
                            .filter(|id| *id > 0)
                            .ok_or_else(invalid_stored_progress)?;
                        if row
                            .source_title
                            .as_deref()
                            .is_some_and(|title| !valid_title(title))
                            || !valid_dates(
                                row.earned_at.as_deref(),
                                row.hardcore_earned_at.as_deref(),
                            )
                        {
                            return Err(invalid_stored_progress());
                        }
                        Ok(RaAchievementProgressEntry {
                            achievement_id,
                            title: row.source_title,
                            earned_at: row.earned_at,
                            hardcore_earned_at: row.hardcore_earned_at,
                            achievement_type: RaAchievementType::from_stored(
                                row.source_type.as_deref(),
                            )?,
                        })
                    })
                    .collect::<Result<Vec<_>>>()?;
                let next_cursor = entries
                    .last()
                    .filter(|_| has_more)
                    .map(|entry| format!("{}:{capture}", entry.achievement_id));
                Captured {
                    source,
                    entries,
                    next_cursor,
                }
            }
        } else if expected_capture.is_some() {
            SnapshotChanged
        } else {
            SnapshotUnavailable
        };
        Ok(RaAchievementProgressPage {
            account_ulid,
            game_id,
            state,
        })
    }
}

fn parse_cursor(cursor: &str) -> Result<(u32, &str)> {
    if cursor.len() <= 75
        && let Some((id, capture)) = cursor.split_once(':')
        && let Ok(after) = id.parse::<u32>()
        && after > 0
        && valid_sha256(capture)
    {
        return Ok((after, capture));
    }
    Err(Error::InvalidRaCapture(
        "Use a cursor returned by the previous achievement page",
    ))
}

fn capture_token(source: &RaAchievementProgressSource, casual_to_hardcore: bool) -> String {
    let mut hash = Sha256::new();
    hash.update(source.source_url.as_bytes());
    hash.update(b"\0");
    hash.update(source.fetched_at.as_bytes());
    hash.update(b"\0");
    hash.update(source.response_sha256.as_bytes());
    if casual_to_hardcore {
        hash.update(b"\0casual_to_hardcore");
    }
    hex::encode(hash.finalize())
}

pub(super) fn checked_source(
    account_ulid: &str,
    game_id: u32,
    stored_url: String,
    fetched_at: String,
    response_sha256: String,
) -> Result<RaAchievementProgressSource> {
    if stored_url != source_url(account_ulid, game_id)
        || fetched_at.parse::<Timestamp>().is_err()
        || !valid_sha256(&response_sha256)
    {
        return Err(invalid_stored_progress());
    }
    Ok(RaAchievementProgressSource {
        source_url: stored_url,
        fetched_at,
        response_sha256,
    })
}

fn valid_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub(super) fn invalid_stored_progress() -> Error {
    Error::InvalidStoredValue("Invalid RetroAchievements achievement progress".into())
}

pub(super) fn valid_dates(earned_at: Option<&str>, hardcore_earned_at: Option<&str>) -> bool {
    let valid = |date: &str| {
        const FORMAT: &str = "%Y-%m-%d %H:%M:%S";
        date.len() == 19
            && DateTime::strptime(FORMAT, date)
                .is_ok_and(|parsed| parsed.strftime(FORMAT).to_string() == date)
    };
    earned_at.is_none_or(valid)
        && hardcore_earned_at.is_none_or(|date| earned_at.is_some() && valid(date))
}

#[cfg(feature = "ra-web-api")]
mod web {
    use super::{RaAchievementType, valid_dates, valid_title};
    use crate::{RaWebApiFailure, Result};
    use serde::{
        Deserialize, Deserializer,
        de::{Error as _, MapAccess, Visitor},
    };
    use sqlx::SqliteConnection;
    use std::{collections::BTreeMap, fmt};

    const MAX_ACHIEVEMENTS: usize = 1024;

    #[derive(Deserialize)]
    struct WebAchievement {
        #[serde(rename = "ID")]
        achievement_id: u32,
        #[serde(rename = "Title")]
        title: String,
        #[serde(rename = "DateEarned", default, deserialize_with = "present_text")]
        earned_at: Option<String>,
        #[serde(
            rename = "DateEarnedHardcore",
            default,
            deserialize_with = "present_text"
        )]
        hardcore_earned_at: Option<String>,
        #[serde(rename = "Type", default, deserialize_with = "present_type")]
        achievement_type: Option<RaAchievementType>,
    }

    fn present_text<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Option<String>, D::Error> {
        String::deserialize(deserializer).map(Some)
    }

    fn present_type<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Option<RaAchievementType>, D::Error> {
        Ok(match Option::<String>::deserialize(deserializer)? {
            Some(value) => RaAchievementType::from_source(&value),
            None => Some(RaAchievementType::NoType),
        })
    }

    pub(in crate::store::ra_account_game_progress) struct WebAchievements(
        BTreeMap<u32, WebAchievement>,
    );

    impl<'de> Deserialize<'de> for WebAchievements {
        fn deserialize<D: Deserializer<'de>>(
            deserializer: D,
        ) -> std::result::Result<Self, D::Error> {
            struct AchievementVisitor;

            impl<'de> Visitor<'de> for AchievementVisitor {
                type Value = WebAchievements;

                fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                    formatter.write_str("published achievements keyed by their decimal IDs")
                }

                fn visit_map<M: MapAccess<'de>>(
                    self,
                    mut map: M,
                ) -> std::result::Result<Self::Value, M::Error> {
                    let mut achievements = BTreeMap::new();
                    while let Some((key, row)) = map.next_entry::<String, WebAchievement>()? {
                        let id = row.achievement_id;
                        if id == 0
                            || key != id.to_string()
                            || achievements.len() == MAX_ACHIEVEMENTS
                        {
                            return Err(M::Error::custom(
                                "Invalid achievement ID or achievement count",
                            ));
                        }
                        if achievements.insert(id, row).is_some() {
                            return Err(M::Error::custom("Duplicate achievement ID"));
                        }
                    }
                    Ok(WebAchievements(achievements))
                }
            }

            deserializer.deserialize_map(AchievementVisitor)
        }
    }

    impl WebAchievements {
        pub(in crate::store::ra_account_game_progress) fn validate(
            &self,
            published: u32,
            key: &str,
        ) -> Result<()> {
            if self.0.len() != published as usize
                || self.0.values().any(|row| {
                    !valid_title(&row.title)
                        || row.title.contains(key)
                        || !valid_dates(row.earned_at.as_deref(), row.hardcore_earned_at.as_deref())
                        || [row.earned_at.as_deref(), row.hardcore_earned_at.as_deref()]
                            .into_iter()
                            .flatten()
                            .any(|date| date.contains(key))
                })
            {
                return Err(RaWebApiFailure::InvalidResponse.into());
            }
            Ok(())
        }

        pub(in crate::store::ra_account_game_progress) async fn replace(
            &self,
            write: &mut SqliteConnection,
            account_ulid: &str,
            game_id: i64,
        ) -> Result<()> {
            sqlx::query!(
                "DELETE FROM ra_account_achievement_progress WHERE account_ulid = ? AND game_id = ?",
                account_ulid,
                game_id,
            )
            .execute(&mut *write)
            .await?;
            for row in self.0.values() {
                let source_type = row.achievement_type.map(RaAchievementType::stored_name);
                sqlx::query!(
                    "INSERT INTO ra_account_achievement_progress
                     (account_ulid, game_id, achievement_id, earned_at, hardcore_earned_at, source_type, source_title)
                     VALUES (?, ?, ?, ?, ?, ?, ?)",
                    account_ulid,
                    game_id,
                    row.achievement_id,
                    row.earned_at,
                    row.hardcore_earned_at,
                    source_type,
                    row.title,
                )
                .execute(&mut *write)
                .await?;
            }
            Ok(())
        }
    }
}

#[cfg(feature = "ra-web-api")]
pub(super) use web::WebAchievements;

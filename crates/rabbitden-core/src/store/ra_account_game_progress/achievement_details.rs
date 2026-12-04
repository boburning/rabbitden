use super::{source_url, validate_scope};
use crate::{Error, Library, Result};
use jiff::{Timestamp, civil::DateTime};
use serde::Serialize;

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
        earned_at: Option<String>,
        hardcore_earned_at: Option<String>,
    },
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
                      a.achievement_id AS "matched_achievement?", a.earned_at, a.hardcore_earned_at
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
            || details.source_url != source_url(&result.account_ulid, game_id)
            || details.fetched_at.parse::<Timestamp>().is_err()
            || details.response_sha256.len() != 64
            || !details
                .response_sha256
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit())
            || !valid_dates(
                details.earned_at.as_deref(),
                details.hardcore_earned_at.as_deref(),
            )
        {
            return Err(Error::InvalidStoredValue(
                "Invalid RetroAchievements achievement progress".into(),
            ));
        }
        result.source = Some(RaAchievementProgressSource {
            source_url: details.source_url,
            fetched_at: details.fetched_at,
            response_sha256: details.response_sha256,
        });
        result.state = match details.matched_achievement {
            Some(_) => RaAchievementProgressState::Listed {
                earned_at: details.earned_at,
                hardcore_earned_at: details.hardcore_earned_at,
            },
            None => RaAchievementProgressState::Unlisted,
        };
        Ok(result)
    }
}

fn valid_dates(earned_at: Option<&str>, hardcore_earned_at: Option<&str>) -> bool {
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
    use super::valid_dates;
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
        #[serde(rename = "DateEarned", default, deserialize_with = "present_date")]
        earned_at: Option<String>,
        #[serde(
            rename = "DateEarnedHardcore",
            default,
            deserialize_with = "present_date"
        )]
        hardcore_earned_at: Option<String>,
    }

    fn present_date<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Option<String>, D::Error> {
        String::deserialize(deserializer).map(Some)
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
                    !valid_dates(row.earned_at.as_deref(), row.hardcore_earned_at.as_deref())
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
                sqlx::query!(
                    "INSERT INTO ra_account_achievement_progress
                     (account_ulid, game_id, achievement_id, earned_at, hardcore_earned_at)
                     VALUES (?, ?, ?, ?, ?)",
                    account_ulid,
                    game_id,
                    row.achievement_id,
                    row.earned_at,
                    row.hardcore_earned_at,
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

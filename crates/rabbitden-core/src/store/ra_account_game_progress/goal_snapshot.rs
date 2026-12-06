use super::achievement_details::{
    RaAchievementProgressSource, RaAchievementType, checked_source, invalid_stored_progress,
    valid_dates,
};
use crate::Result;
use sqlx::SqliteConnection;
use std::num::NonZeroU32;

pub(in crate::store) struct GoalProgressSnapshot {
    pub source: RaAchievementProgressSource,
    pub details: Option<GoalProgressDetails>,
}

pub(in crate::store) struct GoalProgressDetails {
    pub published_total: u32,
    pub unlocked_achievements: u32,
    pub hardcore_unlocks: u32,
    pub entries: Vec<GoalProgressEntry>,
}

pub(in crate::store) struct GoalProgressEntry {
    pub achievement_id: NonZeroU32,
    pub casual_earned: bool,
    pub hardcore_earned: bool,
    pub achievement_type: Option<RaAchievementType>,
}

pub(in crate::store) async fn read_goal_progress_snapshot(
    read: &mut SqliteConnection,
    account: &str,
    game_id: NonZeroU32,
    expected_count: u32,
) -> Result<Option<GoalProgressSnapshot>> {
    let game = i64::from(game_id.get());
    let header = sqlx::query!(
        "SELECT has_achievement_details, published_achievements, unlocked_achievements,
                hardcore_unlocks, source_url, fetched_at, response_sha256
         FROM ra_account_game_progress WHERE account_ulid = ? AND game_id = ?",
        account,
        game,
    )
    .fetch_optional(&mut *read)
    .await?;
    let Some(header) = header else {
        return Ok(None);
    };
    let source = checked_source(
        account,
        game_id.get(),
        header.source_url,
        header.fetched_at,
        header.response_sha256,
    )?;
    match header.has_achievement_details {
        0 => {
            return Ok(Some(GoalProgressSnapshot {
                source,
                details: None,
            }));
        }
        1 => {}
        _ => return Err(invalid_stored_progress()),
    }
    let count = |value| u32::try_from(value).map_err(|_| invalid_stored_progress());
    let limit = i64::from(expected_count) + 1;
    let entries = sqlx::query!(
        "SELECT achievement_id, earned_at, hardcore_earned_at, source_type
         FROM ra_account_achievement_progress WHERE account_ulid = ? AND game_id = ?
         ORDER BY achievement_id LIMIT ?",
        account,
        game,
        limit,
    )
    .fetch_all(&mut *read)
    .await?
    .into_iter()
    .map(|row| {
        if !valid_dates(row.earned_at.as_deref(), row.hardcore_earned_at.as_deref()) {
            return Err(invalid_stored_progress());
        }
        Ok(GoalProgressEntry {
            achievement_id: u32::try_from(row.achievement_id)
                .ok()
                .and_then(NonZeroU32::new)
                .ok_or_else(invalid_stored_progress)?,
            casual_earned: row.earned_at.is_some(),
            hardcore_earned: row.hardcore_earned_at.is_some(),
            achievement_type: RaAchievementType::from_stored(row.source_type.as_deref())?,
        })
    })
    .collect::<Result<Vec<_>>>()?;
    Ok(Some(GoalProgressSnapshot {
        source,
        details: Some(GoalProgressDetails {
            published_total: count(header.published_achievements)?,
            unlocked_achievements: count(header.unlocked_achievements)?,
            hardcore_unlocks: count(header.hardcore_unlocks)?,
            entries,
        }),
    }))
}

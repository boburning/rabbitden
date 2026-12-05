use super::{
    ra_game_sets::RaSetKind,
    ra_subset_preferences::{require_saved_account, validate_account},
};
use crate::{Error, Library, PlayMode, Result};
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use std::num::NonZeroU32;

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RaPlayerGoalKind {
    Beat,
    Complete,
    Master,
}

impl RaPlayerGoalKind {
    fn stored_name(self) -> &'static str {
        match self {
            Self::Beat => "beat",
            Self::Complete => "complete",
            Self::Master => "master",
        }
    }

    fn from_name(value: &str) -> Option<Self> {
        match value {
            "beat" => Some(Self::Beat),
            "complete" => Some(Self::Complete),
            "master" => Some(Self::Master),
            _ => None,
        }
    }

    fn accepts(self, mode: PlayMode) -> bool {
        matches!(
            (self, mode),
            (Self::Beat, _)
                | (Self::Complete, PlayMode::Casual)
                | (Self::Master, PlayMode::Hardcore)
        )
    }
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPlayerGoal {
    pub account_ulid: String,
    pub game_id: NonZeroU32,
    pub set_id: NonZeroU32,
    pub kind: RaPlayerGoalKind,
    pub mode: PlayMode,
    pub target_available: bool,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RaPlayerGoalSave {
    Saved { goal: RaPlayerGoal },
    TargetUnavailable,
    InvalidGoalMode,
}

impl Library {
    /// Read the explicit goal without affecting play or linked-set preferences.
    pub async fn ra_player_goal(
        &self,
        account_ulid: &str,
        game_id: NonZeroU32,
    ) -> Result<Option<RaPlayerGoal>> {
        let account_ulid = validate_account(account_ulid)?;
        let mut read = self.pool.begin().await?;
        require_saved_account(&mut read, &account_ulid).await?;
        let stored_game_id = i64::from(game_id.get());
        let row = sqlx::query!(
            "SELECT set_id, kind, mode FROM ra_player_goals WHERE account_ulid = ? AND game_id = ?",
            account_ulid,
            stored_game_id,
        )
        .fetch_optional(&mut *read)
        .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let invalid = || Error::InvalidStoredValue("Invalid saved RetroAchievements goal".into());
        let set_id = u32::try_from(row.set_id)
            .ok()
            .and_then(NonZeroU32::new)
            .ok_or_else(invalid)?;
        let kind = RaPlayerGoalKind::from_name(&row.kind).ok_or_else(invalid)?;
        let mode = PlayMode::from_name(&row.mode)
            .filter(|mode| kind.accepts(*mode))
            .ok_or_else(invalid)?;
        let target_available = target_available(&mut read, game_id, set_id).await?;
        read.commit().await?;
        Ok(Some(RaPlayerGoal {
            account_ulid,
            game_id,
            set_id,
            kind,
            mode,
            target_available,
        }))
    }

    /// Choose an exact published set. Keep an earlier goal if this target is unavailable.
    pub async fn save_ra_player_goal(
        &self,
        account_ulid: &str,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
        kind: RaPlayerGoalKind,
        mode: PlayMode,
    ) -> Result<RaPlayerGoalSave> {
        self.write_ra_player_goal(account_ulid, game_id, set_id, kind, mode, false)
            .await
    }

    /// Save only if the caller's profile is still selected when the write starts.
    pub async fn save_selected_ra_player_goal(
        &self,
        account_ulid: &str,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
        kind: RaPlayerGoalKind,
        mode: PlayMode,
    ) -> Result<RaPlayerGoalSave> {
        self.write_ra_player_goal(account_ulid, game_id, set_id, kind, mode, true)
            .await
    }

    async fn write_ra_player_goal(
        &self,
        account_ulid: &str,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
        kind: RaPlayerGoalKind,
        mode: PlayMode,
        require_selection: bool,
    ) -> Result<RaPlayerGoalSave> {
        if !kind.accepts(mode) {
            return Ok(RaPlayerGoalSave::InvalidGoalMode);
        }
        let account_ulid = validate_account(account_ulid)?;
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        require_saved_account(&mut write, &account_ulid).await?;
        if require_selection {
            let selected = sqlx::query_scalar!(
                "SELECT account_ulid FROM ra_account_selection WHERE singleton = 1"
            )
            .fetch_optional(&mut *write)
            .await?;
            if selected.as_deref() != Some(account_ulid.as_str()) {
                return Err(Error::InvalidRaAccountIdentifier(
                    "The selected RetroAchievements profile changed. Reopen the goal.",
                ));
            }
        }
        if !target_available(&mut write, game_id, set_id).await? {
            return Ok(RaPlayerGoalSave::TargetUnavailable);
        }
        let stored_game_id = i64::from(game_id.get());
        let stored_set_id = i64::from(set_id.get());
        let stored_kind = kind.stored_name();
        let stored_mode = mode.stored_value();
        sqlx::query!(
            "INSERT INTO ra_player_goals (account_ulid, game_id, set_id, kind, mode) VALUES (?, ?, ?, ?, ?)
             ON CONFLICT(account_ulid, game_id) DO UPDATE SET
                set_id = excluded.set_id, kind = excluded.kind, mode = excluded.mode",
            account_ulid,
            stored_game_id,
            stored_set_id,
            stored_kind,
            stored_mode,
        )
        .execute(&mut *write)
        .await?;
        write.commit().await?;
        Ok(RaPlayerGoalSave::Saved {
            goal: RaPlayerGoal {
                account_ulid,
                game_id,
                set_id,
                kind,
                mode,
                target_available: true,
            },
        })
    }

    pub async fn clear_ra_player_goal(
        &self,
        account_ulid: &str,
        game_id: NonZeroU32,
    ) -> Result<bool> {
        let account_ulid = validate_account(account_ulid)?;
        let stored_game_id = i64::from(game_id.get());
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        require_saved_account(&mut write, &account_ulid).await?;
        let removed = sqlx::query!(
            "DELETE FROM ra_player_goals WHERE account_ulid = ? AND game_id = ?",
            account_ulid,
            stored_game_id,
        )
        .execute(&mut *write)
        .await?
        .rows_affected()
            != 0;
        write.commit().await?;
        Ok(removed)
    }
}

async fn target_available(
    read: &mut SqliteConnection,
    game_id: NonZeroU32,
    set_id: NonZeroU32,
) -> Result<bool> {
    let game_id = i64::from(game_id.get());
    let set_id = i64::from(set_id.get());
    let row = sqlx::query!(
        "SELECT source_type, published_achievements
         FROM ra_game_sets WHERE game_id = ? AND set_id = ?",
        game_id,
        set_id,
    )
    .fetch_optional(read)
    .await?;
    let Some(row) = row else {
        return Ok(false);
    };
    let kind = RaSetKind::from_source(&row.source_type)
        .ok_or_else(|| Error::InvalidStoredValue("Invalid saved achievement-set type".into()))?;
    Ok(row.published_achievements > 0
        && matches!(
            kind,
            RaSetKind::Base
                | RaSetKind::Bonus
                | RaSetKind::Challenge
                | RaSetKind::Specialty
                | RaSetKind::Exclusive
        ))
}

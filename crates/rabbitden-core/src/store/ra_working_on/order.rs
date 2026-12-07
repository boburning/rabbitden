use super::working_on_account;
use crate::{Library, Result};
use serde::{Deserialize, Serialize};
use std::num::NonZeroU32;

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RaWorkingOnMoveDirection {
    Earlier,
    Later,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RaWorkingOnMove {
    Moved,
    AtBoundary,
    ObjectiveNotFound,
}

impl Library {
    /// Move one saved objective past its neighbor in the given plan.
    pub async fn move_ra_working_on(
        &self,
        account: Option<&str>,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
        achievement_id: NonZeroU32,
        direction: RaWorkingOnMoveDirection,
    ) -> Result<RaWorkingOnMove> {
        self.move_working_on(account, None, (game_id, set_id), achievement_id, direction)
            .await
    }

    /// Move an objective only if its expected profile is still selected.
    pub async fn move_selected_ra_working_on(
        &self,
        expected_account: &str,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
        achievement_id: NonZeroU32,
        direction: RaWorkingOnMoveDirection,
    ) -> Result<RaWorkingOnMove> {
        self.move_working_on(
            None,
            Some(expected_account),
            (game_id, set_id),
            achievement_id,
            direction,
        )
        .await
    }

    async fn move_working_on(
        &self,
        account: Option<&str>,
        expected_account: Option<&str>,
        (game_id, set_id): (NonZeroU32, NonZeroU32),
        achievement_id: NonZeroU32,
        direction: RaWorkingOnMoveDirection,
    ) -> Result<RaWorkingOnMove> {
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let account = working_on_account(&mut write, account, expected_account).await?;
        let game = i64::from(game_id.get());
        let set = i64::from(set_id.get());
        let achievement = i64::from(achievement_id.get());
        let position = sqlx::query_scalar!(
            "SELECT position FROM ra_working_on
             WHERE account_ulid = ? AND game_id = ? AND set_id = ? AND achievement_id = ?",
            account,
            game,
            set,
            achievement,
        )
        .fetch_optional(&mut *write)
        .await?;
        let Some(position) = position else {
            return Ok(RaWorkingOnMove::ObjectiveNotFound);
        };
        let adjacent = match direction {
            RaWorkingOnMoveDirection::Earlier => {
                sqlx::query_as!(
                    AdjacentObjective,
                    "SELECT position, achievement_id FROM ra_working_on
                     WHERE account_ulid = ? AND game_id = ? AND set_id = ? AND position < ?
                     ORDER BY position DESC LIMIT 1",
                    account,
                    game,
                    set,
                    position,
                )
                .fetch_optional(&mut *write)
                .await?
            }
            RaWorkingOnMoveDirection::Later => {
                sqlx::query_as!(
                    AdjacentObjective,
                    "SELECT position, achievement_id FROM ra_working_on
                     WHERE account_ulid = ? AND game_id = ? AND set_id = ? AND position > ?
                     ORDER BY position LIMIT 1",
                    account,
                    game,
                    set,
                    position,
                )
                .fetch_optional(&mut *write)
                .await?
            }
        };
        let Some(adjacent) = adjacent else {
            return Ok(RaWorkingOnMove::AtBoundary);
        };

        // Keep the same position keys. Private notes are keyed by achievement and remain in place.
        sqlx::query!(
            "DELETE FROM ra_working_on WHERE position IN (?, ?)",
            position,
            adjacent.position,
        )
        .execute(&mut *write)
        .await?;
        sqlx::query!(
            "INSERT INTO ra_working_on (position, account_ulid, game_id, set_id, achievement_id)
             VALUES (?, ?, ?, ?, ?), (?, ?, ?, ?, ?)",
            position,
            account,
            game,
            set,
            adjacent.achievement_id,
            adjacent.position,
            account,
            game,
            set,
            achievement,
        )
        .execute(&mut *write)
        .await?;
        sqlx::query!(
            "INSERT INTO ra_working_on_order_tokens (account_ulid, game_id, set_id, order_token)
             VALUES (?, ?, ?, lower(hex(randomblob(16))))
             ON CONFLICT (account_ulid, game_id, set_id)
             DO UPDATE SET order_token = excluded.order_token",
            account,
            game,
            set,
        )
        .execute(&mut *write)
        .await?;
        write.commit().await?;
        Ok(RaWorkingOnMove::Moved)
    }
}

struct AdjacentObjective {
    position: i64,
    achievement_id: i64,
}

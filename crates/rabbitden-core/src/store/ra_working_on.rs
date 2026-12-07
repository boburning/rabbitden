use super::{
    ra_public_set_routes::{read_exact_published_ids, route_database_path},
    ra_subset_preferences::saved_account,
};
use crate::{Error, Library, LibraryLocation, Result, schema};
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use std::{collections::HashSet, num::NonZeroU32};

mod notes;
mod order;
pub use notes::RaWorkingOnNoteSave;
pub use order::{RaWorkingOnMove, RaWorkingOnMoveDirection};

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RaWorkingOnAdd {
    Added,
    AlreadyAdded,
    MembershipUnavailable,
    AchievementNotPublished,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaWorkingOnPage {
    pub account_ulid: String,
    pub game_id: NonZeroU32,
    pub set_id: NonZeroU32,
    pub entries: Vec<RaWorkingOnEntry>,
    pub next_cursor: Option<String>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaWorkingOnEntry {
    pub achievement_id: NonZeroU32,
    pub published_in_saved_set: Option<bool>,
}

#[derive(Deserialize, Serialize)]
struct Cursor {
    account_ulid: String,
    game_id: NonZeroU32,
    set_id: NonZeroU32,
    position: i64,
    #[serde(default)]
    order_token: Option<String>,
}

impl LibraryLocation {
    /// Read ordered objectives from the validated local workspace without opening for updates.
    pub async fn ra_working_on_page(
        &self,
        account: Option<&str>,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
        page_size: u16,
        cursor: Option<&str>,
    ) -> Result<RaWorkingOnPage> {
        self.read_ra_working_on_page(account, game_id, set_id, page_size, cursor, None)
            .await
    }

    /// Fail before reading objectives when the caller's selected profile has changed.
    pub async fn ra_selected_working_on_page(
        &self,
        expected_account: &str,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
        page_size: u16,
        cursor: Option<&str>,
    ) -> Result<RaWorkingOnPage> {
        self.read_ra_working_on_page(
            None,
            game_id,
            set_id,
            page_size,
            cursor,
            Some(expected_account),
        )
        .await
    }

    async fn read_ra_working_on_page(
        &self,
        account: Option<&str>,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
        page_size: u16,
        cursor: Option<&str>,
        expected_selected_account: Option<&str>,
    ) -> Result<RaWorkingOnPage> {
        if !(1..=100).contains(&page_size) {
            return Err(Error::InvalidLibraryPage(
                "Choose a page size between 1 and 100",
            ));
        }

        let path = route_database_path(self)?;
        let pool = schema::open_read_only(&path).await?;
        let mut read = pool.begin().await?;
        if !schema::inspect_workspace(&mut read, &path).await? {
            return Err(Error::InvalidWorkspaceSchema(
                "Open this workspace in RAbbitDen to update it before browsing Working on.",
            ));
        }

        let account_ulid =
            working_on_account(&mut read, account, expected_selected_account).await?;
        let game = i64::from(game_id.get());
        let set = i64::from(set_id.get());
        let order_token = sqlx::query_scalar!(
            "SELECT order_token FROM ra_working_on_order_tokens
             WHERE account_ulid = ? AND game_id = ? AND set_id = ?",
            account_ulid,
            game,
            set,
        )
        .fetch_optional(&mut *read)
        .await?;
        let after_position = match cursor {
            None => 0,
            Some(cursor) => {
                let invalid = || {
                    Error::InvalidLibraryPage(
                        "Continue with a Working on cursor for this profile, game and set",
                    )
                };
                if cursor.len() > 256 {
                    return Err(invalid());
                }
                let cursor: Cursor = serde_json::from_str(cursor).map_err(|_| invalid())?;
                if cursor.account_ulid != account_ulid
                    || cursor.game_id != game_id
                    || cursor.set_id != set_id
                    || cursor.position <= 0
                {
                    return Err(invalid());
                }
                if cursor.order_token != order_token {
                    return Err(Error::InvalidLibraryPage(
                        "Working on order changed. Start again from the first page.",
                    ));
                }
                cursor.position
            }
        };
        let fetch_limit = i64::from(page_size) + 1;
        let mut rows = sqlx::query!(
            "SELECT position, achievement_id FROM ra_working_on
             WHERE account_ulid = ? AND game_id = ? AND set_id = ? AND position > ?
             ORDER BY position LIMIT ?",
            account_ulid,
            game,
            set,
            after_position,
            fetch_limit,
        )
        .fetch_all(&mut *read)
        .await?;
        let membership = if rows.is_empty() {
            None
        } else {
            read_exact_published_ids(&mut read, game_id, set_id)
                .await?
                .map(|ids| ids.into_iter().collect::<HashSet<_>>())
        };
        read.commit().await?;
        pool.close().await;

        let mut next_cursor = None;
        if rows.len() > usize::from(page_size) {
            rows.truncate(usize::from(page_size));
            if let Some(row) = rows.last() {
                next_cursor = Some(serde_json::to_string(&Cursor {
                    account_ulid: account_ulid.clone(),
                    game_id,
                    set_id,
                    position: row.position,
                    order_token,
                })?);
            }
        }
        let entries = rows
            .into_iter()
            .map(|row| {
                let achievement_id = u32::try_from(row.achievement_id)
                    .ok()
                    .and_then(NonZeroU32::new)
                    .ok_or_else(|| {
                        Error::InvalidStoredValue("Invalid saved Working on achievement ID".into())
                    })?;
                Ok(RaWorkingOnEntry {
                    achievement_id,
                    published_in_saved_set: membership
                        .as_ref()
                        .map(|ids| ids.contains(&achievement_id)),
                })
            })
            .collect::<Result<_>>()?;
        Ok(RaWorkingOnPage {
            account_ulid,
            game_id,
            set_id,
            entries,
            next_cursor,
        })
    }
}

impl Library {
    /// Append an achievement only when it appears in the exact saved published set.
    pub async fn add_ra_working_on(
        &self,
        account: Option<&str>,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
        achievement_id: NonZeroU32,
    ) -> Result<RaWorkingOnAdd> {
        self.add_working_on(account, None, game_id, set_id, achievement_id)
            .await
    }

    /// Add only for the profile that remains selected at the start of the write.
    pub async fn add_selected_ra_working_on(
        &self,
        expected_account: &str,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
        achievement_id: NonZeroU32,
    ) -> Result<RaWorkingOnAdd> {
        self.add_working_on(
            None,
            Some(expected_account),
            game_id,
            set_id,
            achievement_id,
        )
        .await
    }

    async fn add_working_on(
        &self,
        account: Option<&str>,
        expected_account: Option<&str>,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
        achievement_id: NonZeroU32,
    ) -> Result<RaWorkingOnAdd> {
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let account = working_on_account(&mut write, account, expected_account).await?;
        let game = i64::from(game_id.get());
        let set = i64::from(set_id.get());
        let achievement = i64::from(achievement_id.get());
        let already_added = sqlx::query_scalar!(
            r#"SELECT EXISTS (
                SELECT 1 FROM ra_working_on
                WHERE account_ulid = ? AND game_id = ? AND set_id = ? AND achievement_id = ?
            ) AS "already_added!: bool""#,
            account,
            game,
            set,
            achievement,
        )
        .fetch_one(&mut *write)
        .await?;
        if already_added {
            return Ok(RaWorkingOnAdd::AlreadyAdded);
        }
        let Some(ids) = read_exact_published_ids(&mut write, game_id, set_id).await? else {
            return Ok(RaWorkingOnAdd::MembershipUnavailable);
        };
        if !ids.contains(&achievement_id) {
            return Ok(RaWorkingOnAdd::AchievementNotPublished);
        }

        sqlx::query!(
            "INSERT INTO ra_working_on (account_ulid, game_id, set_id, achievement_id)
             VALUES (?, ?, ?, ?)",
            account,
            game,
            set,
            achievement,
        )
        .execute(&mut *write)
        .await?;
        write.commit().await?;
        Ok(RaWorkingOnAdd::Added)
    }

    /// Remove an objective even if its saved publication evidence is unavailable.
    pub async fn remove_ra_working_on(
        &self,
        account: Option<&str>,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
        achievement_id: NonZeroU32,
    ) -> Result<bool> {
        self.remove_working_on(account, None, game_id, set_id, achievement_id)
            .await
    }

    /// Remove only from the profile that remains selected at the start of the write.
    pub async fn remove_selected_ra_working_on(
        &self,
        expected_account: &str,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
        achievement_id: NonZeroU32,
    ) -> Result<bool> {
        self.remove_working_on(
            None,
            Some(expected_account),
            game_id,
            set_id,
            achievement_id,
        )
        .await
    }

    async fn remove_working_on(
        &self,
        account: Option<&str>,
        expected_account: Option<&str>,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
        achievement_id: NonZeroU32,
    ) -> Result<bool> {
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let account = working_on_account(&mut write, account, expected_account).await?;
        let game = i64::from(game_id.get());
        let set = i64::from(set_id.get());
        let achievement = i64::from(achievement_id.get());
        let removed = sqlx::query!(
            "DELETE FROM ra_working_on
             WHERE account_ulid = ? AND game_id = ? AND set_id = ? AND achievement_id = ?",
            account,
            game,
            set,
            achievement,
        )
        .execute(&mut *write)
        .await?
        .rows_affected()
            != 0;
        write.commit().await?;
        Ok(removed)
    }
}

async fn working_on_account(
    connection: &mut SqliteConnection,
    account: Option<&str>,
    expected: Option<&str>,
) -> Result<String> {
    let account = saved_account(connection, account).await?;
    if expected.is_some_and(|expected| expected != account) {
        return Err(Error::InvalidRaAccountIdentifier(
            "The selected RetroAchievements profile changed. Reopen Working on.",
        ));
    }
    Ok(account)
}

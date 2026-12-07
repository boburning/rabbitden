use super::{
    ra_account_profile::normalize_ulid,
    ra_game_sets::RaSetKind,
    ra_subset_preferences::{require_saved_account, validate_account},
};
use crate::{Error, Library, LibraryLocation, PlayMode, Result, backup::file_error, schema};
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use std::num::NonZeroU32;

mod assessment;
pub use assessment::{RaPlayerGoalAssessment, RaPlayerGoalEvidenceGap, RaPlayerGoalSetEvidence};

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

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RaPlayerGoalClear {
    Cleared,
    AlreadyClear,
    GoalChanged,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPlayerGoalPage {
    pub account_ulid: String,
    pub goals: Vec<RaPlayerGoalPageEntry>,
    pub next_after_game_id: Option<NonZeroU32>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
pub struct RaPlayerGoalPageEntry {
    pub title: Option<String>,
    #[serde(flatten)]
    pub goal: RaPlayerGoal,
}

struct StoredGoal {
    set_id: i64,
    kind: String,
    mode: String,
}

impl StoredGoal {
    fn decode(
        self,
        account_ulid: &str,
        game_id: NonZeroU32,
        target_available: bool,
    ) -> Result<RaPlayerGoal> {
        let kind = RaPlayerGoalKind::from_name(&self.kind).ok_or_else(invalid_goal)?;
        let mode = PlayMode::from_name(&self.mode)
            .filter(|mode| kind.accepts(*mode))
            .ok_or_else(invalid_goal)?;
        Ok(RaPlayerGoal {
            account_ulid: account_ulid.to_owned(),
            game_id,
            set_id: stored_goal_id(self.set_id)?,
            kind,
            mode,
            target_available,
        })
    }
}

fn stored_goal_id(id: i64) -> Result<NonZeroU32> {
    u32::try_from(id)
        .ok()
        .and_then(NonZeroU32::new)
        .ok_or_else(invalid_goal)
}

fn invalid_goal() -> Error {
    Error::InvalidStoredValue("Invalid saved RetroAchievements goal".into())
}

impl LibraryLocation {
    /// Browse one saved profile's finish goals, including goals with unavailable sets.
    /// Search saved goals before paging by literal indexed title or exact game ID.
    pub async fn ra_player_goal_page(
        &self,
        account: Option<&str>,
        after: Option<NonZeroU32>,
        limit: u16,
        query: Option<&str>,
    ) -> Result<RaPlayerGoalPage> {
        self.read_player_goal_page(account, None, after, limit, query)
            .await
    }

    /// Browse goals only for the profile still selected in the workspace.
    pub async fn ra_selected_player_goal_page(
        &self,
        expected_account: &str,
        after: Option<NonZeroU32>,
        limit: u16,
        query: Option<&str>,
    ) -> Result<RaPlayerGoalPage> {
        self.read_player_goal_page(None, Some(expected_account), after, limit, query)
            .await
    }

    async fn read_player_goal_page(
        &self,
        account: Option<&str>,
        expected_account: Option<&str>,
        after: Option<NonZeroU32>,
        limit: u16,
        query: Option<&str>,
    ) -> Result<RaPlayerGoalPage> {
        let account = account.map(validate_account).transpose()?;
        let limit = limit.clamp(1, 100);
        let size = i64::from(limit) + 1;
        let after = i64::from(after.map_or(0, NonZeroU32::get));
        let path = match self {
            Self::Channel(channel) => channel.checked_database_path()?,
            Self::Explicit(path) => {
                std::fs::canonicalize(path).map_err(|error| file_error(path, error))?
            }
        };
        let pool = schema::open_read_only(&path).await?;
        let mut read = pool.begin().await?;
        if !schema::inspect_workspace(&mut read, &path).await? {
            return Err(Error::InvalidWorkspaceSchema(
                "Open this workspace in RAbbitDen to update it before browsing saved goals.",
            ));
        }
        let account_ulid = match account {
            Some(account) => account,
            None => sqlx::query_scalar!(
                "SELECT account_ulid FROM ra_account_selection WHERE singleton = 1"
            )
            .fetch_optional(&mut *read)
            .await?
            .ok_or(Error::InvalidRaAccountIdentifier(
                "Choose a saved RetroAchievements profile or provide its account ULID.",
            ))?,
        };
        if normalize_ulid(&account_ulid).as_deref() != Some(account_ulid.as_str()) {
            return Err(Error::InvalidStoredValue(
                "Invalid saved RetroAchievements profile identifier".into(),
            ));
        }
        if expected_account.is_some_and(|expected| expected != account_ulid) {
            return Err(Error::InvalidRaAccountIdentifier(
                "The selected RetroAchievements profile changed. Reopen saved finish goals.",
            ));
        }
        require_saved_account(&mut read, &account_ulid).await?;
        let query = query.map(str::trim).filter(|query| !query.is_empty());
        let exact_id = query
            .and_then(|query| query.parse::<u32>().ok())
            .map(i64::from);
        let rows = sqlx::query!(
            r#"WITH profile_goals AS (
                   SELECT goals.game_id, goals.set_id, goals.kind, goals.mode,
                          sets.source_type, sets.published_achievements,
                          (SELECT CASE WHEN COUNT(*) = 1 THEN MIN(title) END
                           FROM (SELECT title FROM ra_game_index WHERE game_id = goals.game_id LIMIT 2)) AS title
                   FROM ra_player_goals AS goals
                   LEFT JOIN ra_game_sets AS sets ON sets.game_id = goals.game_id AND sets.set_id = goals.set_id
                   WHERE goals.account_ulid = ? AND goals.game_id > ?
               )
               SELECT game_id, set_id, kind, mode, source_type AS "source_type?",
                      published_achievements AS "published_achievements?", title AS "title?: String"
               FROM profile_goals
               WHERE (? IS NULL OR instr(lower(title), lower(?)) > 0 OR game_id = ?)
               ORDER BY game_id LIMIT ?"#,
            account_ulid,
            after,
            query,
            query,
            exact_id,
            size
        )
        .fetch_all(&mut *read)
        .await?;
        read.commit().await?;
        pool.close().await;
        let has_more = rows.len() > usize::from(limit);
        let goals = rows
            .into_iter()
            .take(usize::from(limit))
            .map(|row| {
                let target_available = match (row.source_type, row.published_achievements) {
                    (Some(kind), Some(published)) => published_target(&kind, published)?,
                    _ => false,
                };
                let goal = StoredGoal {
                    set_id: row.set_id,
                    kind: row.kind,
                    mode: row.mode,
                }
                .decode(
                    &account_ulid,
                    stored_goal_id(row.game_id)?,
                    target_available,
                )?;
                Ok(RaPlayerGoalPageEntry {
                    title: row.title,
                    goal,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let next_after_game_id = goals
            .last()
            .filter(|_| has_more)
            .map(|row| row.goal.game_id);
        Ok(RaPlayerGoalPage {
            account_ulid,
            goals,
            next_after_game_id,
        })
    }
}

impl Library {
    /// Read the explicit goal without affecting play or linked-set preferences.
    pub async fn ra_player_goal(
        &self,
        account_ulid: &str,
        game_id: NonZeroU32,
    ) -> Result<Option<RaPlayerGoal>> {
        self.read_ra_player_goal(account_ulid, game_id, false).await
    }

    /// Read the goal only if its profile remains selected in the same snapshot.
    pub async fn ra_selected_player_goal(
        &self,
        account_ulid: &str,
        game_id: NonZeroU32,
    ) -> Result<Option<RaPlayerGoal>> {
        self.read_ra_player_goal(account_ulid, game_id, true).await
    }

    async fn read_ra_player_goal(
        &self,
        account_ulid: &str,
        game_id: NonZeroU32,
        require_selection: bool,
    ) -> Result<Option<RaPlayerGoal>> {
        let account_ulid = validate_account(account_ulid)?;
        let mut read = self.pool.begin().await?;
        if require_selection {
            require_goal_selection(&mut read, &account_ulid).await?;
        }
        require_saved_account(&mut read, &account_ulid).await?;
        let goal = read_goal(&mut read, &account_ulid, game_id).await?;
        read.commit().await?;
        Ok(goal)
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
            require_goal_selection(&mut write, &account_ulid).await?;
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
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        require_saved_account(&mut write, &account_ulid).await?;
        let removed = delete_goal(&mut write, &account_ulid, game_id).await?;
        write.commit().await?;
        Ok(removed)
    }

    /// Clear only the same goal for the profile still selected in the workspace.
    pub async fn clear_selected_ra_player_goal(
        &self,
        account_ulid: &str,
        game_id: NonZeroU32,
        expected_set: NonZeroU32,
        expected_kind: RaPlayerGoalKind,
        expected_mode: PlayMode,
    ) -> Result<RaPlayerGoalClear> {
        let account_ulid = validate_account(account_ulid)?;
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        require_goal_selection(&mut write, &account_ulid).await?;
        require_saved_account(&mut write, &account_ulid).await?;
        let removed = match read_stored_goal(&mut write, &account_ulid, game_id).await? {
            None => RaPlayerGoalClear::AlreadyClear,
            Some(goal)
                if goal.set_id == i64::from(expected_set.get())
                    && goal.kind == expected_kind.stored_name()
                    && goal.mode == expected_mode.stored_value() =>
            {
                if delete_goal(&mut write, &account_ulid, game_id).await? {
                    RaPlayerGoalClear::Cleared
                } else {
                    RaPlayerGoalClear::AlreadyClear
                }
            }
            Some(_) => RaPlayerGoalClear::GoalChanged,
        };
        write.commit().await?;
        Ok(removed)
    }
}

async fn delete_goal(
    write: &mut SqliteConnection,
    account_ulid: &str,
    game_id: NonZeroU32,
) -> Result<bool> {
    let stored_game_id = i64::from(game_id.get());
    Ok(sqlx::query!(
        "DELETE FROM ra_player_goals WHERE account_ulid = ? AND game_id = ?",
        account_ulid,
        stored_game_id,
    )
    .execute(write)
    .await?
    .rows_affected()
        != 0)
}

async fn require_goal_selection(read: &mut SqliteConnection, account_ulid: &str) -> Result<()> {
    let selected =
        sqlx::query_scalar!("SELECT account_ulid FROM ra_account_selection WHERE singleton = 1")
            .fetch_optional(read)
            .await?;
    if selected.as_deref() != Some(account_ulid) {
        return Err(Error::InvalidRaAccountIdentifier(
            "The selected RetroAchievements profile changed. Reopen the goal.",
        ));
    }
    Ok(())
}

async fn read_goal(
    read: &mut SqliteConnection,
    account_ulid: &str,
    game_id: NonZeroU32,
) -> Result<Option<RaPlayerGoal>> {
    let row = read_stored_goal(read, account_ulid, game_id).await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let set_id = stored_goal_id(row.set_id)?;
    let target_available = target_available(read, game_id, set_id).await?;
    Ok(Some(row.decode(account_ulid, game_id, target_available)?))
}

async fn read_stored_goal(
    read: &mut SqliteConnection,
    account_ulid: &str,
    game_id: NonZeroU32,
) -> Result<Option<StoredGoal>> {
    let stored_game_id = i64::from(game_id.get());
    Ok(sqlx::query_as!(
        StoredGoal,
        "SELECT set_id, kind, mode FROM ra_player_goals WHERE account_ulid = ? AND game_id = ?",
        account_ulid,
        stored_game_id,
    )
    .fetch_optional(read)
    .await?)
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
    published_target(&row.source_type, row.published_achievements)
}

fn published_target(source_type: &str, published_achievements: i64) -> Result<bool> {
    let kind = RaSetKind::from_source(source_type)
        .ok_or_else(|| Error::InvalidStoredValue("Invalid saved achievement-set type".into()))?;
    Ok(published_achievements > 0
        && matches!(
            kind,
            RaSetKind::Base
                | RaSetKind::Bonus
                | RaSetKind::Challenge
                | RaSetKind::Specialty
                | RaSetKind::Exclusive
        ))
}

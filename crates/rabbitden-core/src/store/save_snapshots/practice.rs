use super::{SaveHistoryCopyState, SaveSnapshot, missing_snapshot, read_snapshot_summary};
use crate::{
    Error, LibraryLocation, PlayMode, Result, paths::require_private_save_workspace, schema,
    store::ra_public_set_routes::route_database_path,
};
use jiff::Timestamp;
use serde::Serialize;
use sqlx::{Sqlite, SqliteConnection, Transaction};
use std::path::Path;

const PLAN_PAGE_SIZE: usize = 25;
const ATTEMPT_PAGE_SIZE: usize = 10;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PracticePlanSummary {
    pub id: String,
    pub snapshot_id: String,
    pub title: String,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PracticePlanPage {
    pub plans: Vec<PracticePlanSummary>,
    pub next_after_id: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PracticePlan {
    pub plan: PracticePlanSummary,
    pub intended_mode: PlayMode,
    pub original_snapshot: SaveSnapshot,
    pub scanned_copy_state: SaveHistoryCopyState,
    pub scanned_original_path: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PracticeAttempt {
    pub attempt: i64,
    pub notes: String,
    pub recorded_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PracticeAttemptPage {
    pub attempts: Vec<PracticeAttempt>,
    pub next_after_attempt: Option<i64>,
}

impl LibraryLocation {
    /// Start a local plan from one explicitly chosen saved snapshot.
    pub async fn create_practice_plan(
        &self,
        snapshot_id: &str,
        title: &str,
    ) -> Result<PracticePlan> {
        if title.trim().is_empty()
            || title.trim().len() > 320
            || title.chars().any(|character| {
                character.is_control() || matches!(character, '\u{2028}' | '\u{2029}')
            })
        {
            return Err(invalid(
                "Enter a single-line practice title up to 320 bytes",
            ));
        }
        let title = title.trim();
        let mut write = self.write_practice().await?;
        let snapshot = read_snapshot_summary(&mut write, snapshot_id)
            .await?
            .ok_or_else(missing_snapshot)?;
        let timestamp = format!("{:.9}", Timestamp::now());
        let plan = sqlx::query_as!(
            PracticePlanSummary,
            "INSERT INTO practice_plans (id, snapshot_id, title, created_at)
             VALUES (lower(hex(randomblob(16))), ?, ?, ?)
             RETURNING id, snapshot_id, title, created_at",
            snapshot_id,
            title,
            timestamp,
        )
        .fetch_one(&mut *write)
        .await?;
        let plan = with_source(&mut write, plan, snapshot).await?;
        write.commit().await?;
        Ok(plan)
    }

    /// Read the kept snapshot and the current saved inventory state without opening either file.
    pub async fn practice_plan(&self, id: &str) -> Result<PracticePlan> {
        let mut read = self.read_practice().await?;
        let plan = read_plan(&mut read, id).await?;
        let snapshot = read_snapshot_summary(&mut read, &plan.snapshot_id)
            .await?
            .ok_or_else(missing_snapshot)?;
        let plan = with_source(&mut read, plan, snapshot).await?;
        read.commit().await?;
        Ok(plan)
    }

    /// Page saved plans by their stable ID without reading attempt notes or save bytes.
    pub async fn practice_plans(&self, after: Option<&str>) -> Result<PracticePlanPage> {
        let after = after.map(plan_id).transpose()?.unwrap_or_default();
        let limit = (PLAN_PAGE_SIZE + 1) as i64;
        let mut read = self.read_practice().await?;
        let mut plans = sqlx::query_as!(
            PracticePlanSummary,
            "SELECT id, snapshot_id, title, created_at FROM practice_plans
             WHERE id > ? ORDER BY id LIMIT ?",
            after,
            limit,
        )
        .fetch_all(&mut *read)
        .await?;
        read.commit().await?;
        let next_after_id =
            (plans.len() > PLAN_PAGE_SIZE).then(|| plans[PLAN_PAGE_SIZE - 1].id.clone());
        plans.truncate(PLAN_PAGE_SIZE);
        Ok(PracticePlanPage {
            plans,
            next_after_id,
        })
    }

    /// Record an attempt without changing the original snapshot or launch preferences.
    pub async fn append_practice_attempt(
        &self,
        id: &str,
        notes_path: &Path,
    ) -> Result<PracticeAttempt> {
        let path = notes_path.to_owned();
        let notes = tokio::task::spawn_blocking(move || {
            super::super::private_notes::read_notes_file(
                &path,
                "Choose attempt notes up to 64 KiB",
                invalid,
            )
        })
        .await??;
        if notes.trim().is_empty() {
            return Err(invalid("Enter notes for this practice attempt"));
        }
        let mut write = self.write_practice().await?;
        let plan = read_plan(&mut write, id).await?;
        let timestamp = format!("{:.9}", Timestamp::now());
        let attempt = sqlx::query_as!(
            PracticeAttempt,
            r#"INSERT INTO practice_attempts (plan_id, attempt, notes, recorded_at)
               VALUES (?, (SELECT COALESCE(MAX(attempt), 0) + 1 FROM practice_attempts
                           WHERE plan_id = ?), ?, ?)
               RETURNING attempt AS "attempt!", notes, recorded_at"#,
            plan.id,
            plan.id,
            notes,
            timestamp,
        )
        .fetch_one(&mut *write)
        .await?;
        write.commit().await?;
        Ok(attempt)
    }

    /// Read a bounded page of attempts, oldest first within the selected plan.
    pub async fn practice_attempts(
        &self,
        id: &str,
        after: Option<i64>,
    ) -> Result<PracticeAttemptPage> {
        let after = after.unwrap_or_default();
        if after < 0 {
            return Err(invalid("Choose a nonnegative attempt cursor"));
        }
        let mut read = self.read_practice().await?;
        let plan = read_plan(&mut read, id).await?;
        let limit = (ATTEMPT_PAGE_SIZE + 1) as i64;
        let mut attempts = sqlx::query_as!(
            PracticeAttempt,
            "SELECT attempt, notes, recorded_at FROM practice_attempts
             WHERE plan_id = ? AND attempt > ? ORDER BY attempt LIMIT ?",
            plan.id,
            after,
            limit,
        )
        .fetch_all(&mut *read)
        .await?;
        read.commit().await?;
        let next_after_attempt =
            (attempts.len() > ATTEMPT_PAGE_SIZE).then(|| attempts[ATTEMPT_PAGE_SIZE - 1].attempt);
        attempts.truncate(ATTEMPT_PAGE_SIZE);
        Ok(PracticeAttemptPage {
            attempts,
            next_after_attempt,
        })
    }

    async fn read_practice(&self) -> Result<Transaction<'static, Sqlite>> {
        let path = route_database_path(self)?;
        let pool = schema::open_read_only(&path).await?;
        let mut read = pool.begin().await?;
        if !schema::inspect_workspace(&mut read, &path).await? {
            return Err(Error::InvalidWorkspaceSchema(
                "Open this workspace in RAbbitDen to update it before reading practice plans.",
            ));
        }
        Ok(read)
    }

    async fn write_practice(&self) -> Result<Transaction<'static, Sqlite>> {
        let path = route_database_path(self)?;
        schema::require_database_file(&path)?;
        require_private_save_workspace(&path)?;
        let library = self.open().await?;
        Ok(library.pool.begin_with("BEGIN IMMEDIATE").await?)
    }
}

async fn read_plan(connection: &mut SqliteConnection, id: &str) -> Result<PracticePlanSummary> {
    let id = plan_id(id)?;
    sqlx::query_as!(
        PracticePlanSummary,
        "SELECT id, snapshot_id, title, created_at FROM practice_plans WHERE id = ?",
        id,
    )
    .fetch_optional(connection)
    .await?
    .ok_or_else(|| invalid("Choose a saved practice plan ID from this workspace"))
}

async fn with_source(
    connection: &mut SqliteConnection,
    plan: PracticePlanSummary,
    snapshot: SaveSnapshot,
) -> Result<PracticePlan> {
    let entry = sqlx::query!(
        r#"SELECT sha256, path, (availability = 'present') AS "available!: bool"
           FROM library_entries WHERE id = ?"#,
        snapshot.copy_id,
    )
    .fetch_optional(connection)
    .await?;
    let state = match &entry {
        None => SaveHistoryCopyState::Unavailable,
        Some(entry) if !entry.available => SaveHistoryCopyState::Missing,
        Some(entry) if entry.sha256 != snapshot.copy_sha256 => SaveHistoryCopyState::EarlierVersion,
        Some(_) => SaveHistoryCopyState::Current,
    };
    let scanned_original_path = entry
        .filter(|_| state == SaveHistoryCopyState::Current)
        .map(|entry| entry.path);
    Ok(PracticePlan {
        plan,
        intended_mode: PlayMode::Casual,
        original_snapshot: snapshot,
        scanned_copy_state: state,
        scanned_original_path,
    })
}

fn plan_id(id: &str) -> Result<&str> {
    if id.len() != 32
        || !id
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    {
        return Err(invalid("Choose a saved practice plan ID"));
    }
    Ok(id)
}

fn invalid(message: &'static str) -> Error {
    Error::InvalidPracticePlan(message)
}

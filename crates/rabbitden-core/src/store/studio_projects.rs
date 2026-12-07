use super::ra_public_set_routes::route_database_path;
use crate::{Error, LibraryLocation, Result, schema};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use sqlx::{Sqlite, SqliteConnection, Transaction};
use std::num::NonZeroU32;

mod package;
mod plan;
mod replay;
mod trigger;
mod user_trigger;

pub use replay::{
    StudioFixtureExpectation, StudioFixtureObservation, StudioFixtureStatus,
    StudioTriggerFixtureReplay, replay_studio_trigger_fixture,
};
pub use trigger::{StudioTriggerCheck, StudioTriggerStatus, validate_studio_trigger_file};
pub use user_trigger::{
    StudioUserTriggerExport, StudioUserTriggerReview, export_studio_user_trigger,
    review_studio_user_trigger,
};

pub use package::{
    StudioDraftPackage, StudioDraftPackageExport, StudioDraftPackageReview, StudioDraftPlan,
    review_studio_draft_package,
};

pub use plan::{
    StudioAttentionItem, StudioPlanRevision, StudioPlanRevisionPage, StudioPlanRevisionSummary,
    StudioPlanSectionEdit, StudioProjectAttention, StudioSetPlan, StudioSetPlanEdit,
    read_studio_plan_section,
};

/// User-entered references for a local draft.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct StudioProjectContext {
    pub system_id: Option<NonZeroU32>,
    pub game_id: Option<NonZeroU32>,
    pub set_id: Option<NonZeroU32>,
}

impl StudioProjectContext {
    fn validate(self) -> Result<()> {
        if self.set_id.is_some() && self.game_id.is_none() {
            return Err(Error::InvalidStudioProject(
                "Choose a game ID when entering a set ID",
            ));
        }
        Ok(())
    }
}

/// One edit to a user-entered Studio reference.
#[derive(Clone, Copy, Debug, Default)]
pub enum StudioProjectReferenceEdit {
    #[default]
    Keep,
    Clear,
    Set(NonZeroU32),
}

impl StudioProjectReferenceEdit {
    fn apply(self, saved: Option<NonZeroU32>) -> Option<NonZeroU32> {
        match self {
            Self::Keep => saved,
            Self::Clear => None,
            Self::Set(id) => Some(id),
        }
    }
}

/// Changes to apply to an active draft.
#[derive(Clone, Copy, Debug, Default)]
pub struct StudioProjectEdit<'a> {
    pub title: Option<&'a str>,
    pub system_id: StudioProjectReferenceEdit,
    pub game_id: StudioProjectReferenceEdit,
    pub set_id: StudioProjectReferenceEdit,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioProject {
    pub project_id: String,
    pub title: String,
    pub context: StudioProjectContext,
    pub created_at: String,
    pub updated_at: String,
    pub archived_at: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioProjectPage {
    pub projects: Vec<StudioProject>,
    pub next_after_project_id: Option<String>,
}

impl LibraryLocation {
    /// Create one independent draft in this workspace.
    pub async fn create_studio_project(
        &self,
        title: &str,
        context: StudioProjectContext,
    ) -> Result<StudioProject> {
        let title = project_title(title)?;
        context.validate()?;
        let library = self.open().await?;
        let mut connection = library.pool.acquire().await?;
        insert_project(&mut connection, title, context).await
    }

    /// Read an active or archived project by its stable ID without updating it.
    pub async fn studio_project(&self, project_id: &str) -> Result<StudioProject> {
        let project_id = normal_project_id(project_id)?;
        let mut read = self.open_studio_projects().await?;
        let project = read_project(&mut read, &project_id).await?;
        read.commit().await?;
        Ok(project)
    }

    /// Edit an active draft while preserving its identity and other saved fields.
    pub async fn edit_studio_project(
        &self,
        project_id: &str,
        edit: StudioProjectEdit<'_>,
    ) -> Result<StudioProject> {
        let project_id = normal_project_id(project_id)?;
        let title = edit.title.map(project_title).transpose()?;
        schema::require_database_file(&route_database_path(self)?)?;
        let library = self.open().await?;
        let mut write = library.pool.begin_with("BEGIN IMMEDIATE").await?;
        let current = read_project(&mut write, &project_id).await?;
        if current.archived_at.is_some() {
            return Err(Error::InvalidStudioProject(
                "Restore the archived Studio project before editing it",
            ));
        }
        let title = title.unwrap_or(&current.title);
        let game_id = edit.game_id.apply(current.context.game_id);
        if game_id != current.context.game_id
            && current.context.set_id.is_some()
            && matches!(edit.set_id, StudioProjectReferenceEdit::Keep)
        {
            return Err(Error::InvalidStudioProject(
                "Choose or clear the set ID when changing the game ID",
            ));
        }
        let context = StudioProjectContext {
            system_id: edit.system_id.apply(current.context.system_id),
            game_id,
            set_id: edit.set_id.apply(current.context.set_id),
        };
        context.validate()?;
        if title == current.title && context == current.context {
            return Ok(current);
        }
        let previous = current
            .updated_at
            .parse::<Timestamp>()
            .map_err(|_| bad_stored_project())?;
        let now = format!("{:.9}", Timestamp::now().max(previous));
        let system = context.system_id.map(|id| i64::from(id.get()));
        let game = context.game_id.map(|id| i64::from(id.get()));
        let set = context.set_id.map(|id| i64::from(id.get()));
        let project = sqlx::query_as!(
            StoredProject,
            "UPDATE studio_projects
             SET title = ?, system_id = ?, game_id = ?, set_id = ?, updated_at = ?
             WHERE project_id = ?
             RETURNING project_id, title, system_id, game_id, set_id,
                       created_at, updated_at, archived_at",
            title,
            system,
            game,
            set,
            now,
            project_id,
        )
        .fetch_one(&mut *write)
        .await?
        .try_into()?;
        write.commit().await?;
        Ok(project)
    }

    /// Browse the requested archive state in stable project ID order.
    pub async fn studio_projects(
        &self,
        archived: bool,
        after: Option<&str>,
        limit: u16,
    ) -> Result<StudioProjectPage> {
        if !(1..=100).contains(&limit) {
            return Err(Error::InvalidStudioProject(
                "Choose a page size between 1 and 100",
            ));
        }
        let after = after
            .map(normal_project_id)
            .transpose()?
            .unwrap_or_default();
        let fetch_limit = i64::from(limit) + 1;
        let archived = i64::from(archived);
        let mut read = self.open_studio_projects().await?;
        let mut rows = sqlx::query_as!(
            StoredProject,
            "SELECT project_id, title, system_id, game_id, set_id, created_at, updated_at, archived_at
             FROM studio_projects
             WHERE (archived_at IS NOT NULL) = ? AND project_id > ?
             ORDER BY project_id LIMIT ?",
            archived,
            after,
            fetch_limit
        )
        .fetch_all(&mut *read)
        .await?;
        read.commit().await?;
        let next_after_project_id = if rows.len() > usize::from(limit) {
            rows.pop();
            rows.last().map(|row| row.project_id.clone())
        } else {
            None
        };
        let projects = rows
            .into_iter()
            .map(TryInto::try_into)
            .collect::<Result<_>>()?;
        Ok(StudioProjectPage {
            projects,
            next_after_project_id,
        })
    }

    /// Move a project between the active and archived views without changing its ID or title.
    pub async fn set_studio_project_archived(
        &self,
        project_id: &str,
        archived: bool,
    ) -> Result<StudioProject> {
        let project_id = normal_project_id(project_id)?;
        schema::require_database_file(&route_database_path(self)?)?;
        let library = self.open().await?;
        let mut write = library.pool.begin_with("BEGIN IMMEDIATE").await?;
        let current = read_project(&mut write, &project_id).await?;
        if current.archived_at.is_some() == archived {
            return Ok(current);
        }
        let previous = current
            .updated_at
            .parse::<Timestamp>()
            .map_err(|_| bad_stored_project())?;
        let now = format!("{:.9}", Timestamp::now().max(previous));
        let archived_at = archived.then_some(now.as_str());
        let project = sqlx::query_as!(
            StoredProject,
            "UPDATE studio_projects SET archived_at = ?, updated_at = ? WHERE project_id = ?
             RETURNING project_id, title, system_id, game_id, set_id,
                       created_at, updated_at, archived_at",
            archived_at,
            now,
            project_id
        )
        .fetch_one(&mut *write)
        .await?
        .try_into()?;
        write.commit().await?;
        Ok(project)
    }

    async fn open_studio_projects(&self) -> Result<Transaction<'static, Sqlite>> {
        let path = route_database_path(self)?;
        let pool = schema::open_read_only(&path).await?;
        let mut read = pool.begin().await?;
        if !schema::inspect_workspace(&mut read, &path).await? {
            return Err(Error::InvalidWorkspaceSchema(
                "Open this workspace in RAbbitDen to update it before reading Studio projects.",
            ));
        }
        Ok(read)
    }
}

async fn insert_project(
    write: &mut SqliteConnection,
    title: &str,
    context: StudioProjectContext,
) -> Result<StudioProject> {
    let system = context.system_id.map(|id| i64::from(id.get()));
    let game = context.game_id.map(|id| i64::from(id.get()));
    let set = context.set_id.map(|id| i64::from(id.get()));
    let now = format!("{:.9}", Timestamp::now());
    sqlx::query_as!(
        StoredProject,
        "INSERT INTO studio_projects (project_id, title, system_id, game_id, set_id,
                                          created_at, updated_at)
             VALUES (lower(hex(randomblob(16))), ?, ?, ?, ?, ?, ?)
             RETURNING project_id, title, system_id, game_id, set_id,
                       created_at, updated_at, archived_at",
        title,
        system,
        game,
        set,
        now,
        now
    )
    .fetch_one(write)
    .await?
    .try_into()
}

async fn read_project(
    connection: &mut SqliteConnection,
    project_id: &str,
) -> Result<StudioProject> {
    sqlx::query_as!(
        StoredProject,
        "SELECT project_id, title, system_id, game_id, set_id,
                created_at, updated_at, archived_at
         FROM studio_projects WHERE project_id = ?",
        project_id
    )
    .fetch_optional(connection)
    .await?
    .ok_or(Error::InvalidStudioProject(
        "No Studio project matches that ID",
    ))?
    .try_into()
}

fn normal_project_id(value: &str) -> Result<String> {
    let id = value.trim();
    if id.len() != 32 || !id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(Error::InvalidStudioProject(
            "Use a 32-digit hexadecimal Studio project ID",
        ));
    }
    Ok(id.to_ascii_lowercase())
}

fn project_title(value: &str) -> Result<&str> {
    let title = value.trim();
    if title.is_empty() || title.chars().count() > 120 || value.chars().any(char::is_control) {
        return Err(Error::InvalidStudioProject(
            "Choose a project title of 1 to 120 characters without control characters",
        ));
    }
    Ok(title)
}

struct StoredProject {
    project_id: String,
    title: String,
    system_id: Option<i64>,
    game_id: Option<i64>,
    set_id: Option<i64>,
    created_at: String,
    updated_at: String,
    archived_at: Option<String>,
}

impl TryFrom<StoredProject> for StudioProject {
    type Error = Error;

    fn try_from(row: StoredProject) -> Result<Self> {
        let stored_id = |id: Option<i64>| {
            id.map(|id| {
                u32::try_from(id)
                    .ok()
                    .and_then(NonZeroU32::new)
                    .ok_or_else(bad_stored_project)
            })
            .transpose()
        };
        let created = row
            .created_at
            .parse::<Timestamp>()
            .map_err(|_| bad_stored_project())?;
        let updated = row
            .updated_at
            .parse::<Timestamp>()
            .map_err(|_| bad_stored_project())?;
        if created > updated
            || row
                .archived_at
                .as_deref()
                .is_some_and(|value| !value.parse::<Timestamp>().is_ok_and(|at| at == updated))
            || project_title(&row.title).ok() != Some(row.title.as_str())
        {
            return Err(bad_stored_project());
        }
        Ok(Self {
            project_id: row.project_id,
            title: row.title,
            context: StudioProjectContext {
                system_id: stored_id(row.system_id)?,
                game_id: stored_id(row.game_id)?,
                set_id: stored_id(row.set_id)?,
            },
            created_at: row.created_at,
            updated_at: row.updated_at,
            archived_at: row.archived_at,
        })
    }
}

fn bad_stored_project() -> Error {
    Error::InvalidStoredValue("Invalid saved Studio project".into())
}

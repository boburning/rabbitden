use super::{normal_project_id, read_project, route_database_path};
use crate::{
    Error, LibraryLocation, Result, schema,
    store::private_notes::{MAX_NOTES_BYTES, read_notes_file},
};
use jiff::Timestamp;
use serde::Serialize;
use sqlx::SqliteConnection;
use std::path::Path;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioSetPlan {
    pub project_id: String,
    pub coverage: Option<String>,
    pub open_questions: Option<String>,
    pub updated_at: Option<String>,
}

/// The saved local references and plan gaps that can guide a Studio project review.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioProjectAttention {
    pub project_id: String,
    pub title: String,
    pub archived: bool,
    pub items: Vec<StudioAttentionItem>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StudioAttentionItem {
    SystemReferenceMissing,
    GameReferenceMissing,
    CoverageNotRecorded,
    OpenQuestionsRecorded,
}

#[derive(Clone, Copy, Default)]
pub enum StudioPlanSectionEdit<'a> {
    #[default]
    Keep,
    Clear,
    Set(&'a str),
}

impl<'a> StudioPlanSectionEdit<'a> {
    fn apply(self, current: Option<&'a str>) -> Result<Option<&'a str>> {
        match self {
            Self::Keep => Ok(current),
            Self::Clear => Ok(None),
            Self::Set(notes) if valid_plan_section(notes) => Ok(Some(notes)),
            Self::Set(_) => Err(Error::InvalidStudioProject(
                "Use nonempty plan text up to 64 KiB or explicitly clear the section",
            )),
        }
    }
}

pub(super) fn valid_plan_section(notes: &str) -> bool {
    notes.len() <= MAX_NOTES_BYTES && !notes.trim().is_empty()
}

#[derive(Default)]
pub struct StudioSetPlanEdit<'a> {
    pub coverage: StudioPlanSectionEdit<'a>,
    pub open_questions: StudioPlanSectionEdit<'a>,
}

impl LibraryLocation {
    /// Read the plan for an active or archived project from its workspace snapshot.
    pub async fn studio_set_plan(&self, project_id: &str) -> Result<StudioSetPlan> {
        let project_id = normal_project_id(project_id)?;
        let mut read = self.open_studio_projects().await?;
        read_project(&mut read, &project_id).await?;
        let plan = read_plan(&mut read, &project_id).await?;
        read.commit().await?;
        Ok(plan)
    }

    /// Derive attention from the project and its set plan in one read-only snapshot.
    pub async fn studio_project_attention(
        &self,
        project_id: &str,
    ) -> Result<StudioProjectAttention> {
        let project_id = normal_project_id(project_id)?;
        let mut read = self.open_studio_projects().await?;
        let project = read_project(&mut read, &project_id).await?;
        let plan = read_plan(&mut read, &project_id).await?;
        read.commit().await?;

        use StudioAttentionItem as Item;
        let has_notes = |notes: Option<&str>| notes.is_some_and(|text| !text.trim().is_empty());
        let items = [
            project
                .context
                .system_id
                .is_none()
                .then_some(Item::SystemReferenceMissing),
            project
                .context
                .game_id
                .is_none()
                .then_some(Item::GameReferenceMissing),
            (!has_notes(plan.coverage.as_deref())).then_some(Item::CoverageNotRecorded),
            has_notes(plan.open_questions.as_deref()).then_some(Item::OpenQuestionsRecorded),
        ]
        .into_iter()
        .flatten()
        .collect();
        Ok(StudioProjectAttention {
            project_id: project.project_id,
            title: project.title,
            archived: project.archived_at.is_some(),
            items,
        })
    }

    /// Apply explicit changes to an active project’s private set plan.
    pub async fn edit_studio_set_plan(
        &self,
        project_id: &str,
        edit: StudioSetPlanEdit<'_>,
    ) -> Result<StudioSetPlan> {
        let project_id = normal_project_id(project_id)?;
        schema::require_database_file(&route_database_path(self)?)?;
        let library = self.open().await?;
        let mut write = library.pool.begin_with("BEGIN IMMEDIATE").await?;
        let project = read_project(&mut write, &project_id).await?;
        if project.archived_at.is_some() {
            return Err(Error::InvalidStudioProject(
                "Restore the archived Studio project before editing its set plan",
            ));
        }
        let current = read_plan(&mut write, &project_id).await?;
        let coverage = edit.coverage.apply(current.coverage.as_deref())?;
        let open_questions = edit
            .open_questions
            .apply(current.open_questions.as_deref())?;
        if coverage == current.coverage.as_deref()
            && open_questions == current.open_questions.as_deref()
        {
            return Ok(current);
        }

        if coverage.is_none() && open_questions.is_none() {
            sqlx::query!(
                "DELETE FROM studio_project_plans WHERE project_id = ?",
                project_id
            )
            .execute(&mut *write)
            .await?;
        } else {
            let now = Timestamp::now();
            let previous = current
                .updated_at
                .as_deref()
                .map(str::parse::<Timestamp>)
                .transpose()
                .map_err(|_| {
                    Error::InvalidStoredValue("Invalid Studio set plan timestamp".into())
                })?;
            let updated_at = format!("{:.9}", previous.map_or(now, |previous| now.max(previous)));
            write_plan(
                &mut write,
                &project_id,
                coverage,
                open_questions,
                &updated_at,
            )
            .await?;
        }
        let plan = read_plan(&mut write, &project_id).await?;
        write.commit().await?;
        Ok(plan)
    }
}

pub(super) async fn write_plan(
    write: &mut SqliteConnection,
    project_id: &str,
    coverage: Option<&str>,
    open_questions: Option<&str>,
    updated_at: &str,
) -> Result<()> {
    sqlx::query!(
        "INSERT INTO studio_project_plans (project_id, coverage, open_questions, updated_at)
                 VALUES (?, ?, ?, ?)
                 ON CONFLICT(project_id) DO UPDATE SET coverage = excluded.coverage,
                    open_questions = excluded.open_questions, updated_at = excluded.updated_at",
        project_id,
        coverage,
        open_questions,
        updated_at,
    )
    .execute(write)
    .await?;
    Ok(())
}

struct StoredPlan {
    coverage: Option<String>,
    open_questions: Option<String>,
    updated_at: String,
}

pub(super) async fn read_plan(
    read: &mut SqliteConnection,
    project_id: &str,
) -> Result<StudioSetPlan> {
    let row = sqlx::query_as!(
        StoredPlan,
        "SELECT coverage, open_questions, updated_at FROM studio_project_plans WHERE project_id = ?",
        project_id
    )
    .fetch_optional(read)
    .await?;
    let (coverage, open_questions, updated_at) = if let Some(row) = row {
        let updated_at = row
            .updated_at
            .parse::<Timestamp>()
            .map_err(|_| Error::InvalidStoredValue("Invalid Studio set plan timestamp".into()))?;
        (
            row.coverage,
            row.open_questions,
            Some(format!("{updated_at:.9}")),
        )
    } else {
        (None, None, None)
    };
    Ok(StudioSetPlan {
        project_id: project_id.to_owned(),
        coverage,
        open_questions,
        updated_at,
    })
}

/// Read one explicitly selected private plan section without opening a workspace.
pub async fn read_studio_plan_section(path: &Path) -> Result<String> {
    let path = path.to_owned();
    tokio::task::spawn_blocking(move || {
        read_notes_file(
            &path,
            "Each Studio plan section can be at most 64 KiB",
            Error::InvalidStudioProject,
        )
    })
    .await?
}

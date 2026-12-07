use super::{normal_project_id, read_project, route_database_path};
use crate::{
    Error, LibraryLocation, Result, schema,
    store::private_notes::{MAX_NOTES_BYTES, read_notes_file},
};
use jiff::Timestamp;
use serde::Serialize;
use sqlx::{Sqlite, SqliteConnection, Transaction};
use std::path::Path;

const PLAN_REVISION_PAGE_SIZE: usize = 25;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioSetPlan {
    pub project_id: String,
    pub coverage: Option<String>,
    pub open_questions: Option<String>,
    pub updated_at: Option<String>,
}

/// A saved revision of the private set plan.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioPlanRevision {
    pub revision: i64,
    pub coverage: Option<String>,
    pub open_questions: Option<String>,
    pub updated_at: String,
}

/// The presence of saved sections without reading their full text.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioPlanRevisionSummary {
    pub revision: i64,
    pub has_coverage: bool,
    pub has_open_questions: bool,
    pub updated_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioPlanRevisionPage {
    pub revisions: Vec<StudioPlanRevisionSummary>,
    pub next_before: Option<i64>,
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

    /// Read recent plan revisions without loading the text of every revision.
    pub async fn studio_plan_revisions(
        &self,
        project_id: &str,
        before: Option<i64>,
    ) -> Result<StudioPlanRevisionPage> {
        let project_id = normal_project_id(project_id)?;
        let through = match before {
            Some(before) if before > 0 => before - 1,
            None => i64::MAX,
            _ => {
                return Err(Error::InvalidStudioProject(
                    "Choose a positive plan revision",
                ));
            }
        };
        let limit = (PLAN_REVISION_PAGE_SIZE + 1) as i64;
        let mut read = self.open_studio_projects().await?;
        read_project(&mut read, &project_id).await?;
        let mut revisions = sqlx::query_as!(
            StudioPlanRevisionSummary,
            r#"SELECT revision, updated_at, coverage IS NOT NULL AS "has_coverage!: bool",
                      open_questions IS NOT NULL AS "has_open_questions!: bool"
               FROM studio_plan_revisions WHERE project_id = ? AND revision <= ?
               ORDER BY revision DESC LIMIT ?"#,
            project_id,
            through,
            limit,
        )
        .fetch_all(&mut *read)
        .await?;
        read.commit().await?;
        let has_more = revisions.len() > PLAN_REVISION_PAGE_SIZE;
        revisions.truncate(PLAN_REVISION_PAGE_SIZE);
        for revision in &mut revisions {
            revision.updated_at = format!("{:.9}", plan_timestamp(&revision.updated_at)?);
        }
        let next_before = revisions
            .last()
            .filter(|_| has_more)
            .map(|row| row.revision);
        Ok(StudioPlanRevisionPage {
            revisions,
            next_before,
        })
    }

    /// Read an earlier version without modifying the current plan.
    pub async fn studio_plan_revision(
        &self,
        project_id: &str,
        revision: i64,
    ) -> Result<StudioPlanRevision> {
        let project_id = normal_project_id(project_id)?;
        require_positive_revision(revision)?;
        let mut read = self.open_studio_projects().await?;
        read_project(&mut read, &project_id).await?;
        let plan = read_revision(&mut read, &project_id, revision).await?;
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
        let mut write = self.begin_active_plan_write(&project_id).await?;
        let plan = apply_plan_edit(&mut write, &project_id, edit).await?;
        write.commit().await?;
        Ok(plan)
    }

    /// Make a saved version the current plan while preserving the previous revisions.
    pub async fn restore_studio_plan_revision(
        &self,
        project_id: &str,
        revision: i64,
    ) -> Result<StudioSetPlan> {
        let project_id = normal_project_id(project_id)?;
        require_positive_revision(revision)?;
        let mut write = self.begin_active_plan_write(&project_id).await?;
        let previous = read_revision(&mut write, &project_id, revision).await?;
        use StudioPlanSectionEdit::{Clear, Set};
        let edit = StudioSetPlanEdit {
            coverage: previous.coverage.as_deref().map_or(Clear, Set),
            open_questions: previous.open_questions.as_deref().map_or(Clear, Set),
        };
        let plan = apply_plan_edit(&mut write, &project_id, edit).await?;
        write.commit().await?;
        Ok(plan)
    }

    async fn begin_active_plan_write(
        &self,
        project_id: &str,
    ) -> Result<Transaction<'static, Sqlite>> {
        schema::require_database_file(&route_database_path(self)?)?;
        let library = self.open().await?;
        let mut write = library.pool.begin_with("BEGIN IMMEDIATE").await?;
        let project = read_project(&mut write, project_id).await?;
        if project.archived_at.is_some() {
            return Err(Error::InvalidStudioProject(
                "Restore the archived Studio project before editing its set plan",
            ));
        }
        Ok(write)
    }
}

fn require_positive_revision(revision: i64) -> Result<()> {
    if revision <= 0 {
        return Err(Error::InvalidStudioProject(
            "Choose a positive plan revision",
        ));
    }
    Ok(())
}

async fn read_revision(
    read: &mut SqliteConnection,
    project_id: &str,
    revision: i64,
) -> Result<StudioPlanRevision> {
    let mut plan = sqlx::query_as!(
        StudioPlanRevision,
        "SELECT revision, coverage, open_questions, updated_at
             FROM studio_plan_revisions WHERE project_id = ? AND revision = ?",
        project_id,
        revision,
    )
    .fetch_optional(read)
    .await?
    .ok_or(Error::InvalidStudioProject(
        "That plan revision is unavailable",
    ))?;
    plan.updated_at = format!("{:.9}", plan_timestamp(&plan.updated_at)?);
    Ok(plan)
}

async fn apply_plan_edit(
    write: &mut SqliteConnection,
    project_id: &str,
    edit: StudioSetPlanEdit<'_>,
) -> Result<StudioSetPlan> {
    let current = latest_revision(write, project_id).await?;
    let current_coverage = current.as_ref().and_then(|row| row.coverage.as_deref());
    let current_questions = current
        .as_ref()
        .and_then(|row| row.open_questions.as_deref());
    let coverage = edit.coverage.apply(current_coverage)?;
    let open_questions = edit.open_questions.apply(current_questions)?;
    if coverage == current_coverage && open_questions == current_questions {
        return current_plan(project_id.to_owned(), current);
    }

    let now = Timestamp::now();
    let previous = current
        .as_ref()
        .map(|row| plan_timestamp(&row.updated_at))
        .transpose()?;
    let updated_at = format!("{:.9}", previous.map_or(now, |previous| now.max(previous)));
    append_plan_revision(write, project_id, coverage, open_questions, &updated_at).await?;
    read_plan(write, project_id).await
}

pub(super) async fn append_plan_revision(
    write: &mut SqliteConnection,
    project_id: &str,
    coverage: Option<&str>,
    open_questions: Option<&str>,
    updated_at: &str,
) -> Result<()> {
    sqlx::query!(
        "INSERT INTO studio_plan_revisions (project_id, revision, coverage, open_questions, updated_at)
         SELECT ?, COALESCE(MAX(revision), 0) + 1, ?, ?, ?
         FROM studio_plan_revisions WHERE project_id = ?",
        project_id,
        coverage,
        open_questions,
        updated_at,
        project_id,
    )
    .execute(write)
    .await?;
    Ok(())
}

pub(super) async fn read_plan(
    read: &mut SqliteConnection,
    project_id: &str,
) -> Result<StudioSetPlan> {
    current_plan(
        project_id.to_owned(),
        latest_revision(read, project_id).await?,
    )
}

async fn latest_revision(
    read: &mut SqliteConnection,
    project_id: &str,
) -> Result<Option<StudioPlanRevision>> {
    Ok(sqlx::query_as!(
        StudioPlanRevision,
        "SELECT revision, coverage, open_questions, updated_at
         FROM studio_plan_revisions WHERE project_id = ? ORDER BY revision DESC LIMIT 1",
        project_id
    )
    .fetch_optional(read)
    .await?)
}

fn plan_timestamp(value: &str) -> Result<Timestamp> {
    value
        .parse::<Timestamp>()
        .map_err(|_| Error::InvalidStoredValue("Invalid Studio set plan timestamp".into()))
}

fn current_plan(project_id: String, row: Option<StudioPlanRevision>) -> Result<StudioSetPlan> {
    let (coverage, open_questions, updated_at) = if let Some(row) = row {
        let updated_at = plan_timestamp(&row.updated_at)?;
        let empty = row.coverage.is_none() && row.open_questions.is_none();
        (
            row.coverage,
            row.open_questions,
            (!empty).then(|| format!("{updated_at:.9}")),
        )
    } else {
        (None, None, None)
    };
    Ok(StudioSetPlan {
        project_id,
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

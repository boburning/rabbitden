use super::{
    StudioProject, StudioProjectContext, insert_project, normal_project_id,
    plan::{append_plan_revision, read_plan, valid_plan_section},
    project_title, read_project, route_database_path,
};
use crate::{
    Error, Library, LibraryLocation, Result,
    backup::{StagedOutput, available_destination, file_error},
    paths::{open_no_follow, workspace_files},
    store::private_notes::MAX_NOTES_BYTES,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
};

const METADATA_VERSION: u16 = 1;
const PLAN_VERSION: u16 = 2;
const MAX_METADATA_PACKAGE_BYTES: u64 = 4 * 1024;
// Each byte of either UTF-8 section can take up to six bytes when JSON escapes it.
const MAX_PLAN_PACKAGE_BYTES: u64 = MAX_METADATA_PACKAGE_BYTES + 2 * 6 * MAX_NOTES_BYTES as u64;

#[derive(Deserialize, Serialize)]
enum StudioDraftFormat {
    #[serde(rename = "rabbitden-studio-draft")]
    StudioDraft,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct StudioDraftPackage {
    format: StudioDraftFormat,
    format_version: u16,
    pub title: String,
    pub context: StudioProjectContext,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<StudioDraftPlan>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct StudioDraftPlan {
    pub coverage: Option<String>,
    pub open_questions: Option<String>,
}

impl StudioDraftPlan {
    fn validate(&self) -> Result<()> {
        let sections = [self.coverage.as_deref(), self.open_questions.as_deref()];
        if sections.iter().all(Option::is_none)
            || sections
                .into_iter()
                .flatten()
                .any(|text| !valid_plan_section(text))
        {
            return Err(Error::InvalidStudioProject(
                "A portable set plan needs nonempty section text up to 64 KiB per section",
            ));
        }
        Ok(())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioDraftPackageReview {
    pub draft: StudioDraftPackage,
    pub package_sha256: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioDraftPackageExport {
    pub output: PathBuf,
    pub directory_sync_error: Option<String>,
}

impl LibraryLocation {
    /// Export the authored metadata and, when selected, the private plan as a new file.
    pub async fn export_studio_draft_package(
        &self,
        project_id: &str,
        path: &Path,
        include_plan: bool,
    ) -> Result<StudioDraftPackageExport> {
        let database = route_database_path(self)?;
        let project_id = normal_project_id(project_id)?;
        let mut read = self.open_studio_projects().await?;
        let project = read_project(&mut read, &project_id).await?;
        let plan = if include_plan {
            let saved = read_plan(&mut read, &project_id).await?;
            let plan = StudioDraftPlan {
                coverage: saved.coverage,
                open_questions: saved.open_questions,
            };
            plan.validate()?;
            Some(plan)
        } else {
            None
        };
        read.commit().await?;
        let draft = StudioDraftPackage {
            format: StudioDraftFormat::StudioDraft,
            format_version: if plan.is_some() {
                PLAN_VERSION
            } else {
                METADATA_VERSION
            },
            title: project.title,
            context: project.context,
            plan,
        };
        let path = path.to_owned();
        tokio::task::spawn_blocking(move || {
            let output = available_destination(&path)?;
            if workspace_files(&database).contains(&output) {
                return Err(Error::BackupDestinationInUse(output));
            }
            let parent = output.parent().ok_or(Error::InvalidStudioProject(
                "Choose a filename inside an existing folder",
            ))?;
            let staged = StagedOutput::new(parent)?;
            let mut file = staged.file();
            serde_json::to_writer_pretty(&mut file, &draft)?;
            file.write_all(b"\n")
                .map_err(|error| file_error(staged.path(), error))?;
            let directory_sync_error = staged
                .publish_with_directory_sync(&output)?
                .map(|error| error.to_string());
            Ok(StudioDraftPackageExport {
                output,
                directory_sync_error,
            })
        })
        .await?
    }

    /// Import the exact reviewed package as a separate active draft.
    pub async fn import_studio_draft_package(
        &self,
        path: &Path,
        reviewed_sha256: &str,
    ) -> Result<StudioProject> {
        if reviewed_sha256.len() != 64
            || !reviewed_sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return Err(Error::InvalidStudioProject(
                "Use the package SHA-256 shown in the draft review",
            ));
        }
        let database = match self {
            Self::Channel(channel) => channel.checked_database_path()?,
            Self::Explicit(database) => database.clone(),
        };
        let review = read_studio_draft_package(path, Some(database)).await?;
        if !review.package_sha256.eq_ignore_ascii_case(reviewed_sha256) {
            return Err(Error::InvalidStudioProject(
                "The draft package changed. Review it again before importing",
            ));
        }
        let library = self.open().await?;
        import_draft(&library, review.draft).await
    }
}

async fn import_draft(library: &Library, draft: StudioDraftPackage) -> Result<StudioProject> {
    let mut write = library.pool.begin_with("BEGIN IMMEDIATE").await?;
    let project = insert_project(&mut write, &draft.title, draft.context).await?;
    if let Some(plan) = draft.plan {
        append_plan_revision(
            &mut write,
            &project.project_id,
            plan.coverage.as_deref(),
            plan.open_questions.as_deref(),
            &project.updated_at,
        )
        .await?;
    }
    write.commit().await?;
    Ok(project)
}

/// Inspect and fingerprint a package without opening a workspace for changes.
pub async fn review_studio_draft_package(path: &Path) -> Result<StudioDraftPackageReview> {
    read_studio_draft_package(path, None).await
}

async fn read_studio_draft_package(
    path: &Path,
    database: Option<PathBuf>,
) -> Result<StudioDraftPackageReview> {
    let path = path.to_owned();
    tokio::task::spawn_blocking(move || {
        let handle = open_no_follow(&path)
            .and_then(same_file::Handle::from_file)
            .map_err(|error| file_error(&path, error))?;
        let file = handle.as_file();
        if !file.metadata().map_err(|error| file_error(&path, error))?.is_file() {
            return Err(Error::InvalidStudioProject("Choose a regular draft package file"));
        }
        if let Some(database) = database {
            for reserved in workspace_files(&database) {
                match open_no_follow(&reserved).and_then(same_file::Handle::from_file) {
                    Ok(workspace_file) if workspace_file == handle => {
                        return Err(Error::InvalidStudioProject(
                            "Choose a draft package outside the destination’s database and sidecar files",
                        ));
                    }
                    Ok(_) => (),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
                    Err(error) => return Err(file_error(&reserved, error)),
                }
            }
        }
        let mut bytes = Vec::new();
        file.take(MAX_PLAN_PACKAGE_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| file_error(&path, error))?;
        if bytes.len() as u64 > MAX_PLAN_PACKAGE_BYTES {
            return Err(Error::InvalidStudioProject("The Studio draft package is too large"));
        }
        let mut draft: StudioDraftPackage = serde_json::from_slice(&bytes).map_err(|_| {
            Error::InvalidStudioProject("Choose a valid RAbbitDen Studio draft package")
        })?;
        match (draft.format_version, &draft.plan) {
            (METADATA_VERSION, None) if bytes.len() as u64 <= MAX_METADATA_PACKAGE_BYTES => (),
            (PLAN_VERSION, Some(plan)) => plan.validate()?,
            (METADATA_VERSION, None) => {
                return Err(Error::InvalidStudioProject(
                    "Studio title and reference packages can be at most 4 KiB",
                ));
            }
            (METADATA_VERSION | PLAN_VERSION, _) => {
                return Err(Error::InvalidStudioProject(
                    "The Studio draft package version does not match its plan contents",
                ));
            }
            _ => return Err(Error::InvalidStudioProject(
                "This Studio draft package version is unsupported",
            )),
        }
        draft.title = project_title(&draft.title)?.to_owned();
        draft.context.validate()?;
        Ok(StudioDraftPackageReview {
            draft,
            package_sha256: hex::encode(Sha256::digest(&bytes)),
        })
    })
    .await?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn imported_project_is_rolled_back_when_its_plan_cannot_be_saved() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path().join("library.sqlite3"))
            .await
            .unwrap();
        sqlx::query(
            "CREATE TRIGGER refuse_imported_plan BEFORE INSERT ON studio_plan_revisions
             BEGIN SELECT RAISE(ABORT, 'fixture refused the plan'); END",
        )
        .execute(&library.pool)
        .await
        .unwrap();
        let draft = StudioDraftPackage {
            format: StudioDraftFormat::StudioDraft,
            format_version: PLAN_VERSION,
            title: "Portable draft".into(),
            context: StudioProjectContext::default(),
            plan: Some(StudioDraftPlan {
                coverage: Some("Private routes".into()),
                open_questions: None,
            }),
        };
        let result = import_draft(&library, draft).await;
        assert!(
            matches!(result, Err(Error::Database(source)) if source.to_string().contains("fixture refused the plan"))
        );
        let projects: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM studio_projects")
            .fetch_one(&library.pool)
            .await
            .unwrap();
        assert_eq!(projects, 0);
    }
}

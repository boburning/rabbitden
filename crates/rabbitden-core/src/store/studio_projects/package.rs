use super::{StudioProject, StudioProjectContext, project_title, route_database_path};
use crate::{
    Error, LibraryLocation, Result,
    backup::{StagedOutput, available_destination, file_error},
    paths::{open_no_follow, workspace_files},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
};

const VERSION: u16 = 1;
const MAX_PACKAGE_BYTES: u64 = 4 * 1024;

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
    /// Export the authored metadata of one local draft as a new file.
    pub async fn export_studio_draft_package(
        &self,
        project_id: &str,
        path: &Path,
    ) -> Result<StudioDraftPackageExport> {
        let database = route_database_path(self)?;
        let project = self.studio_project(project_id).await?;
        let draft = StudioDraftPackage {
            format: StudioDraftFormat::StudioDraft,
            format_version: VERSION,
            title: project.title,
            context: project.context,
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
        self.create_studio_project(&review.draft.title, review.draft.context)
            .await
    }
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
        file.take(MAX_PACKAGE_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| file_error(&path, error))?;
        if bytes.len() as u64 > MAX_PACKAGE_BYTES {
            return Err(Error::InvalidStudioProject(
                "Studio draft packages can be at most 4 KiB",
            ));
        }
        let mut draft: StudioDraftPackage = serde_json::from_slice(&bytes).map_err(|_| {
            Error::InvalidStudioProject("Choose a valid RAbbitDen Studio draft package")
        })?;
        if draft.format_version != VERSION {
            return Err(Error::InvalidStudioProject(
                "This Studio draft package version is unsupported",
            ));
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

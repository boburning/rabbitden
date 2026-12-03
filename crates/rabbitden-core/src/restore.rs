use crate::{
    Error, Result, WorkspaceRestorePlan, WorkspaceRestoreStatus,
    backup::{
        StagedDatabase, file_error, inspect_workspace_backup, open_staged_database,
        verify_backup_container,
    },
    channel::{DATABASE, is_default_workspace_directory},
    jobs,
    paths::{open_no_follow, workspace_files},
};
use same_file::Handle;
use sha2::{Digest, Sha256};
use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

/// Verify a backup and preview keeping it as a separate local workspace.
pub async fn preview_workspace_restore(
    backup: impl AsRef<Path>,
    directory: impl AsRef<Path>,
) -> Result<WorkspaceRestorePlan> {
    let source = canonicalize(backup.as_ref())?;
    let target = destination(directory.as_ref())?;
    #[expect(
        clippy::expect_used,
        reason = "destination joins the workspace filename onto an existing canonical directory"
    )]
    let parent = target
        .parent()
        .expect("the destination has an existing directory");
    let directory = retained_identity(parent)?;
    let (staged, digest) = capture(&source, std::env::temp_dir()).await?;
    let preview = plan(&source, &target, &directory, &staged, &digest).await?;
    if directory != retained_identity(parent)? {
        return Err(Error::WorkspaceRestoreChanged);
    }
    Ok(preview)
}

/// Publish a separate local workspace only when the reviewed preview still matches.
pub async fn restore_workspace_backup(
    backup: impl AsRef<Path>,
    directory: impl AsRef<Path>,
    reviewed_fingerprint: &str,
) -> Result<WorkspaceRestorePlan> {
    let source = canonicalize(backup.as_ref())?;
    let target = destination(directory.as_ref())?;
    #[expect(
        clippy::expect_used,
        reason = "destination joins the workspace filename onto an existing canonical directory"
    )]
    let parent = target
        .parent()
        .expect("the destination has an existing directory");
    let directory = retained_identity(parent)?;
    require_ready(destination_status(&target, &directory)?)?;
    let (staged, digest) = capture(&source, parent.into()).await?;
    let mut preview = plan(&source, &target, &directory, &staged, &digest).await?;
    require_ready(preview.status)?;
    if preview.fingerprint.as_deref() != Some(reviewed_fingerprint) {
        return Err(Error::WorkspaceRestoreChanged);
    }

    let workspace = open_staged_database(staged.path()).await?;
    jobs::recover(&workspace).await?;
    let mut transaction = workspace.begin().await?;
    sqlx::query("DROP TABLE workspace_backup")
        .execute(&mut *transaction)
        .await?;
    sqlx::query("PRAGMA application_id = 0")
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    workspace.close().await;
    if directory != retained_identity(parent)? {
        return Err(Error::WorkspaceRestoreChanged);
    }
    require_ready(destination_status(&target, &directory)?)?;
    staged.publish(&target).map_err(|error| match error {
        Error::BackupDestinationInUse(_) => {
            Error::WorkspaceRestoreUnavailable("Another process claimed the destination")
        }
        error => error,
    })?;
    preview.status = WorkspaceRestoreStatus::Restored;
    preview.fingerprint = None;
    Ok(preview)
}

async fn plan(
    source: &Path,
    target: &Path,
    directory: &Handle,
    staged: &StagedDatabase,
    digest: &[u8; 32],
) -> Result<WorkspaceRestorePlan> {
    let mut backup = inspect_workspace_backup(staged.path()).await?;
    backup.path = path_text(source)?.into();
    let database_path = path_text(target)?.to_owned();
    let status = if backup.source_platform != std::env::consts::OS {
        WorkspaceRestoreStatus::DifferentPlatform
    } else {
        destination_status(target, directory)?
    };
    let fingerprint = if status == WorkspaceRestoreStatus::Ready {
        // A preview is local to this build and filesystem. Reuse same-file's
        // identity rules, and add creation time when the filesystem supplies it.
        #[expect(
            clippy::expect_used,
            reason = "both plan callers pass a target constructed by destination"
        )]
        let parent = target
            .parent()
            .expect("the destination has an existing directory");
        let metadata = directory
            .as_file()
            .metadata()
            .map_err(|error| file_error(parent, error))?;
        let mut identity = DefaultHasher::new();
        directory.hash(&mut identity);
        metadata.created().ok().hash(&mut identity);
        let mut hash = Sha256::new();
        hash.update(b"rabbitden-keep-both-restore-v1\0");
        hash.update(digest);
        hash.update(identity.finish().to_be_bytes());
        hash.update((backup.path.len() as u64).to_be_bytes());
        hash.update(backup.path.as_bytes());
        hash.update(database_path.as_bytes());
        Some(hex::encode(hash.finalize()))
    } else {
        None
    };
    Ok(WorkspaceRestorePlan {
        backup,
        database_path,
        status,
        fingerprint,
    })
}

async fn capture(source: &Path, temporary_parent: PathBuf) -> Result<(StagedDatabase, [u8; 32])> {
    let path = source.to_path_buf();
    tokio::task::spawn_blocking(move || {
        verify_backup_container(&path)?;
        let staged = StagedDatabase::new(&temporary_parent)?;
        let mut source = retained_identity(&path)?;
        let input = source.as_file_mut();
        let metadata = input.metadata().map_err(|error| file_error(&path, error))?;
        if !metadata.is_file() {
            return Err(file_error(
                &path,
                io::Error::other("Select a regular backup file"),
            ));
        }
        let mut output = staged.file();
        let mut hash = Sha256::new();
        let mut buffer = [0_u8; 64 * 1024];
        let mut copied = 0_u64;
        loop {
            let count = input
                .read(&mut buffer)
                .map_err(|error| file_error(&path, error))?;
            if count == 0 {
                break;
            }
            output
                .write_all(&buffer[..count])
                .map_err(|error| file_error(staged.path(), error))?;
            hash.update(&buffer[..count]);
            copied += count as u64;
        }
        let after = input.metadata().map_err(|error| file_error(&path, error))?;
        let current = retained_identity(&path)?;
        if source != current
            || copied != metadata.len()
            || metadata.len() != after.len()
            || metadata.modified().ok() != after.modified().ok()
        {
            return Err(Error::WorkspaceRestoreChanged);
        }
        verify_backup_container(&path)?;
        Ok((staged, hash.finalize().into()))
    })
    .await
    .map_err(|error| file_error(source, io::Error::other(error)))?
}

fn destination(directory: &Path) -> Result<PathBuf> {
    let canonical = canonicalize(directory)?;
    if !canonical.is_dir() {
        return Err(file_error(
            directory,
            io::Error::other("Select an existing workspace directory"),
        ));
    }
    Ok(canonical.join(DATABASE))
}

fn destination_status(target: &Path, directory: &Handle) -> Result<WorkspaceRestoreStatus> {
    if is_default_workspace_directory(directory)? {
        return Ok(WorkspaceRestoreStatus::ReservedDestination);
    }
    for file in workspace_files(target) {
        match fs::symlink_metadata(&file) {
            Ok(_) => return Ok(WorkspaceRestoreStatus::DestinationInUse),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(file_error(&file, error)),
        }
    }
    Ok(WorkspaceRestoreStatus::Ready)
}

fn require_ready(status: WorkspaceRestoreStatus) -> Result<()> {
    match status {
        WorkspaceRestoreStatus::Ready => Ok(()),
        WorkspaceRestoreStatus::DestinationInUse => Err(Error::WorkspaceRestoreUnavailable(
            "The selected directory already contains workspace files",
        )),
        WorkspaceRestoreStatus::ReservedDestination => Err(Error::WorkspaceRestoreUnavailable(
            "Select a separate directory outside the default stable and preview workspaces",
        )),
        WorkspaceRestoreStatus::DifferentPlatform => Err(Error::WorkspaceRestoreUnavailable(
            "This local backup was made on a different operating system",
        )),
        WorkspaceRestoreStatus::Restored => unreachable!("a restored workspace is not a preview"),
    }
}

fn path_text(path: &Path) -> Result<&str> {
    path.to_str()
        .ok_or_else(|| Error::UnsupportedPath(path.into()))
}

fn canonicalize(path: &Path) -> Result<PathBuf> {
    fs::canonicalize(path).map_err(|error| file_error(path, error))
}

fn retained_identity(path: &Path) -> Result<Handle> {
    open_no_follow(path)
        .and_then(Handle::from_file)
        .map_err(|error| file_error(path, error))
}

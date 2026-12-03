use crate::{
    Channel, Error, Result, WorkspaceBackup, WorkspaceRestorePlan, WorkspaceRestoreStatus,
    backup::{
        StagedOutput, file_error, inspect_workspace_backup, open_staged_database,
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
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

mod comparison;
mod replacement;

pub use replacement::{
    WorkspaceReplacementReceipt, WorkspaceReplacementReview, preview_workspace_replacement,
    preview_workspace_replacement_undo, replace_workspace, undo_workspace_replacement,
};

/// A separate local directory or the default storage of a deliberately chosen channel.
#[derive(Clone, Copy)]
pub enum WorkspaceRestoreTarget<'a> {
    Directory(&'a Path),
    Channel(Channel),
}

struct Destination {
    database: PathBuf,
    anchor: PathBuf,
    identity: Handle,
    channel: Option<Channel>,
}

/// Verify a backup and preview restoring it to an unused local workspace.
pub async fn preview_workspace_restore(
    backup: impl AsRef<Path>,
    target: WorkspaceRestoreTarget<'_>,
) -> Result<WorkspaceRestorePlan> {
    let source = canonicalize(backup.as_ref())?;
    let destination = Destination::resolve(target)?;
    let (staged, digest) = capture(&source, std::env::temp_dir()).await?;
    let preview = plan(&source, &destination, &staged, &digest).await?;
    destination.verify(target, false)?;
    Ok(preview)
}

/// Back up the current contents of the occupied workspace selected in restore review.
pub async fn backup_restore_destination(
    target: WorkspaceRestoreTarget<'_>,
    reviewed_database_path: &str,
    output: impl AsRef<Path>,
) -> Result<WorkspaceBackup> {
    let destination = Destination::resolve(target)?;
    if path_text(&destination.database)? != reviewed_database_path
        || destination.status()? != WorkspaceRestoreStatus::DestinationInUse
        || !fs::symlink_metadata(&destination.database).is_ok_and(|metadata| metadata.is_file())
    {
        return Err(Error::WorkspaceRestoreChanged);
    }
    destination.verify(target, false)?;
    crate::backup::create_resolved(&destination.database, destination.channel, output.as_ref())
        .await
}

/// Publish an unused local workspace only when the reviewed preview still matches.
pub async fn restore_workspace_backup(
    backup: impl AsRef<Path>,
    target: WorkspaceRestoreTarget<'_>,
    reviewed_fingerprint: &str,
) -> Result<WorkspaceRestorePlan> {
    let source = canonicalize(backup.as_ref())?;
    let destination = Destination::resolve(target)?;
    require_ready(destination.status()?)?;
    let (staged, digest) = capture(&source, destination.anchor.clone()).await?;
    let mut preview = plan(&source, &destination, &staged, &digest).await?;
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
    destination.prepare(target)?;
    require_ready(destination.status()?)?;
    staged
        .publish(&destination.database)
        .map_err(|error| match error {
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
    destination: &Destination,
    staged: &StagedOutput,
    digest: &[u8; 32],
) -> Result<WorkspaceRestorePlan> {
    verify_staged_rollback_header(staged.path())?;
    let mut backup = inspect_workspace_backup(staged.path()).await?;
    backup.path = path_text(source)?.into();
    let database_path = path_text(&destination.database)?.to_owned();
    let status = if backup.source_platform != std::env::consts::OS {
        WorkspaceRestoreStatus::DifferentPlatform
    } else {
        destination.status()?
    };
    let fingerprint = if status == WorkspaceRestoreStatus::Ready {
        // A preview is local to this build and filesystem. Reuse same-file's
        // identity rules, and add creation time when the filesystem supplies it.
        let metadata = destination
            .identity
            .as_file()
            .metadata()
            .map_err(|error| file_error(&destination.anchor, error))?;
        let mut identity = DefaultHasher::new();
        destination.identity.hash(&mut identity);
        metadata.created().ok().hash(&mut identity);
        let mut hash = Sha256::new();
        hash.update(b"rabbitden-workspace-restore-v2\0");
        hash.update(digest);
        hash.update(identity.finish().to_be_bytes());
        hash.update((backup.path.len() as u64).to_be_bytes());
        hash.update(backup.path.as_bytes());
        hash.update(destination.channel.map_or("directory", Channel::name));
        hash.update(database_path.as_bytes());
        Some(hex::encode(hash.finalize()))
    } else {
        None
    };
    let inventory_comparison = if status == WorkspaceRestoreStatus::DestinationInUse {
        comparison::occupied_inventory(staged.path(), &destination.database).await?
    } else {
        None
    };
    Ok(WorkspaceRestorePlan {
        backup,
        database_path,
        destination_channel: destination.channel,
        status,
        fingerprint,
        inventory_comparison,
    })
}

fn verify_staged_rollback_header(staged: &Path) -> Result<()> {
    let mut copy = open_no_follow(staged).map_err(|source| file_error(staged, source))?;
    let mut versions = [0; 2];
    // SQLite's write and read format versions are bytes 18 and 19. Inspect
    // these only on the private staged copy, where no live workspace can use them.
    copy.seek(SeekFrom::Start(18))
        .and_then(|_| copy.read_exact(&mut versions))
        .map_err(|source| file_error(staged, source))?;
    if versions != [1, 1] {
        return Err(Error::InvalidWorkspaceBackup(
            "The backup write and read format must use a standalone rollback journal",
        ));
    }
    Ok(())
}

async fn capture(source: &Path, temporary_parent: PathBuf) -> Result<(StagedOutput, [u8; 32])> {
    verify_backup_container(source).await?;
    let path = source.to_path_buf();
    let captured = tokio::task::spawn_blocking(move || {
        let staged = StagedOutput::new(&temporary_parent)?;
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
        Ok((staged, hash.finalize().into()))
    })
    .await
    .map_err(|error| file_error(source, io::Error::other(error)))??;
    verify_backup_container(source).await?;
    Ok(captured)
}

impl Destination {
    fn resolve(target: WorkspaceRestoreTarget<'_>) -> Result<Self> {
        let (path, channel) = match target {
            WorkspaceRestoreTarget::Directory(directory) => (directory.join(DATABASE), None),
            WorkspaceRestoreTarget::Channel(channel) => {
                (channel.checked_database_path()?, Some(channel))
            }
        };
        let directory = path.parent().ok_or(Error::WorkspaceRestoreUnavailable(
            "Select a workspace directory",
        ))?;
        let (existing, anchor) = existing_directory(directory, channel.is_some())?;
        let suffix = directory
            .strip_prefix(existing)
            .map_err(|_| Error::WorkspaceRestoreChanged)?;
        let database = anchor.join(suffix).join(DATABASE);
        let identity = retained_identity(&anchor)?;
        Ok(Self {
            database,
            anchor,
            identity,
            channel,
        })
    }

    fn verify(&self, target: WorkspaceRestoreTarget<'_>, created_directory: bool) -> Result<()> {
        let current = Self::resolve(target)?;
        if current.database != self.database
            || (!created_directory && current.anchor != self.anchor)
            || self.identity != retained_identity(&self.anchor)?
        {
            return Err(Error::WorkspaceRestoreChanged);
        }
        Ok(())
    }

    fn prepare(&self, target: WorkspaceRestoreTarget<'_>) -> Result<()> {
        self.verify(target, false)?;
        if self.channel.is_some() {
            let directory = self
                .database
                .parent()
                .ok_or(Error::WorkspaceRestoreChanged)?;
            fs::create_dir_all(directory).map_err(|error| file_error(directory, error))?;
            self.verify(target, true)?;
            #[cfg(unix)]
            self.sync_created_parents(directory)?;
        }
        Ok(())
    }

    #[cfg(unix)]
    fn sync_created_parents(&self, directory: &Path) -> Result<()> {
        // The staged publisher syncs the final directory. Persist the entries
        // for any new directories all the way to the pre-existing anchor.
        let mut current = directory;
        while current != self.anchor {
            current = current.parent().ok_or(Error::WorkspaceRestoreChanged)?;
            fs::File::open(current)
                .and_then(|directory| directory.sync_all())
                .map_err(|error| file_error(current, error))?;
        }
        Ok(())
    }

    fn status(&self) -> Result<WorkspaceRestoreStatus> {
        if self.channel.is_none() && is_default_workspace_directory(&self.identity)? {
            return Ok(WorkspaceRestoreStatus::ReservedDestination);
        }
        for file in workspace_files(&self.database) {
            match fs::symlink_metadata(&file) {
                Ok(_) => return Ok(WorkspaceRestoreStatus::DestinationInUse),
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(file_error(&file, error)),
            }
        }
        Ok(WorkspaceRestoreStatus::Ready)
    }
}

fn existing_directory(directory: &Path, allow_missing: bool) -> Result<(&Path, PathBuf)> {
    for candidate in directory.ancestors() {
        match fs::canonicalize(candidate) {
            Ok(anchor) if anchor.is_dir() => return Ok((candidate, anchor)),
            Ok(_) => break,
            Err(error) if allow_missing && error.kind() == io::ErrorKind::NotFound => (),
            Err(error) => return Err(file_error(candidate, error)),
        }
    }
    Err(Error::WorkspaceRestoreUnavailable(
        "Select an existing workspace directory",
    ))
}

fn require_ready(status: WorkspaceRestoreStatus) -> Result<()> {
    match status {
        WorkspaceRestoreStatus::Ready => Ok(()),
        WorkspaceRestoreStatus::DestinationInUse => Err(Error::WorkspaceRestoreUnavailable(
            "The selected directory already contains workspace files",
        )),
        WorkspaceRestoreStatus::ReservedDestination => Err(Error::WorkspaceRestoreUnavailable(
            "Choose a separate directory or explicitly select the destination channel",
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

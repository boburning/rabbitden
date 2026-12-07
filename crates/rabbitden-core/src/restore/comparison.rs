use super::path_text;
use crate::{
    Error, InventoryDifferenceCounts, Result, WorkspaceInventoryComparison,
    schema::{inspect_workspace, open_read_only},
};
use sqlx::{SqliteConnection, SqlitePool};
use std::{fs, path::Path};

pub(super) async fn occupied_inventory(
    backup: &Path,
    destination: &Path,
) -> Result<Option<WorkspaceInventoryComparison>> {
    match compare(backup, destination).await {
        Err(error @ Error::WorkspaceRestoreChanged) => Err(error),
        // An occupied location can contain a corrupt database, an older schema,
        // or just sidecars. It still blocks restore even without a comparison.
        Err(_) => Ok(None),
        Ok(result) => Ok(result),
    }
}

async fn compare(
    backup: &Path,
    destination: &Path,
) -> Result<Option<WorkspaceInventoryComparison>> {
    if !fs::symlink_metadata(destination)
        .is_ok_and(|metadata| metadata.is_file() && !metadata.file_type().is_symlink())
    {
        return Ok(None);
    }
    let identity = workspace_file_identity(destination)?;
    let pool = open_read_only(destination).await?;
    let result = query_inventory(backup, destination, &pool).await;
    // Close the attached backup before its temporary file is removed.
    pool.close().await;
    if workspace_file_identity(destination).is_ok_and(|current| current == identity) {
        result
    } else {
        Err(Error::WorkspaceRestoreChanged)
    }
}

#[cfg(unix)]
pub(super) fn workspace_file_identity(path: &Path) -> Result<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;

    // Closing a separately opened descriptor would release this process's
    // POSIX locks on an occupied SQLite database, including a live app pool.
    let metadata =
        fs::symlink_metadata(path).map_err(|error| crate::backup::file_error(path, error))?;
    if !metadata.is_file() {
        return Err(Error::WorkspaceRestoreChanged);
    }
    Ok((metadata.dev(), metadata.ino()))
}

#[cfg(windows)]
pub(super) fn workspace_file_identity(path: &Path) -> Result<same_file::Handle> {
    super::retained_identity(path)
}

async fn query_inventory(
    backup: &Path,
    destination: &Path,
    pool: &SqlitePool,
) -> Result<Option<WorkspaceInventoryComparison>> {
    let mut read = pool.begin().await?;
    if !inspect_workspace(&mut read, destination).await? {
        return Ok(None);
    }

    // The incoming database is the private, already-validated backup snapshot.
    // Both counts read the same occupied workspace snapshot, including its WAL.
    sqlx::query("ATTACH DATABASE ? AS incoming")
        .bind(path_text(backup)?)
        .execute(&mut *read)
        .await?;
    Ok(Some(attached_inventory(&mut read).await?))
}

pub(super) async fn attached_inventory(
    read: &mut SqliteConnection,
) -> Result<WorkspaceInventoryComparison> {
    let roots = counts(
        read,
        "SELECT count(*) FILTER (WHERE local.id IS NULL),
                count(*) FILTER (WHERE saved.id IS NULL),
                count(*) FILTER (WHERE saved.id IS NOT NULL AND local.id IS NOT NULL
                    AND (saved.locator IS NOT local.locator OR saved.storage_kind IS NOT local.storage_kind
                        OR saved.windows_ntfs_identity IS NOT local.windows_ntfs_identity))
         FROM main.library_roots AS local
         FULL OUTER JOIN incoming.library_roots AS saved ON local.id = saved.id",
    )
    .await?;
    let files = counts(
        read,
        "SELECT count(*) FILTER (WHERE local.id IS NULL),
                count(*) FILTER (WHERE saved.id IS NULL),
                count(*) FILTER (WHERE saved.id IS NOT NULL AND local.id IS NOT NULL
                    AND (saved.root_id IS NOT local.root_id OR saved.path IS NOT local.path
                        OR saved.relative_path IS NOT local.relative_path
                        OR saved.file_name IS NOT local.file_name OR saved.extension IS NOT local.extension
                        OR saved.size_bytes IS NOT local.size_bytes OR saved.sha256 IS NOT local.sha256
                        OR saved.availability IS NOT local.availability))
         FROM main.library_entries AS local
         FULL OUTER JOIN incoming.library_entries AS saved ON local.id = saved.id",
    )
    .await?;
    let save_snapshots = counts(
        read,
        "SELECT count(*) FILTER (WHERE local.id IS NULL),
                count(*) FILTER (WHERE saved.id IS NULL),
                count(*) FILTER (WHERE saved.id IS NOT NULL AND local.id IS NOT NULL
                    AND (saved.copy_id IS NOT local.copy_id OR saved.copy_sha256 IS NOT local.copy_sha256
                        OR saved.file_name IS NOT local.file_name OR saved.captured_at IS NOT local.captured_at
                        OR saved.size_bytes IS NOT local.size_bytes OR saved.sha256 IS NOT local.sha256
                        OR saved.context IS NOT local.context))
         FROM main.save_snapshots AS local
         FULL OUTER JOIN incoming.save_snapshots AS saved ON local.id = saved.id",
    )
    .await?;
    let practice_plans = counts(
        read,
        "SELECT count(*) FILTER (WHERE local.id IS NULL),
                count(*) FILTER (WHERE saved.id IS NULL),
                count(*) FILTER (WHERE saved.id IS NOT NULL AND local.id IS NOT NULL
                    AND (saved.snapshot_id IS NOT local.snapshot_id OR saved.title IS NOT local.title
                         OR saved.created_at IS NOT local.created_at))
         FROM main.practice_plans AS local
         FULL OUTER JOIN incoming.practice_plans AS saved ON local.id = saved.id",
    )
    .await?;
    let practice_attempts = counts(
        read,
        "SELECT count(*) FILTER (WHERE local.plan_id IS NULL),
                count(*) FILTER (WHERE saved.plan_id IS NULL),
                count(*) FILTER (WHERE saved.plan_id IS NOT NULL AND local.plan_id IS NOT NULL
                    AND (saved.notes IS NOT local.notes OR saved.recorded_at IS NOT local.recorded_at))
         FROM main.practice_attempts AS local
         FULL OUTER JOIN incoming.practice_attempts AS saved
           ON local.plan_id = saved.plan_id AND local.attempt = saved.attempt",
    )
    .await?;
    Ok(WorkspaceInventoryComparison {
        roots,
        files,
        save_snapshots,
        practice_plans,
        practice_attempts,
    })
}

pub(super) async fn attached_pending_copies(
    read: &mut SqliteConnection,
) -> Result<InventoryDifferenceCounts> {
    counts(
        read,
        "SELECT count(*) FILTER (WHERE local.id IS NULL),
                count(*) FILTER (WHERE saved.id IS NULL),
                count(*) FILTER (WHERE saved.id IS NOT NULL AND local.id IS NOT NULL
                    AND (saved.root_id IS NOT local.root_id OR saved.relative_path IS NOT local.relative_path))
         FROM main.portable_copy_anchors AS local
         FULL OUTER JOIN incoming.portable_copy_anchors AS saved ON local.id = saved.id",
    )
    .await
}

async fn counts(
    connection: &mut SqliteConnection,
    query: &'static str,
) -> Result<InventoryDifferenceCounts> {
    let (only_in_backup, only_in_destination, changed) =
        sqlx::query_as::<_, (i64, i64, i64)>(query)
            .fetch_one(connection)
            .await?;
    Ok(InventoryDifferenceCounts {
        only_in_backup: only_in_backup as u64,
        only_in_destination: only_in_destination as u64,
        changed: changed as u64,
    })
}

use super::{path_text, retained_identity};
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
    let identity = retained_identity(destination)?;
    let pool = open_read_only(destination).await?;
    let result = query_inventory(backup, destination, &pool).await;
    // Close the attached backup before its temporary file is removed.
    pool.close().await;
    if retained_identity(destination).is_ok_and(|current| current == identity) {
        result
    } else {
        Err(Error::WorkspaceRestoreChanged)
    }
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
    let roots = counts(
        &mut read,
        "SELECT count(*) FILTER (WHERE local.id IS NULL),
                count(*) FILTER (WHERE saved.id IS NULL),
                count(*) FILTER (WHERE saved.id IS NOT NULL AND local.id IS NOT NULL
                    AND (saved.locator IS NOT local.locator OR saved.storage_kind IS NOT local.storage_kind))
         FROM main.library_roots AS local
         FULL OUTER JOIN incoming.library_roots AS saved ON local.id = saved.id",
    )
    .await?;
    let files = counts(
        &mut read,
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
    Ok(Some(WorkspaceInventoryComparison { roots, files }))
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

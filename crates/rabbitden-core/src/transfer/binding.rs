use super::{ROW_BATCH, invalid, open_portable, require_root, root_copies, verify, verify_id};
use crate::{Error, Result, backup::file_error, jobs, paths::try_claim_scan, scanner};
use serde::Serialize;
use sqlx::{SqliteConnection, SqlitePool};
use std::{fs, path::Path};

/// A local folder binding with imported copy identities awaiting observation.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableBinding {
    pub root_id: String,
    pub folder: String,
    pub copy_count: u64,
}

pub(crate) async fn bind_root(
    workspace: &SqlitePool,
    database: &Path,
    artifact: &Path,
    root: &str,
    folder: &Path,
) -> Result<PortableBinding> {
    verify_id(root)?;
    let pool = open_portable(artifact).await?;
    let result = async {
        let mut read = pool.begin().await?;
        verify(&mut read).await?;
        require_root(&mut read, root).await?;
        write_binding(workspace, database, &mut read, root, folder).await
    }
    .await;
    pool.close().await;
    result
}

async fn write_binding(
    workspace: &SqlitePool,
    database: &Path,
    read: &mut SqliteConnection,
    root: &str,
    folder: &Path,
) -> Result<PortableBinding> {
    let folder = fs::canonicalize(folder).map_err(|error| file_error(folder, error))?;
    let folder_text = folder
        .to_str()
        .ok_or_else(|| Error::UnsupportedPath(folder.clone()))?;
    let selected =
        scanner::open_root_directory(&folder).map_err(|error| file_error(&folder, error))?;
    let _scan_lock = try_claim_scan(database)?.ok_or(Error::ScanInProgress)?;
    let mut write = workspace.begin_with("BEGIN IMMEDIATE").await?;
    let result = async {
        let path_in_use: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM library_roots WHERE locator = ?)")
                .bind(folder_text)
                .fetch_one(&mut *write)
                .await?;
        if path_in_use {
            return Err(Error::RootPathInUse(folder.clone()));
        }
        let root_written = sqlx::query(
            "INSERT INTO library_roots (id, locator, added_at)
             VALUES (?, ?, ?) ON CONFLICT(id) DO NOTHING",
        )
        .bind(root)
        .bind(folder_text)
        .bind(jobs::now())
        .execute(&mut *write)
        .await?;
        if root_written.rows_affected() == 0 {
            return Err(invalid("This workspace already contains the folder ID"));
        }
        let copy_count = write_anchors(read, &mut write, root).await?;
        scanner::verify_root(&folder, Some(&selected))
            .map_err(|error| file_error(&folder, error))?;
        Ok(PortableBinding {
            root_id: root.into(),
            folder: folder_text.into(),
            copy_count,
        })
    }
    .await;
    match result {
        Ok(binding) => {
            write.commit().await?;
            Ok(binding)
        }
        Err(error) => {
            write.rollback().await?;
            Err(error)
        }
    }
}

async fn write_anchors(
    read: &mut SqliteConnection,
    write: &mut SqliteConnection,
    root: &str,
) -> Result<u64> {
    let mut count = 0;
    let mut after = String::new();
    loop {
        let copies = root_copies(read, root, &after, ROW_BATCH).await?;
        let Some(last) = copies.last() else {
            return Ok(count);
        };
        let batch = serde_json::to_string(&copies)?;
        let inserted = sqlx::query(
            "INSERT INTO portable_copy_anchors (id, root_id, relative_path)
             SELECT value ->> '$.id', ?, value ->> '$.relativePath' FROM json_each(?)
             WHERE NOT EXISTS (SELECT 1 FROM library_entries WHERE id = value ->> '$.id')
             ON CONFLICT(id) DO NOTHING",
        )
        .bind(root)
        .bind(batch)
        .execute(&mut *write)
        .await?
        .rows_affected();
        if inserted != copies.len() as u64 {
            return Err(invalid("This workspace already contains a copy ID"));
        }
        count += inserted;
        after.clone_from(&last.relative_path);
    }
}

//! Portable desktop identities. Device observations remain in the workspace.

use crate::{
    Error, Result,
    backup::{StagedOutput, available_destination, connect, file_error, open_staged_database},
    paths::with_suffix,
    schema::{application_id, inspect_workspace, open_read_only, require_database_file},
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::{
    SqliteConnection, SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteLockingMode},
};
use std::{
    fs, io,
    path::{Component, Path, PathBuf},
};

mod binding;

pub use binding::PortableBinding;
pub(crate) use binding::bind_root;

const MARKER: i32 = i32::from_be_bytes(*b"RAPT");
const VERSION: u32 = 1;
const ROOT_PAGE: usize = 64;
const ROW_BATCH: i64 = 128;
const SCHEMA: &str = "
CREATE TABLE portable_roots (id TEXT PRIMARY KEY NOT NULL) STRICT;
CREATE TABLE portable_copies (
    id TEXT PRIMARY KEY NOT NULL,
    root_id TEXT NOT NULL REFERENCES portable_roots(id),
    relative_path TEXT NOT NULL,
    UNIQUE (root_id, relative_path)
) STRICT;";

/// Counts and one page of the desktop identities in a portable library file.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PortableLibrary {
    pub format_version: u32,
    pub fingerprint: String,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub root_count: i64,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub copy_count: i64,
    pub roots: Vec<PortableRoot>,
    pub next_after: Option<String>,
}

/// A desktop folder identity and the number of relative copy anchors it owns.
#[derive(Debug, Serialize, sqlx::FromRow)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PortableRoot {
    pub id: String,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub copy_count: i64,
}

/// Relative copy paths in one portable folder. These records represent identities only.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PortableCopyPage {
    pub root_id: String,
    pub copies: Vec<PortableCopy>,
    pub next_after: Option<String>,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PortableCopy {
    pub id: String,
    pub relative_path: String,
}

pub(crate) async fn export(database: &Path, requested: &Path) -> Result<PortableLibrary> {
    let output = available_destination(requested)?;
    require_free_companions(&output)?;
    let parent = output.parent().ok_or_else(|| {
        file_error(
            &output,
            io::Error::other("Choose an output in an existing directory"),
        )
    })?;
    let staged = StagedOutput::new(parent)?;
    let source = open_read_only(database).await?;
    let result = async {
        let mut read = source.begin().await?;
        verify_source(&mut read, database).await?;
        let summary = write_transfer(&mut read, staged.path()).await?;
        read.commit().await?;
        Ok::<_, Error>(summary)
    }
    .await;
    source.close().await;
    let summary = result?;
    require_free_companions(&output)?;
    staged.publish(&output)?;
    Ok(summary)
}

async fn verify_source(read: &mut SqliteConnection, database: &Path) -> Result<()> {
    if !inspect_workspace(read, database).await? {
        return Err(invalid(
            "Open and update the source workspace before exporting",
        ));
    }
    let invalid_source: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM library_roots WHERE id = '' AND storage_kind = 'desktop_directory')
             OR EXISTS (SELECT 1 FROM library_entries WHERE id = '')
             OR EXISTS (SELECT 1 FROM portable_copy_anchors WHERE id = '')
             OR EXISTS (SELECT 1 FROM pragma_foreign_key_check('library_entries'))
             OR EXISTS (SELECT 1 FROM pragma_foreign_key_check('portable_copy_anchors'))",
    )
    .fetch_one(read)
    .await?;
    if invalid_source {
        return Err(invalid(
            "The source inventory contains invalid IDs or relationships",
        ));
    }
    Ok(())
}

async fn write_transfer(read: &mut SqliteConnection, path: &Path) -> Result<PortableLibrary> {
    let transfer = open_staged_database(path).await?;
    let result = async {
        let mut write = transfer.begin().await?;
        sqlx::raw_sql(SCHEMA).execute(&mut *write).await?;
        sqlx::query("PRAGMA application_id = 0x52415054")
            .execute(&mut *write)
            .await?;
        sqlx::query("PRAGMA user_version = 1")
            .execute(&mut *write)
            .await?;
        copy_roots(read, &mut write).await?;
        copy_entries(read, &mut write).await?;
        let fingerprint = verify(&mut write).await?;
        let summary = summarize(&mut write, "", fingerprint).await?;
        write.commit().await?;
        Ok(summary)
    }
    .await;
    // Release SQLite's file handles before the staged file can be removed.
    transfer.close().await;
    result
}

async fn copy_roots(read: &mut SqliteConnection, write: &mut SqliteConnection) -> Result<()> {
    let mut after = String::new();
    loop {
        let ids: Vec<String> = sqlx::query_scalar(
            "SELECT id FROM library_roots
             WHERE id > ? AND storage_kind = 'desktop_directory' ORDER BY id LIMIT ?",
        )
        .bind(&after)
        .bind(ROW_BATCH)
        .fetch_all(&mut *read)
        .await?;
        if ids.is_empty() {
            return Ok(());
        }
        for id in ids {
            verify_id(&id)?;
            sqlx::query("INSERT INTO portable_roots VALUES (?)")
                .bind(&id)
                .execute(&mut *write)
                .await?;
            after = id;
        }
    }
}

async fn copy_entries(read: &mut SqliteConnection, write: &mut SqliteConnection) -> Result<()> {
    let mut after = String::new();
    loop {
        let rows: Vec<(String, String, String, bool)> = sqlx::query_as(
            "SELECT e.id AS copy_id, e.root_id, e.relative_path, false AS already_portable FROM library_entries e
             JOIN library_roots r ON r.id = e.root_id
             WHERE e.id > ? AND r.storage_kind = 'desktop_directory'
             UNION ALL
             SELECT a.id, a.root_id, a.relative_path, true FROM portable_copy_anchors a
             JOIN library_roots r ON r.id = a.root_id
             WHERE a.id > ? AND r.storage_kind = 'desktop_directory'
             ORDER BY copy_id LIMIT ?",
        )
        .bind(&after)
        .bind(&after)
        .bind(ROW_BATCH)
        .fetch_all(&mut *read)
        .await?;
        if rows.is_empty() {
            return Ok(());
        }
        for (id, root_id, source_path, already_portable) in rows {
            verify_id(&id)?;
            let path = if already_portable {
                verify_path(&source_path)?;
                source_path
            } else {
                portable_path(Path::new(&source_path))?
            };
            sqlx::query("INSERT INTO portable_copies VALUES (?, ?, ?)")
                .bind(&id)
                .bind(&root_id)
                .bind(&path)
                .execute(&mut *write)
                .await?;
            after = id;
        }
    }
}

fn portable_path(native: &Path) -> Result<String> {
    let mut path = String::new();
    for component in native.components() {
        let Component::Normal(name) = component else {
            return Err(invalid("A copy path is not relative to its desktop folder"));
        };
        let name = name.to_str().ok_or(invalid("A copy path is not UTF-8"))?;
        if !path.is_empty() {
            path.push('/');
        }
        path.push_str(name);
    }
    verify_path(&path)?;
    Ok(path)
}

fn verify_path(path: &str) -> Result<()> {
    if path
        .split('/')
        .any(|part| matches!(part, "" | "." | "..") || part.contains('\0'))
    {
        return Err(invalid(
            "A copy path contains an invalid relative component",
        ));
    }
    Ok(())
}

fn verify_id(id: &str) -> Result<()> {
    if id.len() != 32
        || !id
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
    {
        return Err(invalid("A folder or copy ID is invalid"));
    }
    Ok(())
}

/// Verify a standalone portable library and list up to 64 folder IDs.
pub async fn inspect_portable_library(
    requested: impl AsRef<Path>,
    after: Option<&str>,
    fingerprint: Option<&str>,
) -> Result<PortableLibrary> {
    if let Some(after) = after {
        verify_id(after)?;
    }
    let pool = open_portable(requested.as_ref()).await?;
    let result = async {
        let mut read = pool.begin().await?;
        let current = verify_review(&mut read, fingerprint).await?;
        summarize(&mut read, after.unwrap_or_default(), current).await
    }
    .await;
    pool.close().await;
    result
}

/// Verify the artifact and read a page of relative copy paths for a single folder.
pub async fn inspect_portable_copies(
    requested: impl AsRef<Path>,
    root: &str,
    after: Option<&str>,
    fingerprint: Option<&str>,
) -> Result<PortableCopyPage> {
    verify_id(root)?;
    if let Some(after) = after {
        verify_id(after)?;
    }
    let pool = open_portable(requested.as_ref()).await?;
    let result = async {
        let mut read = pool.begin().await?;
        verify_review(&mut read, fingerprint).await?;
        require_root(&mut read, root).await?;
        let after_path = match after {
            Some(id) => sqlx::query_scalar(
                "SELECT relative_path FROM portable_copies WHERE id = ? AND root_id = ?",
            )
            .bind(id)
            .bind(root)
            .fetch_optional(&mut *read)
            .await?
            .ok_or(invalid("The copy cursor is outside the chosen folder"))?,
            None => String::new(),
        };
        let mut copies = root_copies(&mut read, root, &after_path, ROOT_PAGE as i64 + 1).await?;
        let more = copies.len() > ROOT_PAGE;
        copies.truncate(ROOT_PAGE);
        Ok(PortableCopyPage {
            root_id: root.into(),
            next_after: copies.last().filter(|_| more).map(|copy| copy.id.clone()),
            copies,
        })
    }
    .await;
    pool.close().await;
    result
}

async fn open_portable(requested: &Path) -> Result<SqlitePool> {
    let path = fs::canonicalize(requested).map_err(|error| file_error(requested, error))?;
    require_database_file(&path)?;
    if sqlite_companion(&path)?.is_some() {
        return Err(invalid("The file has a SQLite sidecar"));
    }
    // A live workspace selected by mistake must keep its ordinary SQLite locks.
    connect(
        SqliteConnectOptions::new()
            .filename(&path)
            .read_only(true)
            .locking_mode(SqliteLockingMode::Exclusive),
    )
    .await
}

async fn require_root(read: &mut SqliteConnection, root: &str) -> Result<()> {
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM portable_roots WHERE id = ?)")
            .bind(root)
            .fetch_one(read)
            .await?;
    if !exists {
        return Err(invalid("The export does not contain this folder ID"));
    }
    Ok(())
}

async fn root_copies(
    read: &mut SqliteConnection,
    root: &str,
    after: &str,
    limit: i64,
) -> Result<Vec<PortableCopy>> {
    Ok(sqlx::query_as(
        "SELECT id, relative_path FROM portable_copies
         WHERE root_id = ? AND relative_path > ? ORDER BY relative_path LIMIT ?",
    )
    .bind(root)
    .bind(after)
    .bind(limit)
    .fetch_all(read)
    .await?)
}

fn require_free_companions(path: &Path) -> Result<()> {
    if let Some(sidecar) = sqlite_companion(path)? {
        return Err(Error::BackupDestinationInUse(sidecar));
    }
    Ok(())
}

fn sqlite_companion(path: &Path) -> Result<Option<PathBuf>> {
    for suffix in ["-journal", "-wal", "-shm"] {
        let sidecar = with_suffix(path, suffix);
        match fs::symlink_metadata(&sidecar) {
            Ok(_) => return Ok(Some(sidecar)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => (),
            Err(error) => return Err(file_error(&sidecar, error)),
        }
    }
    Ok(None)
}

async fn verify_review(read: &mut SqliteConnection, expected: Option<&str>) -> Result<String> {
    let fingerprint = verify(read).await?;
    if expected.is_some_and(|expected| expected != fingerprint.as_str()) {
        return Err(invalid(
            "The export changed after review. Choose the export again",
        ));
    }
    Ok(fingerprint)
}

/// Hash the validated logical IDs and paths from the same transaction as the consumer.
async fn verify(read: &mut SqliteConnection) -> Result<String> {
    if application_id(read).await? != MARKER {
        return Err(invalid("The file is not a portable library"));
    }
    let journal: String = sqlx::query_scalar("PRAGMA journal_mode")
        .fetch_one(&mut *read)
        .await?;
    let version: u32 = sqlx::query_scalar("PRAGMA user_version")
        .fetch_one(&mut *read)
        .await?;
    if journal != "delete" || version != VERSION {
        return Err(invalid(
            "This build only reads standalone portable library format 1",
        ));
    }
    let expected = connect(SqliteConnectOptions::new().in_memory(true)).await?;
    sqlx::raw_sql(SCHEMA).execute(&expected).await?;
    let schema = "SELECT type, name, tbl_name, sql FROM sqlite_schema
                  WHERE sql IS NOT NULL ORDER BY type, name LIMIT 3";
    let expected_objects: Vec<(String, String, String, String)> =
        sqlx::query_as(schema).fetch_all(&expected).await?;
    let actual: Vec<(String, String, String, String)> =
        sqlx::query_as(schema).fetch_all(&mut *read).await?;
    if actual != expected_objects {
        return Err(invalid("The folder and copy tables differ from format 1"));
    }
    let integrity: String = sqlx::query_scalar("PRAGMA integrity_check(1)")
        .fetch_one(&mut *read)
        .await?;
    let invalid_relations: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM pragma_foreign_key_check)")
            .fetch_one(&mut *read)
            .await?;
    let invalid_ids: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM (
             SELECT id FROM portable_roots UNION ALL SELECT id FROM portable_copies
         ) WHERE length(CAST(id AS BLOB)) <> 32 OR id GLOB '*[^0-9a-f]*' OR instr(id, char(0)) > 0)",
    ).fetch_one(&mut *read).await?;
    if integrity != "ok" || invalid_relations || invalid_ids {
        return Err(invalid(
            "The folder or copy records failed their integrity check",
        ));
    }
    let mut digest = Sha256::new();
    digest.update(b"RAbbitDen portable library format 1\0");
    let mut after = String::new();
    loop {
        let roots: Vec<String> =
            sqlx::query_scalar("SELECT id FROM portable_roots WHERE id > ? ORDER BY id LIMIT ?")
                .bind(&after)
                .bind(ROW_BATCH)
                .fetch_all(&mut *read)
                .await?;
        if roots.is_empty() {
            break;
        }
        for id in roots {
            digest.update(b"R");
            digest.update(id.as_bytes());
            after = id;
        }
    }
    after.clear();
    loop {
        let rows: Vec<(String, String, String)> = sqlx::query_as(
            "SELECT id, root_id, relative_path FROM portable_copies WHERE id > ? ORDER BY id LIMIT ?",
        )
        .bind(&after)
        .bind(ROW_BATCH)
        .fetch_all(&mut *read)
        .await?;
        if rows.is_empty() {
            return Ok(hex::encode(digest.finalize()));
        }
        for (id, root, path) in rows {
            verify_path(&path)?;
            digest.update(b"C");
            digest.update(id.as_bytes());
            digest.update(root.as_bytes());
            digest.update((path.len() as u64).to_be_bytes());
            digest.update(path.as_bytes());
            after = id;
        }
    }
}

async fn summarize(
    read: &mut SqliteConnection,
    after: &str,
    fingerprint: String,
) -> Result<PortableLibrary> {
    let (root_count, copy_count): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM portable_roots), (SELECT count(*) FROM portable_copies)",
    )
    .fetch_one(&mut *read)
    .await?;
    let mut roots = sqlx::query_as::<_, PortableRoot>(
        "SELECT r.id, (SELECT count(*) FROM portable_copies c WHERE c.root_id = r.id) AS copy_count
         FROM portable_roots r WHERE r.id > ? ORDER BY r.id LIMIT ?",
    )
    .bind(after)
    .bind(ROOT_PAGE as i64 + 1)
    .fetch_all(read)
    .await?;
    let more = roots.len() > ROOT_PAGE;
    roots.truncate(ROOT_PAGE);
    Ok(PortableLibrary {
        format_version: VERSION,
        fingerprint,
        root_count,
        copy_count,
        next_after: roots.last().filter(|_| more).map(|root| root.id.clone()),
        roots,
    })
}

fn invalid(message: &'static str) -> Error {
    Error::InvalidStoredValue(format!("Portable library: {message}"))
}

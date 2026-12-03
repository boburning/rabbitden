use crate::{
    Channel, Error, Result, WorkspaceBackup,
    channel::DATABASE,
    jobs,
    paths::{open_no_follow, workspace_files},
    store::MIGRATIONS,
};
use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions},
};
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

const FORMAT_VERSION: u16 = 1;
const BACKUP_APPLICATION_ID: [u8; 4] = *b"RABK";

pub(crate) fn has_backup_marker(path: &Path) -> Result<bool> {
    let mut file = open_no_follow(path).map_err(|error| file_error(path, error))?;
    if !file
        .metadata()
        .map_err(|error| file_error(path, error))?
        .is_file()
    {
        return Err(file_error(
            path,
            io::Error::other("Select a regular database file"),
        ));
    }
    // SQLite stores the four-byte application ID at offset 68. Read the header
    // before opening a backup as a live workspace could change its journal mode.
    let mut header = [0; 72];
    match file.read_exact(&mut header) {
        Ok(()) => {
            Ok(&header[..16] == b"SQLite format 3\0" && header[68..] == BACKUP_APPLICATION_ID)
        }
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => Ok(false),
        Err(error) => Err(file_error(path, error)),
    }
}

pub(crate) async fn create(
    source: &SqlitePool,
    database: &Path,
    channel: Option<Channel>,
    requested: &Path,
) -> Result<WorkspaceBackup> {
    let output = available_destination(database, requested)?;
    let parent = output
        .parent()
        .expect("the destination has a canonical parent");
    let directory = tempfile::Builder::new()
        .prefix(".rabbitden-backup-")
        .tempdir_in(parent)
        .map_err(|error| file_error(parent, error))?;
    let temporary = tempfile::NamedTempFile::new_in(directory.path())
        .map_err(|error| file_error(directory.path(), error))?
        .into_temp_path();
    let temporary_name = temporary
        .to_str()
        .ok_or_else(|| Error::UnsupportedPath(temporary.to_path_buf()))?;
    sqlx::query!("VACUUM INTO ?", temporary_name)
        .execute(source)
        .await?;

    let copy = open_copy(&temporary, false).await?;
    // The isolated copy has no worker. Keep receipts, but discard uncommitted
    // observations using the same policy as normal abandoned scan recovery.
    jobs::recover(&copy).await?;
    let created_at = jobs::now();
    let schema_version = schema_version(&copy).await?;
    sqlx::query("CREATE TABLE workspace_backup (id INTEGER PRIMARY KEY CHECK (id = 1), format_version INTEGER NOT NULL, schema_version INTEGER NOT NULL, created_at TEXT NOT NULL, source_channel TEXT, source_platform TEXT NOT NULL) STRICT")
        .execute(&copy).await?;
    sqlx::query("INSERT INTO workspace_backup VALUES (1, ?, ?, ?, ?, ?)")
        .bind(i64::from(FORMAT_VERSION))
        .bind(i64::from(schema_version))
        .bind(created_at)
        .bind(channel.map(Channel::name))
        .bind(std::env::consts::OS)
        .execute(&copy)
        .await?;
    sqlx::query("PRAGMA application_id = 0x5241424b")
        .execute(&copy)
        .await?;
    let summary = inspect_copy(&copy, &output).await?;
    copy.close().await;

    // Publish a finished file. If another process claimed the destination in
    // the meantime, its content stays intact and the temporary path is removed.
    fs::OpenOptions::new()
        .write(true)
        .open(&temporary)
        .and_then(|file| file.sync_all())
        .map_err(|error| file_error(&temporary, error))?;
    temporary
        .persist_noclobber(&output)
        .map_err(|error| match error.error.kind() {
            io::ErrorKind::AlreadyExists => Error::BackupDestinationInUse(output.clone()),
            _ => file_error(&output, error.error),
        })?;
    Ok(summary)
}

/// Verify a local backup and read its format, storage origin, and inventory counts.
pub async fn inspect_workspace_backup(path: impl AsRef<Path>) -> Result<WorkspaceBackup> {
    let requested = path.as_ref();
    let path = fs::canonicalize(requested).map_err(|error| file_error(requested, error))?;
    if !has_backup_marker(&path)? {
        return Err(Error::InvalidWorkspaceBackup(
            "The file has no RAbbitDen backup marker",
        ));
    }
    let copy = open_copy(&path, true).await?;
    let result = inspect_copy(&copy, &path).await;
    copy.close().await;
    result
}

async fn open_copy(path: &Path, read_only: bool) -> Result<SqlitePool> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .read_only(read_only)
        .foreign_keys(true)
        .pragma("trusted_schema", "OFF")
        .pragma("secure_delete", "ON");
    let options = if read_only {
        options
    } else {
        options.journal_mode(SqliteJournalMode::Delete)
    };
    Ok(SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await?)
}

async fn inspect_copy(copy: &SqlitePool, path: &Path) -> Result<WorkspaceBackup> {
    let (version, schema, created_at, channel, source_platform): (i64, i64, String, Option<String>, String) =
        sqlx::query_as("SELECT format_version, schema_version, created_at, source_channel, source_platform FROM workspace_backup WHERE id = 1")
            .fetch_optional(copy).await?.ok_or(Error::InvalidWorkspaceBackup("Backup metadata is missing"))?;
    if version != i64::from(FORMAT_VERSION) {
        return Err(Error::InvalidWorkspaceBackup(
            "This build cannot read the backup format version",
        ));
    }
    let schema_version = schema_version(copy).await?;
    if schema != i64::from(schema_version) {
        return Err(Error::InvalidWorkspaceBackup(
            "The backup schema version differs from its migration records",
        ));
    }
    created_at
        .parse::<jiff::Timestamp>()
        .map_err(|_| Error::InvalidWorkspaceBackup("The backup creation time is invalid"))?;
    let integrity: String = sqlx::query_scalar("PRAGMA integrity_check(1)")
        .fetch_one(copy)
        .await?;
    let invalid_relations: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM pragma_foreign_key_check)")
            .fetch_one(copy)
            .await?;
    if integrity != "ok" || invalid_relations {
        return Err(Error::InvalidWorkspaceBackup(
            "The SQLite integrity check failed",
        ));
    }
    let source_channel = match channel.as_deref() {
        Some("stable") => Some(Channel::Stable),
        Some("preview") => Some(Channel::Preview),
        None => None,
        _ => {
            return Err(Error::InvalidWorkspaceBackup(
                "The backup has an unsupported source channel",
            ));
        }
    };
    let counts = sqlx::query!(
        r#"SELECT (SELECT count(*) FROM library_roots) AS "roots!: i64",
                  (SELECT count(*) FROM library_entries) AS "files!: i64",
                  (SELECT count(*) FROM scan_jobs) AS "scan_attempts!: i64""#,
    )
    .fetch_one(copy)
    .await?;
    Ok(WorkspaceBackup {
        path: path
            .to_str()
            .ok_or_else(|| Error::UnsupportedPath(path.into()))?
            .into(),
        format_version: FORMAT_VERSION,
        schema_version,
        created_at,
        source_channel,
        source_platform,
        roots: counts.roots as u64,
        files: counts.files as u64,
        scan_attempts: counts.scan_attempts as u64,
    })
}

async fn schema_version(pool: &SqlitePool) -> Result<u32> {
    let applied =
        sqlx::query!(r#"SELECT version AS "version!: i64", success, checksum FROM _sqlx_migrations ORDER BY _sqlx_migrations.version"#)
            .fetch_all(pool)
            .await?;
    let mut expected = MIGRATIONS
        .iter()
        .filter(|migration| !migration.migration_type.is_down_migration());
    let unsupported =
        || Error::InvalidWorkspaceBackup("This build cannot read the backup schema version");
    for row in &applied {
        if !row.success
            || !expected.next().is_some_and(|migration| {
                row.version == migration.version
                    && row.checksum.as_slice() == migration.checksum.as_ref()
            })
        {
            return Err(unsupported());
        }
    }
    if expected.next().is_some() {
        return Err(unsupported());
    }
    let version = applied.last().map_or(0, |row| row.version);
    u32::try_from(version)
        .map_err(|_| Error::InvalidWorkspaceBackup("The workspace schema version is invalid"))
}

fn available_destination(database: &Path, requested: &Path) -> Result<PathBuf> {
    let absolute = std::path::absolute(requested).map_err(|error| file_error(requested, error))?;
    let (Some(parent), Some(name)) = (absolute.parent(), absolute.file_name()) else {
        return Err(file_error(
            requested,
            io::Error::other("Select a backup file path"),
        ));
    };
    let directory = fs::canonicalize(parent).map_err(|error| file_error(parent, error))?;
    let output = directory.join(name);
    let channel_databases = [Channel::Stable, Channel::Preview]
        .into_iter()
        .filter_map(Channel::directories)
        .filter_map(|location| fs::canonicalize(location.data).ok())
        .map(|path| path.join(DATABASE));
    if std::iter::once(database.to_path_buf())
        .chain(channel_databases)
        .flat_map(|path| workspace_files(&path))
        .any(|reserved| equal_path(&reserved, &output))
    {
        return Err(Error::BackupDestinationInUse(output));
    }
    match fs::symlink_metadata(&output) {
        Ok(_) => Err(Error::BackupDestinationInUse(output)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(output),
        Err(error) => Err(file_error(&output, error)),
    }
}

fn equal_path(a: &Path, b: &Path) -> bool {
    #[cfg(windows)]
    {
        a.to_string_lossy()
            .eq_ignore_ascii_case(&b.to_string_lossy())
    }
    #[cfg(not(windows))]
    {
        a == b
    }
}

fn file_error(path: &Path, source: io::Error) -> Error {
    Error::Io {
        path: path.into(),
        source,
    }
}

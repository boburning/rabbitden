use crate::{
    Channel, Error, Result, WorkspaceBackup,
    channel::{DATABASE, is_default_workspace_directory},
    inventory, jobs,
    paths::{has_workspace_sidecar_suffix, open_no_follow, with_suffix},
    schema::{
        BACKUP_APPLICATION_ID, MIGRATIONS, SQLITE_CORRUPT, SQLITE_NOT_A_DATABASE, application_id,
        applied_version, open_read_only, reject_backup_marker, require_database_file,
        schema_objects,
    },
};
use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqliteLockingMode, SqlitePoolOptions},
};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

const FORMAT_VERSION: u16 = 1;
const SQLITE_IOERR_LOCK: &str = "3850";
const BACKUP_METADATA_SCHEMA: &str = "CREATE TABLE workspace_backup (id INTEGER PRIMARY KEY CHECK (id = 1), format_version INTEGER NOT NULL, schema_version INTEGER NOT NULL, created_at TEXT NOT NULL, source_channel TEXT, source_platform TEXT NOT NULL) STRICT";

pub(crate) async fn create(
    database: &Path,
    channel: Option<Channel>,
    requested: &Path,
) -> Result<WorkspaceBackup> {
    let database = fs::canonicalize(database).map_err(|error| file_error(database, error))?;
    create_resolved(&database, channel, requested).await
}

pub(crate) async fn create_resolved(
    database: &Path,
    channel: Option<Channel>,
    requested: &Path,
) -> Result<WorkspaceBackup> {
    match reject_backup_marker(database).await {
        Err(Error::WorkspaceIsBackup(_)) => {
            return Err(Error::InvalidWorkspaceBackup(
                "Select a live workspace database for backup",
            ));
        }
        result => result?,
    }
    let source = open_read_only(database).await?;
    if application_id(&mut *source.acquire().await?).await? == BACKUP_APPLICATION_ID {
        return Err(Error::InvalidWorkspaceBackup(
            "Select a live workspace database for backup",
        ));
    }
    let output = available_destination(requested)?;
    #[expect(
        clippy::expect_used,
        reason = "available_destination joins a filename onto an existing canonical directory"
    )]
    let staged = StagedOutput::new(
        output
            .parent()
            .expect("the destination has a canonical parent"),
    )?;
    let temporary = staged.path();
    let temporary_name = temporary
        .to_str()
        .ok_or_else(|| Error::UnsupportedPath(temporary.to_path_buf()))?;
    schema_version(&source).await?;
    sqlx::query!("VACUUM INTO ?", temporary_name)
        .execute(&source)
        .await?;
    source.close().await;

    let copy = open_staged_database(temporary).await?;
    // The isolated copy has no worker. Keep receipts, but discard uncommitted
    // observations using the same policy as normal abandoned scan recovery.
    jobs::recover(&copy).await?;
    let created_at = jobs::now();
    let schema_version = schema_version(&copy).await?;
    sqlx::query(BACKUP_METADATA_SCHEMA).execute(&copy).await?;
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

    staged.publish(&output)?;
    Ok(summary)
}

/// Verify a local backup and read its format, storage origin, and inventory counts.
pub async fn inspect_workspace_backup(path: impl AsRef<Path>) -> Result<WorkspaceBackup> {
    let requested = path.as_ref();
    let path = fs::canonicalize(requested).map_err(|error| file_error(requested, error))?;
    verify_backup_container(&path).await?;
    let copy = connect(
        SqliteConnectOptions::new()
            .filename(&path)
            .read_only(true)
            .immutable(true),
    )
    .await
    .map_err(|error| crate::schema::database_open_error(&path, error))?;
    let result = inspect_copy(&copy, &path).await;
    copy.close().await;
    result
}

pub(crate) async fn verify_backup_container(path: &Path) -> Result<()> {
    require_database_file(path)?;
    for suffix in ["-journal", "-wal", "-shm"] {
        let sidecar = with_suffix(path, suffix);
        match fs::symlink_metadata(&sidecar) {
            Ok(_) => {
                return Err(Error::InvalidWorkspaceBackup(
                    "The backup has a SQLite sidecar",
                ));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(file_error(&sidecar, error)),
        }
    }

    // A mistaken selection may be this process's open workspace. Keep the
    // marker and journal inspection inside SQLite. Exclusive locking lets
    // SQLite attempt a WAL read without creating a shared-memory sidecar.
    // A read-only handle cannot acquire the required exclusive WAL lock.
    let pool = connect(
        SqliteConnectOptions::new()
            .filename(path)
            .read_only(true)
            .locking_mode(SqliteLockingMode::Exclusive),
    )
    .await
    .map_err(|error| crate::schema::database_open_error(path, error))?;
    let result = check_backup_format(&pool).await;
    pool.close().await;
    result
}

async fn check_backup_format(pool: &SqlitePool) -> Result<()> {
    let mut read = pool.begin().await?;
    let marker = application_id(&mut read).await;
    match marker {
        Ok(BACKUP_APPLICATION_ID) => (),
        Ok(_) => {
            return Err(Error::InvalidWorkspaceBackup(
                "The file has no RAbbitDen backup marker",
            ));
        }
        Err(Error::Database(sqlx::Error::Database(error)))
            if matches!(
                error.code().as_deref(),
                Some(SQLITE_NOT_A_DATABASE | SQLITE_CORRUPT)
            ) =>
        {
            return Err(Error::InvalidWorkspaceBackup(
                "The file has no RAbbitDen backup marker",
            ));
        }
        Err(Error::Database(sqlx::Error::Database(error)))
            if error.code().as_deref() == Some(SQLITE_IOERR_LOCK) =>
        {
            return Err(Error::InvalidWorkspaceBackup(
                "The backup is not a standalone SQLite file",
            ));
        }
        Err(error) => return Err(error),
    }
    let journal_mode: String = sqlx::query_scalar("PRAGMA journal_mode")
        .fetch_one(&mut *read)
        .await?;
    if journal_mode != "delete" {
        return Err(Error::InvalidWorkspaceBackup(
            "The backup is not a standalone SQLite file",
        ));
    }
    Ok(())
}

pub(crate) async fn open_staged_database(path: &Path) -> Result<SqlitePool> {
    connect(
        SqliteConnectOptions::new()
            .filename(path)
            .journal_mode(SqliteJournalMode::Delete)
            .pragma("secure_delete", "ON"),
    )
    .await
}

pub(crate) async fn connect(options: SqliteConnectOptions) -> Result<SqlitePool> {
    let options = options.foreign_keys(true).pragma("trusted_schema", "OFF");
    Ok(SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await?)
}

async fn inspect_copy(copy: &SqlitePool, path: &Path) -> Result<WorkspaceBackup> {
    let expected = connect(SqliteConnectOptions::new().in_memory(true)).await?;
    MIGRATIONS.run(&expected).await?;
    sqlx::query(BACKUP_METADATA_SCHEMA)
        .execute(&expected)
        .await?;
    let expected_objects = schema_objects(&mut *expected.acquire().await?, i64::MAX).await?;
    let actual = schema_objects(
        &mut *copy.acquire().await?,
        expected_objects.len() as i64 + 1,
    )
    .await?;
    if actual != expected_objects {
        return Err(Error::InvalidWorkspaceBackup(
            "The backup tables and indexes differ from the supported schema",
        ));
    }
    expected.close().await;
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
    let valid_revision: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM inventory_publication WHERE id = 1
         AND revision >= coalesce((SELECT max(id) FROM scan_history), 0)
         AND revision >= coalesce((SELECT revision FROM workspace_replacement WHERE id = 1), 0))",
    )
    .fetch_one(copy)
    .await?;
    if !valid_revision {
        return Err(Error::InvalidWorkspaceBackup(
            "The published inventory revision is missing or invalid",
        ));
    }
    inventory::validate_scan_reports(copy)
        .await
        .map_err(|error| match error {
            Error::Serialization(_) => Error::InvalidWorkspaceBackup("A scan report is invalid"),
            error => error,
        })?;
    jobs::validate_history(copy)
        .await
        .map_err(|error| match error {
            Error::Serialization(_) | Error::InvalidStoredValue(_) => {
                Error::InvalidWorkspaceBackup("A scan attempt is invalid")
            }
            error => error,
        })?;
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
    let (version, current) =
        applied_version(&mut *pool.acquire().await?)
            .await
            .map_err(|error| match error {
                Error::InvalidWorkspaceSchema(_) => Error::InvalidWorkspaceBackup(
                    "This build cannot read the backup schema version",
                ),
                other => other,
            })?;
    if !current {
        return Err(Error::InvalidWorkspaceBackup(
            "This build cannot read the backup schema version",
        ));
    }
    u32::try_from(version)
        .map_err(|_| Error::InvalidWorkspaceBackup("The workspace schema version is invalid"))
}

/// Resolve the parent directory while preserving the requested leaf name.
pub(crate) fn resolve_destination_path(requested: &Path) -> Result<PathBuf> {
    let absolute = std::path::absolute(requested).map_err(|error| file_error(requested, error))?;
    let (Some(parent), Some(name)) = (absolute.parent(), absolute.file_name()) else {
        return Err(file_error(
            requested,
            io::Error::other("Choose a path for a new file"),
        ));
    };
    let directory = fs::canonicalize(parent).map_err(|error| file_error(parent, error))?;
    Ok(directory.join(name))
}

pub(crate) fn available_destination(requested: &Path) -> Result<PathBuf> {
    let output = resolve_destination_path(requested)?;
    if has_workspace_sidecar_suffix(&output) {
        return Err(Error::BackupDestinationInUse(output));
    }
    if let (Some(name), Some(directory)) = (output.file_name(), output.parent())
        && name
            .as_encoded_bytes()
            .eq_ignore_ascii_case(DATABASE.as_bytes())
    {
        let handle = open_no_follow(directory)
            .and_then(same_file::Handle::from_file)
            .map_err(|error| file_error(directory, error))?;
        if is_default_workspace_directory(&handle)? {
            return Err(Error::BackupDestinationInUse(output));
        }
    }
    match fs::symlink_metadata(&output) {
        Ok(_) => Err(Error::BackupDestinationInUse(output)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(output),
        Err(error) => Err(file_error(&output, error)),
    }
}

pub(crate) fn file_error(path: &Path, source: io::Error) -> Error {
    Error::Io {
        path: path.into(),
        source,
    }
}

pub(crate) struct StagedOutput {
    file: tempfile::TempPath,
    identity: same_file::Handle,
    _directory: tempfile::TempDir,
}

impl StagedOutput {
    pub(crate) fn new(parent: &Path) -> Result<Self> {
        let mut builder = tempfile::Builder::new();
        builder.prefix(".rabbitden-recovery-");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            builder.permissions(fs::Permissions::from_mode(0o700));
        }
        let directory = builder
            .tempdir_in(parent)
            .map_err(|error| file_error(parent, error))?;
        let temporary = tempfile::NamedTempFile::new_in(directory.path())
            .map_err(|error| file_error(directory.path(), error))?;
        let (file, path) = temporary.into_parts();
        let identity =
            same_file::Handle::from_file(file).map_err(|error| file_error(&path, error))?;
        Ok(Self {
            file: path,
            identity,
            _directory: directory,
        })
    }

    pub(crate) fn path(&self) -> &Path {
        &self.file
    }

    pub(crate) fn file(&self) -> &fs::File {
        self.identity.as_file()
    }

    pub(crate) fn publish(self, output: &Path) -> Result<()> {
        match self.publish_with_directory_sync(output)? {
            Some(error) => Err(file_error(output.parent().unwrap_or(output), error)),
            None => Ok(()),
        }
    }

    /// Publish a new file and return any directory sync error after it becomes visible.
    pub(crate) fn publish_with_directory_sync(self, output: &Path) -> Result<Option<io::Error>> {
        self.publish_with_check(output, || Ok(()))
    }

    /// Run the final check after syncing the staged file and keep its result alive through publication.
    pub(crate) fn publish_with_check<T>(
        self,
        output: &Path,
        check: impl FnOnce() -> Result<T>,
    ) -> Result<Option<io::Error>> {
        let current = open_no_follow(&self.file)
            .and_then(same_file::Handle::from_file)
            .map_err(|error| file_error(&self.file, error))?;
        if self.identity != current {
            return Err(file_error(
                &self.file,
                io::Error::other("The staged file changed"),
            ));
        }
        self.file()
            .sync_all()
            .map_err(|error| file_error(&self.file, error))?;
        #[cfg(unix)]
        let directory = output
            .parent()
            .map(|parent| fs::File::open(parent).map_err(|error| file_error(parent, error)))
            .transpose()?;
        drop((self.identity, current));
        let _checked = check()?;
        // If another process claimed the destination, its content stays intact.
        self.file
            .persist_noclobber(output)
            .map_err(|error| match error.error.kind() {
                io::ErrorKind::AlreadyExists => Error::BackupDestinationInUse(output.into()),
                _ => file_error(output, error.error),
            })?;
        #[cfg(unix)]
        let directory_error = directory.and_then(|directory| directory.sync_all().err());
        #[cfg(not(unix))]
        let directory_error = None;
        Ok(directory_error)
    }
}

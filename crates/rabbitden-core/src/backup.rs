use crate::{
    Channel, Error, Result, WorkspaceBackup,
    channel::{DATABASE, is_default_workspace_directory},
    inventory, jobs,
    paths::{has_workspace_sidecar_suffix, open_no_follow, with_suffix},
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
const BACKUP_METADATA_SCHEMA: &str = "CREATE TABLE workspace_backup (id INTEGER PRIMARY KEY CHECK (id = 1), format_version INTEGER NOT NULL, schema_version INTEGER NOT NULL, created_at TEXT NOT NULL, source_channel TEXT, source_platform TEXT NOT NULL) STRICT";

pub(crate) fn has_backup_marker(path: &Path) -> Result<bool> {
    Ok(sqlite_header(path)?.is_some_and(|header| header[68..] == BACKUP_APPLICATION_ID))
}

fn sqlite_header(path: &Path) -> Result<Option<[u8; 72]>> {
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
        Ok(()) => Ok((&header[..16] == b"SQLite format 3\0").then_some(header)),
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => Ok(None),
        Err(error) => Err(file_error(path, error)),
    }
}

pub(crate) async fn create(
    database: &Path,
    channel: Option<Channel>,
    requested: &Path,
) -> Result<WorkspaceBackup> {
    let database = fs::canonicalize(database).map_err(|error| file_error(database, error))?;
    if has_backup_marker(&database)? {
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
    let source = open_read_only(&database).await?;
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
    verify_backup_container(&path)?;
    let copy = connect(
        SqliteConnectOptions::new()
            .filename(&path)
            .read_only(true)
            .immutable(true),
    )
    .await?;
    let result = inspect_copy(&copy, &path).await;
    copy.close().await;
    result
}

pub(crate) fn verify_backup_container(path: &Path) -> Result<()> {
    let Some(header) = sqlite_header(path)?.filter(|header| header[68..] == BACKUP_APPLICATION_ID)
    else {
        return Err(Error::InvalidWorkspaceBackup(
            "The file has no RAbbitDen backup marker",
        ));
    };
    if header[18..20] != [1, 1] {
        return Err(Error::InvalidWorkspaceBackup(
            "The backup is not a standalone SQLite file",
        ));
    }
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

async fn connect(options: SqliteConnectOptions) -> Result<SqlitePool> {
    let options = options.foreign_keys(true).pragma("trusted_schema", "OFF");
    Ok(SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await?)
}

pub(crate) async fn open_read_only(path: &Path) -> Result<SqlitePool> {
    connect(SqliteConnectOptions::new().filename(path).read_only(true)).await
}

async fn inspect_copy(copy: &SqlitePool, path: &Path) -> Result<WorkspaceBackup> {
    let expected = connect(SqliteConnectOptions::new().in_memory(true)).await?;
    MIGRATIONS.run(&expected).await?;
    sqlx::query(BACKUP_METADATA_SCHEMA)
        .execute(&expected)
        .await?;
    let schema = "SELECT type, name, tbl_name, sql FROM sqlite_schema WHERE sql IS NOT NULL AND substr(name, 1, 7) <> 'sqlite_' ORDER BY type, name";
    type SchemaObject = (String, String, String, String);
    let actual = sqlx::query_as::<_, SchemaObject>(schema)
        .fetch_all(copy)
        .await?;
    let expected_objects = sqlx::query_as::<_, SchemaObject>(schema)
        .fetch_all(&expected)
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
    {
        let mut connection = copy.acquire().await?;
        inventory::latest_scan_report(&mut connection)
            .await
            .map_err(|error| match error {
                Error::Serialization(_) => {
                    Error::InvalidWorkspaceBackup("The latest scan report is invalid")
                }
                error => error,
            })?;
    }
    jobs::recent(copy).await.map_err(|error| match error {
        Error::Serialization(_) | Error::InvalidStoredValue(_) => {
            Error::InvalidWorkspaceBackup("The recent scan history is invalid")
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

pub(crate) fn available_destination(requested: &Path) -> Result<PathBuf> {
    let absolute = std::path::absolute(requested).map_err(|error| file_error(requested, error))?;
    let (Some(parent), Some(name)) = (absolute.parent(), absolute.file_name()) else {
        return Err(file_error(
            requested,
            io::Error::other("Select a backup file path"),
        ));
    };
    let directory = fs::canonicalize(parent).map_err(|error| file_error(parent, error))?;
    let output = directory.join(name);
    if has_workspace_sidecar_suffix(&output) {
        return Err(Error::BackupDestinationInUse(output));
    }
    if name
        .as_encoded_bytes()
        .eq_ignore_ascii_case(DATABASE.as_bytes())
    {
        let handle = open_no_follow(&directory)
            .and_then(same_file::Handle::from_file)
            .map_err(|error| file_error(&directory, error))?;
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
        drop((self.identity, current));
        // If another process claimed the destination, its content stays intact.
        self.file
            .persist_noclobber(output)
            .map_err(|error| match error.error.kind() {
                io::ErrorKind::AlreadyExists => Error::BackupDestinationInUse(output.into()),
                _ => file_error(output, error.error),
            })?;
        #[cfg(unix)]
        if let Some(parent) = output.parent() {
            fs::File::open(parent)
                .and_then(|directory| directory.sync_all())
                .map_err(|error| file_error(parent, error))?;
        }
        Ok(())
    }
}

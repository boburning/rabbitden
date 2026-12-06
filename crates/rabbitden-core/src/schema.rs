use crate::{Error, Result};
use sqlx::{
    Connection, SqliteConnection, SqlitePool,
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
};
use std::{fs, io, path::Path, time::Duration};

pub(crate) static MIGRATIONS: sqlx::migrate::Migrator = sqlx::migrate!();
pub(crate) const BACKUP_APPLICATION_ID: i32 = i32::from_be_bytes(*b"RABK");
const SQLITE_READONLY_ROLLBACK: &str = "776";
pub(crate) const SQLITE_CORRUPT: &str = "11";
pub(crate) const SQLITE_NOT_A_DATABASE: &str = "26";
const SQLITE_CANNOT_OPEN: i32 = 14;

type SchemaObject = (String, String, String, String);

pub(crate) async fn open_read_only(path: &Path) -> Result<SqlitePool> {
    require_database_file(path)?;
    SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(inspection_options(path).read_only(true))
        .await
        .map_err(|error| database_open_error(path, error.into()))
}

pub(crate) fn database_open_error(path: &Path, error: Error) -> Error {
    if let Error::Database(sqlx::Error::Database(detail)) = &error
        && detail
            .code()
            .and_then(|code| code.parse::<i32>().ok())
            .is_some_and(|code| {
                // The low byte holds the primary SQLite result code.
                code & 0xff == SQLITE_CANNOT_OPEN
            })
    {
        Error::Io {
            path: path.to_path_buf(),
            source: io::Error::other(error),
        }
    } else {
        error
    }
}

pub(crate) fn require_database_file(path: &Path) -> Result<()> {
    let io_error = |source| Error::Io {
        path: path.to_path_buf(),
        source,
    };
    if !fs::symlink_metadata(path).map_err(io_error)?.is_file() {
        return Err(io_error(io::Error::other("Select a regular database file")));
    }
    Ok(())
}

pub(crate) async fn application_id(connection: &mut SqliteConnection) -> Result<i32> {
    Ok(sqlx::query_scalar("PRAGMA application_id")
        .fetch_one(connection)
        .await?)
}

/// Refuse a standalone backup before creating any workspace coordination file.
pub(crate) async fn reject_backup_marker(path: &Path) -> Result<()> {
    require_database_file(path)?;
    let result = async {
        // Like the original header check, only inspect the standalone marker
        // here. Live workspace reads and recovery use the ordinary SQLite VFS.
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(inspection_options(path).read_only(true).immutable(true))
            .await
            .map_err(|error| database_open_error(path, error.into()))?;
        let id = match pool.acquire().await {
            Ok(mut connection) => application_id(&mut connection).await,
            Err(error) => Err(error.into()),
        };
        pool.close().await;
        id
    }
    .await;
    match result {
        Ok(BACKUP_APPLICATION_ID) => Err(Error::WorkspaceIsBackup(path.to_path_buf())),
        Ok(_) => Ok(()),
        // The header probe can see a stale main file when a live workspace has
        // committed WAL pages. The normal SQLite open validates the full state.
        Err(Error::Database(sqlx::Error::Database(error)))
            if matches!(
                error.code().as_deref(),
                Some(SQLITE_READONLY_ROLLBACK | SQLITE_CORRUPT | SQLITE_NOT_A_DATABASE)
            ) =>
        {
            Ok(())
        }
        Err(error) => Err(error),
    }
}

fn inspection_options(path: &Path) -> SqliteConnectOptions {
    SqliteConnectOptions::new()
        .filename(path)
        .pragma("trusted_schema", "OFF")
        .busy_timeout(Duration::from_secs(30))
}

/// The caller holds the schema lock through preflight and migration.
pub(crate) async fn preflight(path: &Path) -> Result<()> {
    let metadata = fs::metadata(path).map_err(|source| Error::Io {
        path: path.into(),
        source,
    })?;
    if !metadata.is_file() {
        return Err(Error::InvalidWorkspaceSchema(
            "Select a regular database file",
        ));
    }
    if metadata.len() == 0 {
        return Ok(());
    }

    match inspect_read_only(path).await {
        Err(Error::Database(sqlx::Error::Database(error)))
            if error.code().as_deref() == Some(SQLITE_READONLY_ROLLBACK) =>
        {
            // SQLite cannot show the last committed state until it rolls back
            // the interrupted transaction. Read the schema with the existing
            // journal mode to let SQLite recover it before validating again.
            let mut recovery = SqliteConnection::connect_with(&inspection_options(path)).await?;
            sqlx::query("SELECT count(*) FROM sqlite_schema")
                .execute(&mut recovery)
                .await?;
            recovery.close().await?;
            inspect_read_only(path).await
        }
        result => result,
    }
}

async fn inspect_read_only(path: &Path) -> Result<()> {
    // Read the committed WAL as well as the main database and use one snapshot.
    let readonly = open_read_only(path).await?;
    let result = {
        let mut read = readonly.begin().await?;
        inspect_workspace(&mut read, path).await.map(|_| ())
    };
    readonly.close().await;
    result
}

/// Validate the workspace on the caller's read snapshot. Return whether its schema is current.
pub(crate) async fn inspect_workspace(read: &mut SqliteConnection, path: &Path) -> Result<bool> {
    Ok(inspect_workspace_version(read, path).await?.1)
}

/// Return the validated schema version and whether it is current.
pub(crate) async fn inspect_workspace_version(
    read: &mut SqliteConnection,
    path: &Path,
) -> Result<(i64, bool)> {
    match application_id(read).await? {
        0 => (),
        BACKUP_APPLICATION_ID => return Err(Error::WorkspaceIsBackup(path.into())),
        _ => {
            return Err(Error::InvalidWorkspaceSchema(
                "The database belongs to another application",
            ));
        }
    }

    let has_receipts: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = '_sqlx_migrations')",
    )
    .fetch_one(&mut *read)
    .await?;
    if !has_receipts {
        if schema_objects(read, 1).await?.is_empty() {
            return Ok((0, false));
        }
        return Err(Error::InvalidWorkspaceSchema(
            "Migration records are missing",
        ));
    }

    let (version, current) = applied_version(read).await?;
    let template = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(SqliteConnectOptions::new().in_memory(true))
        .await?;
    MIGRATIONS.run_to(version, &template).await?;
    let expected = schema_objects(&mut *template.acquire().await?, i64::MAX).await?;
    template.close().await;
    if schema_objects(read, expected.len() as i64 + 1).await? != expected {
        return Err(Error::InvalidWorkspaceSchema(
            "The tables and indexes differ from the recorded schema",
        ));
    }

    if !current {
        let integrity: String = sqlx::query_scalar("PRAGMA quick_check(1)")
            .fetch_one(&mut *read)
            .await?;
        if integrity != "ok" {
            return Err(Error::InvalidWorkspaceSchema(
                "SQLite found damaged data before upgrade",
            ));
        }
    }
    Ok((version, current))
}

pub(crate) async fn applied_version(connection: &mut SqliteConnection) -> Result<(i64, bool)> {
    let mut expected = MIGRATIONS
        .iter()
        .filter(|migration| !migration.migration_type.is_down_migration());
    let limit = expected.clone().count() as i64 + 1;
    // The table belongs to the installed SQLx migrator. Keep the inspection
    // read-only and bounded even when another SQLite database uses this name.
    let records = sqlx::query!(
        r#"SELECT version AS "version!: i64", success AS "success!: i64", checksum
           FROM _sqlx_migrations ORDER BY _sqlx_migrations.version LIMIT ?"#,
        limit,
    )
    .fetch_all(connection)
    .await?;
    let mut version = 0;
    for record in records {
        if !MIGRATIONS.version_exists(record.version) {
            return Err(Error::InvalidWorkspaceSchema(
                "A migration is unknown to this build. Open the workspace with the build that last updated it",
            ));
        }
        if record.success != 1
            || !expected.next().is_some_and(|migration| {
                record.version == migration.version
                    && record.checksum.as_slice() == migration.checksum.as_ref()
            })
        {
            return Err(Error::InvalidWorkspaceSchema(
                "Migration records are incomplete or do not match this build",
            ));
        }
        version = record.version;
    }
    Ok((version, expected.next().is_none()))
}

pub(crate) async fn schema_objects(
    connection: &mut SqliteConnection,
    limit: i64,
) -> Result<Vec<SchemaObject>> {
    Ok(sqlx::query_as(
        "SELECT type, name, tbl_name, sql FROM sqlite_schema
         WHERE sql IS NOT NULL AND substr(name, 1, 7) <> 'sqlite_'
         ORDER BY type, name LIMIT ?",
    )
    .bind(limit)
    .fetch_all(connection)
    .await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ErrorCode, Library};
    use sqlx::sqlite::SqliteJournalMode;

    #[cfg(unix)]
    #[tokio::test]
    async fn workspace_reads_keep_a_live_rollback_lock() {
        use crate::{
            Channel, DiagnosticSelection, LibraryLocation, WorkspaceRestoreTarget,
            backup_restore_destination, inspect_workspace_backup,
        };
        use std::{path::PathBuf, process::Command};

        const CASE: &str = "schema::tests::workspace_reads_keep_a_live_rollback_lock";
        const LOCK_PROBE: &str = "RABBITDEN_TEST_ROLLBACK_LOCK_PROBE";
        const CHANNEL_FIXTURE: &str = "RABBITDEN_TEST_ROLLBACK_CHANNEL_FIXTURE";
        if let Some(path) = std::env::var_os(LOCK_PROBE) {
            let mut challenger = SqliteConnection::connect_with(
                &SqliteConnectOptions::new()
                    .filename(path)
                    .busy_timeout(Duration::ZERO),
            )
            .await
            .unwrap();
            let result = sqlx::query("BEGIN EXCLUSIVE")
                .execute(&mut challenger)
                .await;
            assert!(
                matches!(&result, Err(sqlx::Error::Database(error)) if error.code().as_deref() == Some("5")),
                "{result:?}"
            );
            return;
        }

        let temp = tempfile::tempdir().unwrap();
        let channel_home = std::env::var_os(CHANNEL_FIXTURE).map(PathBuf::from);
        let path = if let Some(home) = &channel_home {
            let path = Channel::Stable.checked_database_path().unwrap();
            assert!(path.starts_with(home));
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            path
        } else {
            temp.path().join("workspace.sqlite3")
        };
        let mut owner = SqliteConnection::connect_with(
            &SqliteConnectOptions::new()
                .filename(&path)
                .create_if_missing(true)
                .journal_mode(SqliteJournalMode::Delete),
        )
        .await
        .unwrap();
        MIGRATIONS.run(&mut owner).await.unwrap();
        let mut read = owner.begin().await.unwrap();
        let root_count: i64 = sqlx::query_scalar("SELECT count(*) FROM library_roots")
            .fetch_one(&mut *read)
            .await
            .unwrap();
        assert_eq!(root_count, 0);

        let assert_contended = |stage| {
            let output = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", CASE])
                .env(LOCK_PROBE, &path)
                .output()
                .unwrap();
            assert!(output.status.success(), "{stage}: {output:?}");
            assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
        };
        let location = LibraryLocation::Explicit(path.clone());
        assert_contended("before inspection");
        reject_backup_marker(&path).await.unwrap();
        assert_contended("after checking workspace startup marker");
        location
            .backup_workspace(temp.path().join("snapshot.sqlite3"))
            .await
            .unwrap();
        assert_contended("after workspace backup");
        location
            .preview_diagnostics(DiagnosticSelection {
                runtime: false,
                inventory: true,
                scan_jobs: false,
            })
            .await
            .unwrap();
        assert_contended("after workspace diagnostics");
        assert!(inspect_workspace_backup(&path).await.is_err());
        assert_contended("after rejecting the live workspace as a backup");
        if channel_home.is_some() {
            backup_restore_destination(
                WorkspaceRestoreTarget::Channel(Channel::Stable),
                path.to_str().unwrap(),
                temp.path().join("destination-backup.sqlite3"),
            )
            .await
            .unwrap();
            assert_contended("after backing up the active stable destination");
        }
        read.rollback().await.unwrap();
        if cfg!(target_os = "linux") && channel_home.is_none() {
            let output = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", CASE])
                .env(CHANNEL_FIXTURE, temp.path())
                .env("HOME", temp.path())
                .env("XDG_DATA_HOME", temp.path().join("data"))
                .env("XDG_CONFIG_HOME", temp.path().join("config"))
                .env("XDG_CACHE_HOME", temp.path().join("cache"))
                .output()
                .unwrap();
            assert!(output.status.success(), "channel fixture: {output:?}");
            assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
        }
    }

    #[tokio::test]
    async fn incompatible_schema_is_rejected_before_sqlite_rewrites_the_file() {
        let temp = tempfile::tempdir().unwrap();
        for (name, change) in [
            (
                "future",
                "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
                 SELECT max(version) + 1, 'future', 1, X'00', 0 FROM _sqlx_migrations",
            ),
            (
                "gap",
                "DELETE FROM _sqlx_migrations WHERE version = 1",
            ),
            (
                "damaged",
                "DROP INDEX library_entries_path",
            ),
            (
                "foreign",
                "DROP TABLE _sqlx_migrations",
            ),
        ] {
            let path = temp.path().join(format!("{name}.sqlite3"));
            let mut writer = SqliteConnection::connect_with(
                &SqliteConnectOptions::new()
                    .filename(&path)
                    .create_if_missing(true)
                    .journal_mode(SqliteJournalMode::Delete),
            )
            .await
            .unwrap();
            MIGRATIONS.run(&mut writer).await.unwrap();
            sqlx::raw_sql(change).execute(&mut writer).await.unwrap();
            writer.close().await.unwrap();

            let original = fs::read(&path).unwrap();
            assert_eq!(&original[18..20], &[1, 1]);
            let error = Library::open(&path).await.err().expect(name);
            assert_eq!(error.code(), ErrorCode::MigrationError, "{name}");
            assert!(matches!(error, Error::InvalidWorkspaceSchema(_)), "{name}: {error}");
            assert_eq!(fs::read(&path).unwrap(), original, "{name}");
        }
    }

    #[tokio::test]
    async fn workspace_upgrade_resumes_after_an_uncommitted_schema_change() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("library.sqlite3");
        let mut writer = SqliteConnection::connect_with(
            &SqliteConnectOptions::new()
                .filename(&path)
                .create_if_missing(true)
                .journal_mode(SqliteJournalMode::Wal),
        )
        .await
        .unwrap();
        MIGRATIONS.run_to(3, &mut writer).await.unwrap();
        sqlx::query("INSERT INTO library_roots (id, path, added_at) VALUES (?, ?, ?)")
            .bind("original-root")
            .bind(temp.path().to_str().unwrap())
            .bind("2026-12-02T12:00:00Z")
            .execute(&mut writer)
            .await
            .unwrap();
        let mut uncommitted = writer.begin().await.unwrap();
        sqlx::query("DROP INDEX library_entries_root")
            .execute(&mut *uncommitted)
            .await
            .unwrap();
        drop(uncommitted);
        writer.close().await.unwrap();

        let workspace = Library::open(&path).await.unwrap();
        let snapshot = workspace.snapshot().await.unwrap();
        assert_eq!(snapshot.roots.len(), 1);
        assert_eq!(snapshot.roots[0].id, "original-root");
        let read = open_read_only(&path).await.unwrap();
        assert!(
            applied_version(&mut read.acquire().await.unwrap())
                .await
                .unwrap()
                .1
        );
        read.close().await;
        let reopened = Library::open(&path).await.unwrap();
        assert_eq!(
            reopened.snapshot().await.unwrap().roots[0].id,
            "original-root"
        );
    }

    #[tokio::test]
    async fn color_play_upgrade_preserves_standard_play_order_and_records() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("library.sqlite3");
        let mut writer = SqliteConnection::connect_with(
            &SqliteConnectOptions::new()
                .filename(&path)
                .create_if_missing(true),
        )
        .await
        .unwrap();
        MIGRATIONS.run_to(50, &mut writer).await.unwrap();
        sqlx::raw_sql(
            "INSERT INTO library_roots (id, locator, added_at) VALUES ('root', '/games', 'seen');
             INSERT INTO library_entries
               (id, root_id, path, relative_path, file_name, extension, size_bytes, sha256,
                availability, first_seen_at, scanned_at, seen_in_scan)
             VALUES
               ('nes', 'root', '/games/first.nes', 'first.nes', 'first.nes', 'nes',
                1, printf('%064d', 1), 'present', 'seen', 'seen', 'scan'),
               ('gb', 'root', '/games/second.gb', 'second.gb', 'second.gb', 'gb',
                2, printf('%064d', 2), 'present', 'seen', 'seen', 'scan');
             INSERT INTO last_retroarch_play
               (copy_id, session_id, source_sha256, page_game_id, ra_hash, started_at, launch_order, system_id)
             VALUES
               ('nes', printf('%032d', 1), printf('%064d', 1), 7, printf('%032d', 3), 'later', 1, 7),
               ('gb', printf('%032d', 2), printf('%064d', 2), 4, printf('%032d', 4), 'earlier', 2, 4);
             UPDATE retroarch_play_order SET last_order = 2;",
        )
        .execute(&mut writer)
        .await
        .unwrap();
        let records = "SELECT copy_id, session_id, source_sha256, page_game_id, ra_hash,
                              started_at, launch_order, system_id
                       FROM last_retroarch_play ORDER BY launch_order";
        type PlayRecord = (String, String, String, i64, String, String, i64, i64);
        let before: Vec<PlayRecord> = sqlx::query_as(records)
            .fetch_all(&mut writer)
            .await
            .unwrap();
        writer.close().await.unwrap();

        let workspace = Library::open(&path).await.unwrap();
        let read = open_read_only(&path).await.unwrap();
        let after: Vec<PlayRecord> = sqlx::query_as(records).fetch_all(&read).await.unwrap();
        assert_eq!(before, after);
        assert_eq!(
            workspace
                .recent_retroarch_play(None)
                .await
                .unwrap()
                .unwrap()
                .copy_id,
            "gb"
        );
        assert_eq!(workspace.reserve_retroarch_play_order().await.unwrap(), 3);
    }

    #[tokio::test]
    async fn schema_eleven_provider_observations_get_stable_copy_ids_on_upgrade() {
        use crate::fingerprint::fingerprint_reader;

        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("provider.sqlite3");
        let mut writer = SqliteConnection::connect_with(
            &SqliteConnectOptions::new()
                .filename(&path)
                .create_if_missing(true)
                .foreign_keys(true),
        )
        .await
        .unwrap();
        MIGRATIONS.run_to(11, &mut writer).await.unwrap();
        let root = "00000000000000000000000000000001";
        sqlx::query(
            "INSERT INTO library_roots (id, locator, added_at, storage_kind)
             VALUES (?, ?, '2026-12-03T00:00:00Z', 'android_document_tree')",
        )
        .bind(root)
        .bind(r#"{"authority":"example.provider","document_id":[1]}"#)
        .execute(&mut writer)
        .await
        .unwrap();
        let previous = fingerprint_reader(b"observed".as_slice(), None, || Ok(())).unwrap();
        let document_id = [0x61_u8, 0, 0, 0xd8];
        sqlx::query(
            "INSERT INTO provider_document_observations (root_id, document_id, size_bytes, sha256, observed_at)
             VALUES (?, ?, ?, ?, '2026-12-03T00:00:00Z')",
        )
        .bind(root)
        .bind(document_id.as_slice())
        .bind(previous.size_bytes as i64)
        .bind(&previous.sha256)
        .execute(&mut writer)
        .await
        .unwrap();
        writer.close().await.unwrap();

        let workspace = Library::open(&path).await.unwrap();
        let read = open_read_only(&path).await.unwrap();
        let (copy_id, size, fingerprint, observed_at): (String, i64, String, String) =
            sqlx::query_as(
                "SELECT copy_id, size_bytes, sha256, observed_at
                 FROM provider_document_observations WHERE root_id = ? AND document_id = ?",
            )
            .bind(root)
            .bind(document_id.as_slice())
            .fetch_one(&read)
            .await
            .unwrap();
        read.close().await;
        assert_eq!(copy_id.len(), 32);
        assert_eq!(size, previous.size_bytes as i64);
        assert_eq!(fingerprint, previous.sha256);
        assert_eq!(observed_at, "2026-12-03T00:00:00Z");
        assert_eq!(
            workspace
                .record_android_document(root, &[0x61, 0xd800], &previous)
                .await
                .unwrap(),
            copy_id
        );
    }

    #[tokio::test]
    async fn preflight_reads_future_receipts_committed_in_the_wal() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("library.sqlite3");
        let mut writer = SqliteConnection::connect_with(
            &SqliteConnectOptions::new()
                .filename(&path)
                .create_if_missing(true)
                .journal_mode(SqliteJournalMode::Wal),
        )
        .await
        .unwrap();
        MIGRATIONS.run(&mut writer).await.unwrap();
        sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)")
            .execute(&mut writer)
            .await
            .unwrap();
        let original = fs::read(&path).unwrap();
        sqlx::query(
            "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
             SELECT max(version) + 1, 'future', 1, X'00', 0 FROM _sqlx_migrations",
        )
        .execute(&mut writer)
        .await
        .unwrap();
        assert_eq!(fs::read(&path).unwrap(), original);
        let error = Library::open(&path).await.err().unwrap();
        assert_eq!(error.code(), ErrorCode::MigrationError);
        assert!(
            matches!(&error, Error::InvalidWorkspaceSchema(message)
                if message.contains("build that last updated")),
            "{error}"
        );
        assert_eq!(fs::read(&path).unwrap(), original);
        writer.close().await.unwrap();
    }

    #[tokio::test]
    async fn startup_recovers_a_hot_rollback_journal_before_changing_mode() {
        use crate::paths::with_suffix;

        let temp = tempfile::tempdir().unwrap();
        let original = temp.path().join("original.sqlite3");
        let interrupted = temp.path().join("interrupted.sqlite3");
        let mut writer = SqliteConnection::connect_with(
            &SqliteConnectOptions::new()
                .filename(&original)
                .create_if_missing(true)
                .journal_mode(SqliteJournalMode::Delete)
                .pragma("cache_size", "4"),
        )
        .await
        .unwrap();
        MIGRATIONS.run(&mut writer).await.unwrap();
        sqlx::query(
            "INSERT INTO library_roots (id, locator, added_at) VALUES ('kept', 'original', '2026-12-02T12:00:00Z')",
        )
        .execute(&mut writer)
        .await
        .unwrap();

        let mut uncommitted = writer.begin().await.unwrap();
        sqlx::query(
            "WITH RECURSIVE fixtures(n) AS (VALUES(1) UNION ALL SELECT n + 1 FROM fixtures WHERE n < 32)
             INSERT INTO library_roots (id, locator, added_at)
             SELECT 'uncommitted-' || n, printf('%04096d', n), '2026-12-02T12:00:00Z' FROM fixtures",
        )
        .execute(&mut *uncommitted)
        .await
        .unwrap();
        // The tiny page cache forces writes to spill. Capture the database
        // and journal together while the writer is stopped between statements.
        fs::copy(&original, &interrupted).unwrap();
        fs::copy(
            with_suffix(&original, "-journal"),
            with_suffix(&interrupted, "-journal"),
        )
        .unwrap();
        uncommitted.rollback().await.unwrap();
        writer.close().await.unwrap();

        let Err(Error::Database(sqlx::Error::Database(error))) =
            inspect_read_only(&interrupted).await
        else {
            panic!("The copied database must require SQLite rollback");
        };
        assert_eq!(error.code().as_deref(), Some(SQLITE_READONLY_ROLLBACK));
        let workspace = Library::open(&interrupted).await.unwrap();
        let snapshot = workspace.snapshot().await.unwrap();
        assert_eq!(snapshot.roots.len(), 1);
        assert_eq!(snapshot.roots[0].id, "kept");
        assert!(!with_suffix(&interrupted, "-journal").exists());
    }
}

use crate::{
    Error, LibraryOverview, LibraryPage, LibraryPageRequest, LibraryRoot, LibrarySnapshot, Result,
    ScanJob, ScanJobState, ScanReport, ScanUpdate, backup, inventory, jobs,
    paths::{claim_schema, try_claim_scan},
    scanner::{self, ScanDiagnostics, ScanProgress, ScannedFile},
    staging,
};
use same_file::Handle;
use sqlx::{
    SqliteConnection, SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions},
};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use tokio::{
    sync::{broadcast, mpsc},
    time::Instant,
};

const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);
pub(crate) static MIGRATIONS: sqlx::migrate::Migrator = sqlx::migrate!();

/// One local inventory. Clones share a database pool.
#[derive(Clone)]
pub struct Library {
    pool: SqlitePool,
    database_path: PathBuf,
    scan_updates: broadcast::Sender<ScanUpdate>,
}

struct ScanRun {
    id: String,
    root_path: String,
    root_to_rebind: Option<String>,
    started_at: String,
    selected_root: Option<Handle>,
}

impl Library {
    pub async fn open(path: impl AsRef<Path>) -> Result<Self> {
        let requested = path.as_ref();
        let absolute = std::path::absolute(requested).map_err(|source| Error::Io {
            path: requested.into(),
            source,
        })?;
        let database_path = resolve_database_path(&absolute)?;
        if backup::has_backup_marker(&database_path)? {
            return Err(Error::WorkspaceIsBackup(database_path));
        }
        let _schema_lock = claim_schema(&database_path).await?;
        let options = SqliteConnectOptions::new()
            .filename(&database_path)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal)
            .busy_timeout(Duration::from_secs(30));
        let pool = SqlitePoolOptions::new()
            .max_connections(4)
            .connect_with(options)
            .await?;
        MIGRATIONS.run(&pool).await?;
        Ok(Self {
            pool,
            database_path,
            scan_updates: broadcast::Sender::new(16),
        })
    }

    pub fn database_path(&self) -> &Path {
        &self.database_path
    }

    /// Subscribe to updates from this core instance. The scan job list is authoritative.
    pub fn subscribe_scan_updates(&self) -> broadcast::Receiver<ScanUpdate> {
        self.scan_updates.subscribe()
    }

    /// Read one consistent snapshot, including its latest committed scan report.
    pub async fn snapshot(&self) -> Result<LibrarySnapshot> {
        let mut transaction = self.pool.begin().await?;
        let roots = sqlx::query_as!(
            LibraryRoot,
            "SELECT id, path, added_at, last_scanned_at FROM library_roots ORDER BY path, id",
        )
        .fetch_all(&mut *transaction)
        .await?;
        let entries = inventory::snapshot_entries(&mut transaction).await?;
        let last_scan = inventory::latest_scan_report(&mut transaction).await?;
        transaction.commit().await?;
        Ok(LibrarySnapshot {
            schema_version: 1,
            roots,
            entries,
            last_scan,
        })
    }

    /// Read counts and roots from a single published inventory revision.
    pub async fn library_overview(&self) -> Result<LibraryOverview> {
        inventory::overview(&self.pool).await
    }

    /// Read the scan report for the published revision shown to the user.
    pub async fn library_report(&self, revision: &str) -> Result<Option<ScanReport>> {
        let revision = revision.parse().map_err(|_| Error::LibraryChanged)?;
        let mut connection = self.pool.acquire().await?;
        inventory::scan_report(&mut connection, revision).await
    }

    /// Read a bounded, consistently ordered page from the current inventory.
    pub async fn library_page(&self, request: LibraryPageRequest) -> Result<LibraryPage> {
        inventory::page(&self.pool, request).await
    }

    /// Inventory a directory without modifying its files. Every present file is
    /// rehashed. Unchanged counts compare content digests, not size/mtime hints.
    pub async fn scan(&self, root: impl AsRef<Path>) -> Result<ScanReport> {
        self.schedule_scan(root.as_ref().into(), None, None).await
    }

    /// Rebind a selected logical root to a folder and publish its complete scan.
    pub async fn rebind_root(
        &self,
        root_id: &str,
        replacement: impl AsRef<Path>,
    ) -> Result<ScanReport> {
        self.schedule_scan(replacement.as_ref().into(), Some(root_id.into()), None)
            .await
    }

    /// Read the 50 most recent scan attempts, recovering an abandoned attempt first.
    pub async fn scan_jobs(&self) -> Result<Vec<ScanJob>> {
        let recent = jobs::recent(&self.pool).await?;
        if recent
            .first()
            .is_some_and(|job| job.state == ScanJobState::Running)
            && self.recover_abandoned_scan().await?
        {
            return jobs::recent(&self.pool).await;
        }
        Ok(recent)
    }

    /// Request cancellation, or return the outcome if the scan has already ended.
    pub async fn cancel_scan(&self, id: &str) -> Result<ScanJob> {
        jobs::request_cancel(&self.pool, id).await?;
        let job = jobs::find(&self.pool, id).await?;
        if job.state == ScanJobState::Running && self.recover_abandoned_scan().await? {
            return jobs::find(&self.pool, id).await;
        }
        Ok(job)
    }

    /// Create a new attempt for an ended scan that did not publish inventory.
    pub async fn retry_scan(&self, id: &str) -> Result<ScanReport> {
        let job = jobs::find(&self.pool, id).await?;
        let job = if job.state == ScanJobState::Running && self.recover_abandoned_scan().await? {
            jobs::find(&self.pool, id).await?
        } else {
            job
        };
        if !jobs::can_retry(job.state) {
            return Err(Error::ScanJobNotRetryable(id.into()));
        }
        self.schedule_scan(job.root_path.into(), job.rebind_root_id, Some(job.id))
            .await
    }

    async fn recover_abandoned_scan(&self) -> Result<bool> {
        let Some(_lock) = try_claim_scan(&self.database_path)? else {
            return Ok(false);
        };
        jobs::recover(&self.pool).await?;
        Ok(true)
    }

    async fn schedule_scan(
        &self,
        requested: PathBuf,
        root_to_rebind: Option<String>,
        retry_of: Option<String>,
    ) -> Result<ScanReport> {
        let library = self.clone();
        // The scheduler keeps ownership if a native caller stops waiting for its response.
        tokio::spawn(async move {
            library
                .scan_location(requested, root_to_rebind, retry_of)
                .await
        })
        .await?
    }

    async fn scan_location(
        &self,
        requested: PathBuf,
        root_to_rebind: Option<String>,
        retry_of: Option<String>,
    ) -> Result<ScanReport> {
        let root = fs::canonicalize(&requested).map_err(|source| Error::Io {
            path: requested.clone(),
            source,
        })?;
        if retry_of.is_some() && root != requested {
            return Err(Error::Io {
                path: requested,
                source: std::io::Error::other("The saved scan path now points to another location"),
            });
        }
        if !root.is_dir() {
            return Err(Error::InvalidRoot(root));
        }
        let root_path = root
            .to_str()
            .ok_or_else(|| Error::UnsupportedPath(root.clone()))?
            .to_owned();
        let selected_root = root_to_rebind
            .as_ref()
            .map(|_| scanner::open_root_directory(&root))
            .transpose()
            .map_err(|error| Error::RebindIncomplete {
                path: root.clone(),
                issue: error.to_string(),
            })?;
        let _lock = try_claim_scan(&self.database_path)?.ok_or(Error::ScanInProgress)?;
        jobs::recover(&self.pool).await?;
        let started_at = jobs::now();
        let id = jobs::start(
            &self.pool,
            &root_path,
            root_to_rebind.as_deref(),
            retry_of.as_deref(),
            &started_at,
        )
        .await?;
        let run = Arc::new(ScanRun {
            id,
            root_path,
            root_to_rebind,
            started_at,
            selected_root,
        });
        let progress = Arc::new(ScanProgress::default());
        self.announce_scan(&run, ScanJobState::Running, 0);
        let result = self.collect(&run, &progress).await;
        let result = match result {
            Ok(collected) => self.publish(&run, collected, progress.examined()).await,
            Err(error) => Err(error),
        };
        let examined = progress.examined();
        if let Err(error) = &result {
            if let Some(state) = jobs::fail(&self.pool, &run.id, examined, error).await? {
                self.announce_scan(&run, state, examined);
                if state == ScanJobState::Cancelled {
                    return Err(Error::ScanCancelled(run.id.clone()));
                }
            }
        } else {
            self.announce_scan(&run, ScanJobState::Completed, examined);
        }
        result
    }

    fn announce_scan(&self, run: &ScanRun, state: ScanJobState, examined: i64) {
        if self.scan_updates.receiver_count() == 0 {
            return;
        }
        let _ = self.scan_updates.send(ScanUpdate {
            job_id: run.id.clone(),
            root_path: run.root_path.clone(),
            state,
            files_examined: examined as u64,
        });
    }

    async fn collect(
        &self,
        run: &Arc<ScanRun>,
        progress: &Arc<ScanProgress>,
    ) -> Result<ScanDiagnostics> {
        let database = self.database_path.clone();
        let input = Arc::clone(run);
        let scanner_progress = Arc::clone(progress);
        let (sender, mut receiver) = mpsc::channel(staging::BATCH_SIZE);
        let worker = tokio::task::spawn_blocking(move || {
            scanner::collect(
                Path::new(&input.root_path),
                &database,
                input.selected_root.as_ref(),
                &scanner_progress,
                |file| {
                    sender.blocking_send(file).map_err(|_| {
                        io::Error::new(io::ErrorKind::BrokenPipe, "The scan staging queue closed")
                    })
                },
            )
        });
        let staging_outcome = self.stage_observations(run, progress, &mut receiver).await;
        if staging_outcome.is_err() {
            progress.cancel();
        }
        // Release a worker that may be waiting for room in the queue. Keep the
        // workspace lock until the worker actually stops and drops its handles.
        drop(receiver);
        let collected = worker.await;
        staging_outcome?;
        collected?.map_err(|error| Error::RebindIncomplete {
            path: PathBuf::from(&run.root_path),
            issue: error.to_string(),
        })
    }

    async fn stage_observations(
        &self,
        run: &ScanRun,
        progress: &ScanProgress,
        receiver: &mut mpsc::Receiver<ScannedFile>,
    ) -> Result<()> {
        let mut files = Vec::with_capacity(staging::BATCH_SIZE);
        let mut checkpoint_at = Instant::now() + PROGRESS_INTERVAL;
        let mut last_reported = 0;
        loop {
            let until_full = staging::BATCH_SIZE - files.len();
            let received =
                tokio::time::timeout_at(checkpoint_at, receiver.recv_many(&mut files, until_full))
                    .await;
            let closed = matches!(received, Ok(0));
            let checkpoint_due = Instant::now() >= checkpoint_at;
            if (closed || checkpoint_due || files.len() == staging::BATCH_SIZE) && !files.is_empty()
            {
                staging::write(&self.pool, &run.id, &files).await?;
                files.clear();
            }
            if closed {
                return Ok(());
            }
            if checkpoint_due {
                let examined = progress.examined();
                if jobs::checkpoint(&self.pool, &run.id, examined).await? {
                    return Err(Error::ScanCancelled(run.id.clone()));
                }
                if examined != last_reported {
                    self.announce_scan(run, ScanJobState::Running, examined);
                    last_reported = examined;
                }
                checkpoint_at = Instant::now() + PROGRESS_INTERVAL;
            }
        }
    }

    async fn publish(
        &self,
        run: &ScanRun,
        collected: ScanDiagnostics,
        examined: i64,
    ) -> Result<ScanReport> {
        if let (Some(_), Some(issue)) = (&run.root_to_rebind, collected.issues.first()) {
            return Err(Error::RebindIncomplete {
                path: PathBuf::from(&run.root_path),
                issue: format!("{} ({})", issue.path, issue.message),
            });
        }
        let mut transaction = self.pool.begin().await?;
        jobs::begin_publication(&mut transaction, &run.id, examined).await?;
        let root_id = match &run.root_to_rebind {
            Some(root_id) => bind_existing_root(&mut transaction, root_id, &run.root_path).await?,
            None => {
                sqlx::query_scalar!(
                    r#"INSERT INTO library_roots (id, path, added_at)
                   VALUES (lower(hex(randomblob(16))), ?, ?)
                   ON CONFLICT(path) DO UPDATE SET path = excluded.path
                   RETURNING id AS "id!: String""#,
                    run.root_path,
                    run.started_at,
                )
                .fetch_one(&mut *transaction)
                .await?
            }
        };
        let history_id = sqlx::query!(
            "INSERT INTO scan_history (root_id, completed_at, report_json) VALUES (?, ?, '{}')",
            root_id,
            run.started_at,
        )
        .execute(&mut *transaction)
        .await?
        .last_insert_rowid();
        let scan_id = history_id.to_string();
        let counts = staging::counts(&mut transaction, &run.id, &root_id).await?;
        let completed_at = jobs::now();
        let mut report = ScanReport {
            root_id: root_id.clone(),
            root_path: run.root_path.clone(),
            started_at: run.started_at.clone(),
            completed_at: completed_at.clone(),
            files_scanned: counts.scanned as u64,
            files_added: counts.added as u64,
            files_updated: counts.updated as u64,
            files_unchanged: counts.unchanged as u64,
            files_missing: 0,
            symlinks_skipped: collected.symlinks_skipped,
            failed_files: collected.issues.len() as u64,
            complete: collected.issues.is_empty(),
            issues: collected.issues,
        };
        staging::publish(&mut transaction, &run.id, &root_id, &completed_at, &scan_id).await?;
        // Missing is a fact only after a complete traversal. Partial scans keep
        // earlier presence/history intact rather than silently losing entries.
        if report.complete {
            report.files_missing = sqlx::query!(
                "UPDATE library_entries SET availability = 'missing' WHERE root_id = ? AND seen_in_scan != ? AND availability = 'present'",
                root_id,
                scan_id,
            )
            .execute(&mut *transaction)
            .await?
            .rows_affected();
        }
        if run.root_to_rebind.is_some() {
            let separator = std::path::MAIN_SEPARATOR;
            let mut prefix = report.root_path.clone();
            if !prefix.ends_with(separator) {
                prefix.push(separator);
            }
            sqlx::query!(
                "UPDATE library_entries SET path = ? || relative_path WHERE root_id = ? AND availability = 'missing'",
                prefix,
                root_id,
            )
            .execute(&mut *transaction)
            .await?;
        }
        sqlx::query!(
            "UPDATE library_roots SET last_scanned_at = ? WHERE id = ?",
            completed_at,
            root_id,
        )
        .execute(&mut *transaction)
        .await?;
        let report_json = serde_json::to_string(&report)?;
        sqlx::query!(
            "UPDATE scan_history SET completed_at = ?, report_json = ? WHERE id = ?",
            completed_at,
            report_json,
            history_id,
        )
        .execute(&mut *transaction)
        .await?;
        jobs::complete(&mut transaction, &run.id, history_id, &completed_at).await?;
        staging::clear(&mut transaction, &run.id).await?;
        scanner::verify_root(Path::new(&report.root_path), run.selected_root.as_ref()).map_err(
            |error| Error::RebindIncomplete {
                path: PathBuf::from(&report.root_path),
                issue: error.to_string(),
            },
        )?;
        transaction.commit().await?;
        Ok(report)
    }
}

async fn bind_existing_root(
    connection: &mut SqliteConnection,
    root_id: &str,
    path: &str,
) -> Result<String> {
    let bound_id = sqlx::query_scalar!(
        r#"UPDATE library_roots SET path = ?
           WHERE id = ? AND NOT EXISTS (
               SELECT 1 FROM library_roots WHERE path = ? AND id <> ?
           )
           RETURNING id AS "id!: String""#,
        path,
        root_id,
        path,
        root_id,
    )
    .fetch_optional(&mut *connection)
    .await?;
    if let Some(id) = bound_id {
        return Ok(id);
    }
    let existing = sqlx::query_scalar!("SELECT id FROM library_roots WHERE id = ?", root_id)
        .fetch_optional(connection)
        .await?;
    match existing {
        Some(_) => Err(Error::RootPathInUse(path.into())),
        None => Err(Error::RootNotFound(root_id.into())),
    }
}

fn resolve_database_path(path: &Path) -> Result<PathBuf> {
    let io_error = |source| Error::Io {
        path: path.into(),
        source,
    };
    match fs::canonicalize(path) {
        Ok(database) => return Ok(database),
        Err(error) if error.kind() == io::ErrorKind::NotFound => (),
        Err(error) => return Err(io_error(error)),
    }
    let (Some(parent), Some(file)) = (path.parent(), path.file_name()) else {
        return Err(io_error(io::Error::other(
            "A database file path is required",
        )));
    };
    fs::create_dir_all(parent).map_err(io_error)?;
    let candidate = fs::canonicalize(parent).map_err(io_error)?.join(file);
    // Create only at this concrete path. Letting SQLite create a missing target
    // through a dangling link could put its data and coordination locks apart.
    match fs::File::create_new(&candidate) {
        Ok(_) => (),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => (),
        Err(error) => return Err(io_error(error)),
    }
    fs::canonicalize(candidate).map_err(io_error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ErrorCode;

    #[tokio::test]
    async fn staged_work_stays_out_of_backups_and_cancelled_publications() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("library.sqlite3");
        let library = Library::open(&path).await.unwrap();
        let reader = Library::open(&path).await.unwrap();
        let root = temp.path().join("files");
        fs::create_dir(&root).unwrap();
        let file = root.join("fixture.bin");
        fs::write(&file, b"previous bytes").unwrap();
        library.scan(&root).await.unwrap();
        let before = serde_json::to_value(library.snapshot().await.unwrap()).unwrap();
        fs::write(&file, b"new bytes").unwrap();

        let ownership = try_claim_scan(library.database_path()).unwrap().unwrap();
        let root = fs::canonicalize(root).unwrap();
        let root_path = root.to_str().unwrap().to_owned();
        let started_at = jobs::now();
        let id = jobs::start(&library.pool, &root_path, None, None, &started_at)
            .await
            .unwrap();
        assert_eq!(
            reader.scan_jobs().await.unwrap()[0].state,
            ScanJobState::Running
        );
        assert_eq!(
            reader.scan(&root).await.unwrap_err().code(),
            ErrorCode::ScanInProgress
        );
        let progress = Arc::new(ScanProgress::default());
        let run = Arc::new(ScanRun {
            id,
            root_path,
            root_to_rebind: None,
            started_at,
            selected_root: None,
        });
        let collected = library.collect(&run, &progress).await.unwrap();
        let staged_count = || {
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM scan_staged_files")
                .fetch_one(&library.pool)
        };
        assert_eq!(staged_count().await.unwrap(), 1);
        let output = temp.path().join("local-backup.sqlite3");
        let backup = crate::LibraryLocation::Explicit(path.clone())
            .backup_workspace(&output)
            .await
            .unwrap();
        assert_eq!(backup.files, 1);
        let copied = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                SqliteConnectOptions::new()
                    .filename(&output)
                    .read_only(true),
            )
            .await
            .unwrap();
        let copied_jobs = jobs::recent(&copied).await.unwrap();
        assert_eq!(copied_jobs[0].id, run.id);
        assert_eq!(copied_jobs[0].state, ScanJobState::Interrupted);
        assert_eq!(copied_jobs[1].state, ScanJobState::Completed);
        let copied_staging: i64 = sqlx::query_scalar("SELECT count(*) FROM scan_staged_files")
            .fetch_one(&copied)
            .await
            .unwrap();
        assert_eq!(copied_staging, 0);
        let mut backup_connection = copied.acquire().await.unwrap();
        let entries = inventory::snapshot_entries(&mut backup_connection)
            .await
            .unwrap();
        assert_eq!(serde_json::to_value(entries).unwrap(), before["entries"]);
        drop(backup_connection);
        copied.close().await;

        let altered = temp.path().join("altered-backup.sqlite3");
        fs::copy(&output, &altered).unwrap();
        let invalid = SqlitePoolOptions::new()
            .connect_with(SqliteConnectOptions::new().filename(&altered))
            .await
            .unwrap();
        sqlx::query("UPDATE _sqlx_migrations SET checksum = x'00' WHERE version = 1")
            .execute(&invalid)
            .await
            .unwrap();
        invalid.close().await;
        let altered_bytes = fs::read(&altered).unwrap();
        assert_eq!(
            crate::inspect_workspace_backup(&altered)
                .await
                .unwrap_err()
                .code(),
            ErrorCode::InvalidWorkspaceBackup
        );
        assert_eq!(fs::read(&altered).unwrap(), altered_bytes);
        fs::copy(&output, &altered).unwrap();
        let invalid = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(SqliteConnectOptions::new().filename(&altered))
            .await
            .unwrap();
        sqlx::query("UPDATE scan_history SET report_json = 'invalid stored report'")
            .execute(&invalid)
            .await
            .unwrap();
        invalid.close().await;
        assert_eq!(
            crate::inspect_workspace_backup(&altered)
                .await
                .unwrap_err()
                .code(),
            ErrorCode::InvalidWorkspaceBackup
        );
        fs::copy(&output, &altered).unwrap();
        let invalid = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(SqliteConnectOptions::new().filename(&altered))
            .await
            .unwrap();
        sqlx::query("DROP TABLE scan_staged_files")
            .execute(&invalid)
            .await
            .unwrap();
        invalid.close().await;
        assert_eq!(
            crate::inspect_workspace_backup(&altered)
                .await
                .unwrap_err()
                .code(),
            ErrorCode::InvalidWorkspaceBackup
        );

        fs::copy(&output, &altered).unwrap();
        let invalid = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                SqliteConnectOptions::new()
                    .filename(&altered)
                    .journal_mode(SqliteJournalMode::Wal),
            )
            .await
            .unwrap();
        invalid.close().await;
        assert_eq!(&fs::read(&altered).unwrap()[18..20], &[2, 2]);
        assert_eq!(
            crate::inspect_workspace_backup(&altered)
                .await
                .unwrap_err()
                .code(),
            ErrorCode::InvalidWorkspaceBackup
        );
        for suffix in ["-wal", "-shm"] {
            assert!(!crate::paths::with_suffix(&altered, suffix).exists());
        }
        let rollback_source = temp.path().join("rollback-source.sqlite3");
        let original = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                SqliteConnectOptions::new()
                    .filename(&rollback_source)
                    .create_if_missing(true)
                    .journal_mode(SqliteJournalMode::Delete),
            )
            .await
            .unwrap();
        MIGRATIONS.run(&original).await.unwrap();
        original.close().await;
        let initial = fs::read(&rollback_source).unwrap();
        assert_eq!(&initial[18..20], &[1, 1]);
        crate::LibraryLocation::Explicit(rollback_source.clone())
            .backup_workspace(temp.path().join("rollback-backup.sqlite3"))
            .await
            .unwrap();
        assert_eq!(fs::read(&rollback_source).unwrap(), initial);
        assert_eq!(staged_count().await.unwrap(), 1);
        assert_eq!(
            reader.scan_jobs().await.unwrap()[0].state,
            ScanJobState::Running
        );
        assert!(reader.cancel_scan(&run.id).await.unwrap().cancel_requested);
        assert_eq!(
            library
                .publish(&run, collected, progress.examined())
                .await
                .unwrap_err()
                .code(),
            ErrorCode::ScanCancelled
        );
        drop(ownership);

        let cancelled = reader.scan_jobs().await.unwrap().remove(0);
        assert_eq!(cancelled.state, ScanJobState::Cancelled);
        assert_eq!(cancelled.error_code, Some(ErrorCode::ScanCancelled));
        assert_eq!(staged_count().await.unwrap(), 0);
        assert_eq!(
            serde_json::to_value(reader.snapshot().await.unwrap()).unwrap(),
            before
        );

        let report = reader.retry_scan(&cancelled.id).await.unwrap();
        assert_eq!(report.files_updated, 1);
        let completed = reader.scan_jobs().await.unwrap().remove(0);
        assert_eq!(completed.state, ScanJobState::Completed);
        assert_eq!(completed.retry_of.as_deref(), Some(cancelled.id.as_str()));
        assert_eq!(completed.files_examined, 1);
        assert_eq!(staged_count().await.unwrap(), 0);
        assert_eq!(
            reader.cancel_scan(&completed.id).await.unwrap().state,
            ScanJobState::Completed
        );
        assert_eq!(fs::read(file).unwrap(), b"new bytes");
    }
}

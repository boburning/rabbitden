use crate::{
    Availability, Compatibility, Error, LibraryEntry, LibraryRoot, LibrarySnapshot, Result,
    ScanJob, ScanJobState, ScanReport, jobs,
    paths::{claim_schema, try_claim_scan},
    scanner::{self, ScanCollection, ScanProgress},
};
use same_file::Handle;
use sqlx::{
    SqliteConnection, SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions},
};
use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

/// One local inventory. Clones share a database pool.
#[derive(Clone)]
pub struct Library {
    pool: SqlitePool,
    database_path: PathBuf,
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
        sqlx::migrate!().run(&pool).await?;
        Ok(Self {
            pool,
            database_path,
        })
    }

    pub fn database_path(&self) -> &Path {
        &self.database_path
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
        let rows = sqlx::query!(
            "SELECT id, root_id, path, relative_path, file_name, extension, size_bytes, sha256, availability, first_seen_at, scanned_at FROM library_entries ORDER BY path, root_id"
        )
        .fetch_all(&mut *transaction)
        .await?;
        let mut entries = Vec::with_capacity(rows.len());
        for row in rows {
            let size_bytes = u64::try_from(row.size_bytes)
                .map_err(|_| Error::InvalidStoredValue("negative file size".into()))?;
            let availability = match row.availability.as_str() {
                "present" => Availability::Present,
                "missing" => Availability::Missing,
                other => return Err(Error::InvalidStoredValue(format!("availability {other}"))),
            };
            entries.push(LibraryEntry {
                id: row.id,
                root_id: row.root_id,
                path: row.path,
                relative_path: row.relative_path,
                file_name: row.file_name,
                extension: row.extension,
                size_bytes,
                sha256: row.sha256,
                compatibility: Compatibility::NotChecked,
                availability,
                first_seen_at: row.first_seen_at,
                scanned_at: row.scanned_at,
            });
        }
        let report =
            sqlx::query_scalar!("SELECT report_json FROM scan_history ORDER BY id DESC LIMIT 1")
                .fetch_optional(&mut *transaction)
                .await?;
        let last_scan = report.map(|json| serde_json::from_str(&json)).transpose()?;
        transaction.commit().await?;
        Ok(LibrarySnapshot {
            schema_version: 1,
            roots,
            entries,
            last_scan,
        })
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
        let result = self.collect(&run, &progress).await;
        let result = match result {
            Ok(collected) => self.publish(&run, collected, progress.examined()).await,
            Err(error) => Err(error),
        };
        if let Err(error) = &result
            && jobs::fail(&self.pool, &run.id, progress.examined(), error).await?
        {
            return Err(Error::ScanCancelled(run.id.clone()));
        }
        result
    }

    async fn collect(
        &self,
        run: &Arc<ScanRun>,
        progress: &Arc<ScanProgress>,
    ) -> Result<ScanCollection> {
        let database = self.database_path.clone();
        let input = Arc::clone(run);
        let scanner_progress = Arc::clone(progress);
        let mut worker = tokio::task::spawn_blocking(move || {
            scanner::collect(
                Path::new(&input.root_path),
                &database,
                input.selected_root.as_ref(),
                &scanner_progress,
            )
        });
        loop {
            match tokio::time::timeout(Duration::from_millis(250), &mut worker).await {
                Ok(collected) => {
                    return collected?.map_err(|error| Error::RebindIncomplete {
                        path: PathBuf::from(&run.root_path),
                        issue: error.to_string(),
                    });
                }
                Err(_) => {
                    let requested =
                        jobs::checkpoint(&self.pool, &run.id, progress.examined()).await;
                    if matches!(requested, Ok(false)) {
                        continue;
                    }
                    progress.cancel();
                    let _ = worker.await;
                    requested?;
                    return Err(Error::ScanCancelled(run.id.clone()));
                }
            }
        }
    }

    async fn publish(
        &self,
        run: &ScanRun,
        collected: ScanCollection,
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
        let rows = sqlx::query!(
            "SELECT relative_path, sha256, availability FROM library_entries WHERE root_id = ?",
            root_id,
        )
        .fetch_all(&mut *transaction)
        .await?;
        let mut previous = HashMap::<String, (String, String)>::with_capacity(rows.len());
        for row in rows {
            previous.insert(row.relative_path, (row.sha256, row.availability));
        }
        let completed_at = jobs::now();
        let mut report = ScanReport {
            root_id: root_id.clone(),
            root_path: run.root_path.clone(),
            started_at: run.started_at.clone(),
            completed_at: completed_at.clone(),
            files_scanned: collected.files.len() as u64,
            files_added: 0,
            files_updated: 0,
            files_unchanged: 0,
            files_missing: 0,
            symlinks_skipped: collected.symlinks_skipped,
            failed_files: collected.issues.len() as u64,
            complete: collected.issues.is_empty(),
            issues: collected.issues,
        };
        for file in collected.files {
            match previous.get(&file.relative_path) {
                None => report.files_added += 1,
                Some((digest, availability))
                    if digest == &file.sha256 && availability == "present" =>
                {
                    report.files_unchanged += 1
                }
                Some(_) => report.files_updated += 1,
            }
            let size_bytes = file.size_bytes as i64;
            sqlx::query!(
                "INSERT INTO library_entries (id, root_id, path, relative_path, file_name, extension, size_bytes, sha256, compatibility, availability, first_seen_at, scanned_at, seen_in_scan) VALUES (lower(hex(randomblob(16))), ?, ?, ?, ?, ?, ?, ?, 'not_checked', 'present', ?, ?, ?) ON CONFLICT(root_id, relative_path) DO UPDATE SET path = excluded.path, file_name = excluded.file_name, extension = excluded.extension, size_bytes = excluded.size_bytes, sha256 = excluded.sha256, compatibility = 'not_checked', availability = 'present', scanned_at = excluded.scanned_at, seen_in_scan = excluded.seen_in_scan",
                root_id,
                file.path,
                file.relative_path,
                file.file_name,
                file.extension,
                size_bytes,
                file.sha256,
                completed_at,
                completed_at,
                scan_id,
            )
            .execute(&mut *transaction)
            .await?;
        }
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
    async fn cancellation_and_restart_preserve_the_last_inventory_until_retry() {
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
        assert!(reader.cancel_scan(&id).await.unwrap().cancel_requested);

        let progress = ScanProgress::default();
        let collected = scanner::collect(&root, library.database_path(), None, &progress).unwrap();
        let run = ScanRun {
            id,
            root_path,
            root_to_rebind: None,
            started_at,
            selected_root: None,
        };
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
        assert_eq!(
            reader.cancel_scan(&completed.id).await.unwrap().state,
            ScanJobState::Completed
        );
        assert_eq!(fs::read(file).unwrap(), b"new bytes");
    }
}

use crate::{
    DesktopWatchRoot, Error, Result, ScanJobState, ScanReport, ScanUpdate, jobs,
    paths::{try_claim_scan, verify_saved_root_path},
    scanner::{self, CollectedScan, CollectionFailure, ScanProgress, ScanRoot},
};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqliteExecutor, SqlitePool};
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

mod staging;

const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);

// One operation owns traversal, bounded staging, and the publication transaction.
struct Operation {
    pool: SqlitePool,
    database_path: PathBuf,
    scan_updates: broadcast::Sender<ScanUpdate>,
}

pub(super) enum ScanTarget {
    Path(PathBuf),
    Refresh {
        root_id: String,
        reviewed_path: Option<String>,
    },
    Rebind {
        root_id: String,
        reviewed: Option<RootRebindReview>,
        replacement: PathBuf,
    },
    Watch(Box<DesktopWatchRoot>),
}

/// The saved folder binding presented before a replacement folder is chosen.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RootRebindReview {
    pub(crate) root_id: String,
    pub(crate) path: String,
    completed_rebind: Option<String>,
    workspace_generation: String,
}

pub(super) async fn schedule(
    pool: &SqlitePool,
    database_path: &Path,
    scan_updates: &broadcast::Sender<ScanUpdate>,
    target: ScanTarget,
    retry_of: Option<String>,
) -> Result<ScanReport> {
    let operation = Operation {
        pool: pool.clone(),
        database_path: database_path.into(),
        scan_updates: scan_updates.clone(),
    };
    // Keep ownership if a native caller stops waiting for its response.
    tokio::spawn(async move { operation.scan_location(target, retry_of).await }).await?
}

struct ScanRun {
    id: String,
    root_path: String,
    root_to_rebind: Option<String>,
    root_to_refresh: Option<String>,
    started_at: String,
    selected_root: Option<io::Result<ScanRoot>>,
}

pub(crate) async fn registered_desktop_path<'connection>(
    read: impl SqliteExecutor<'connection>,
    root_id: &str,
) -> Result<String> {
    sqlx::query_scalar!(
        "SELECT locator FROM library_roots WHERE id = ? AND storage_kind = 'desktop_directory'",
        root_id
    )
    .fetch_optional(read)
    .await?
    .ok_or_else(|| Error::RootNotFound(root_id.into()))
}

pub(crate) struct DesktopRootBinding {
    pub(crate) locator: String,
    pub(crate) windows_ntfs_identity: Option<Vec<u8>>,
    pub(crate) rebind_sequence: Option<i64>,
    pub(crate) replacement_generation: i64,
}

/// Read the directory identity, path, completed rebind and workspace generation together.
pub(crate) async fn desktop_root_binding(
    pool: &SqlitePool,
    root_id: &str,
) -> Result<DesktopRootBinding> {
    sqlx::query_as!(
        DesktopRootBinding,
        r#"SELECT locator, windows_ntfs_identity, (
             SELECT sequence FROM scan_jobs
             WHERE rebind_root_id = library_roots.id AND state = 'completed'
             ORDER BY sequence DESC LIMIT 1
         ) AS "rebind_sequence?: i64", p.replacement_generation
         FROM library_roots
         CROSS JOIN inventory_publication p
         WHERE library_roots.id = ? AND storage_kind = 'desktop_directory' AND p.id = 1"#,
        root_id
    )
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| Error::RootNotFound(root_id.into()))
}

pub(crate) async fn root_rebind_review(
    pool: &SqlitePool,
    root_id: &str,
) -> Result<RootRebindReview> {
    let binding = desktop_root_binding(pool, root_id).await?;
    Ok(RootRebindReview {
        root_id: root_id.into(),
        path: binding.locator,
        completed_rebind: binding.rebind_sequence.map(|sequence| sequence.to_string()),
        workspace_generation: binding.replacement_generation.to_string(),
    })
}

impl Operation {
    async fn scan_location(
        &self,
        target: ScanTarget,
        retry_of: Option<String>,
    ) -> Result<ScanReport> {
        let _lock = try_claim_scan(&self.database_path)?.ok_or(Error::ScanInProgress)?;
        let (requested, root_to_rebind, root_to_refresh, watch_anchor) = match target {
            ScanTarget::Path(path) => (path, None, None, None),
            ScanTarget::Rebind {
                root_id,
                reviewed,
                replacement,
            } => {
                if let Some(reviewed) = reviewed
                    && root_rebind_review(&self.pool, &root_id).await? != reviewed
                {
                    return Err(Error::RootBindingChanged);
                }
                (replacement, Some(root_id), None, None)
            }
            ScanTarget::Refresh {
                root_id,
                reviewed_path,
            } => {
                let stored = registered_desktop_path(&self.pool, &root_id).await?;
                if reviewed_path.is_some_and(|path| path != stored) {
                    return Err(Error::RootBindingChanged);
                }
                (PathBuf::from(stored), None, Some(root_id), None)
            }
            ScanTarget::Watch(watch) => {
                watch.require_current_binding(&self.pool).await?;
                (watch.path, None, Some(watch.root_id), Some(watch.anchor))
            }
        };
        if let (Some(root_id), Some(prior)) = (
            root_to_rebind.as_deref().or(root_to_refresh.as_deref()),
            retry_of.as_deref(),
        ) && jobs::has_later_rebind(&self.pool, root_id, prior).await?
        {
            return Err(Error::RootBindingChanged);
        }
        let root = fs::canonicalize(&requested).map_err(|source| Error::ScanSource {
            path: requested.clone(),
            source,
        })?;
        if root != requested {
            if root_to_refresh.is_some() {
                return Err(Error::RootBindingChanged);
            }
            if retry_of.is_some() {
                return Err(Error::Io {
                    path: requested,
                    source: std::io::Error::other(
                        "The saved scan path now points to another location",
                    ),
                });
            }
        }
        if !root.is_dir() {
            return Err(Error::InvalidRoot(root));
        }
        let root_path = root
            .to_str()
            .ok_or_else(|| Error::UnsupportedPath(root.clone()))?
            .to_owned();
        let saved_ntfs_key = if cfg!(windows) && root_to_rebind.is_none() {
            sqlx::query_scalar!(
                "SELECT windows_ntfs_identity FROM library_roots WHERE locator = ? AND storage_kind = 'desktop_directory'",
                root_path,
            )
            .fetch_optional(&self.pool)
            .await?
            .flatten()
        } else {
            None
        };
        let retry_ntfs_key = match retry_of.as_deref() {
            Some(prior) if cfg!(windows) => jobs::target_ntfs_identity(&self.pool, prior).await?,
            _ => None,
        };
        let require_open_root = root_to_rebind.is_some()
            || root_to_refresh.is_some()
            || saved_ntfs_key.is_some()
            || retry_ntfs_key.is_some();
        // Keep the first open result so an ordinary unreadable root still
        // records its diagnostic without reopening the path.
        let selected_root = match (cfg!(windows) || require_open_root)
            .then(|| scanner::open_root_directory(&root))
        {
            Some(Err(error)) if root_to_rebind.is_some() => {
                return Err(Error::RebindIncomplete {
                    path: root,
                    issue: error.to_string(),
                });
            }
            Some(Err(source)) if require_open_root => {
                return Err(Error::ScanSource { path: root, source });
            }
            result => result,
        };
        let opened_root = selected_root.as_ref().and_then(|root| root.as_ref().ok());
        let selected_ntfs_key = opened_root.and_then(ScanRoot::ntfs_key);
        if [saved_ntfs_key.as_deref(), retry_ntfs_key.as_deref()]
            .into_iter()
            .flatten()
            .any(|expected| selected_ntfs_key != Some(expected))
        {
            return Err(Error::RootBindingChanged);
        }
        if root_to_refresh.is_some() {
            verify_saved_root_path(&root)?;
        }
        if let Some(anchor) = watch_anchor
            && !opened_root.is_some_and(|selected| selected.matches_watch(&anchor))
        {
            return Err(Error::RootBindingChanged);
        }
        jobs::recover(&self.pool).await?;
        let started_at = jobs::now();
        let id = jobs::start(
            &self.pool,
            &root_path,
            root_to_rebind.as_deref(),
            selected_ntfs_key,
            root_to_refresh.as_deref(),
            retry_of.as_deref(),
            &started_at,
        )
        .await?;
        let run = Arc::new(ScanRun {
            id,
            root_path,
            root_to_rebind,
            root_to_refresh,
            started_at,
            selected_root,
        });
        let progress = Arc::new(ScanProgress::default());
        self.announce_scan(&run, ScanJobState::Running, 0);
        let result = self.collect(&run, &progress).await;
        let result = match result {
            Ok(collected) => self.publish(&run, collected).await,
            Err(error) => Err(error),
        };
        let examined = progress.examined();
        match result {
            Err(original) => {
                match jobs::fail(&self.pool, &run.id, &original).await {
                    Ok(Some((state, checkpoint))) => {
                        self.announce_scan(&run, state, checkpoint);
                        if state == ScanJobState::Cancelled {
                            return Err(Error::ScanCancelled(run.id.clone()));
                        }
                    }
                    Ok(None) => (),
                    Err(recording) => {
                        return Err(Error::ScanFailureRecording {
                            original: Box::new(original),
                            recording: Box::new(recording),
                        });
                    }
                }
                Err(original)
            }
            Ok(report) => {
                self.announce_scan(&run, ScanJobState::Completed, examined);
                Ok(report)
            }
        }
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
    ) -> Result<CollectedScan> {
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
                |result| {
                    let item = staging::Observation {
                        result,
                        examined: scanner_progress.examined(),
                    };
                    sender.blocking_send(item).map_err(|_| {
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
        collected?.map_err(|failure| match failure {
            CollectionFailure::Source(source) => scan_source_error(run, source),
            CollectionFailure::Traverse(source) if run.root_to_rebind.is_some() => {
                scan_source_error(run, source)
            }
            CollectionFailure::Traverse(source) => Error::Io {
                path: PathBuf::from(&run.root_path),
                source,
            },
        })
    }

    async fn stage_observations(
        &self,
        run: &ScanRun,
        progress: &ScanProgress,
        receiver: &mut mpsc::Receiver<staging::Observation>,
    ) -> Result<()> {
        let mut observations = Vec::with_capacity(staging::BATCH_SIZE);
        let mut checkpoint_at = Instant::now() + PROGRESS_INTERVAL;
        let mut committed = 0;
        let mut last_reported = 0;
        let mut cancelled = false;
        loop {
            let until_full = staging::BATCH_SIZE - observations.len();
            let received = tokio::time::timeout_at(
                checkpoint_at,
                receiver.recv_many(&mut observations, until_full),
            )
            .await;
            let closed = matches!(received, Ok(0));
            let checkpoint_due = Instant::now() >= checkpoint_at;
            if (closed || checkpoint_due || observations.len() == staging::BATCH_SIZE)
                && !observations.is_empty()
            {
                let checkpoint = staging::write(&self.pool, &run.id, &observations).await?;
                committed = checkpoint.files_examined;
                if checkpoint.cancel_requested != 0 {
                    cancelled = true;
                    progress.cancel();
                }
                observations.clear();
            }
            if closed {
                return if cancelled {
                    Err(Error::ScanCancelled(run.id.clone()))
                } else {
                    Ok(())
                };
            }
            if checkpoint_due {
                if jobs::poll_cancel_requested(&self.pool, &run.id).await? {
                    cancelled = true;
                    progress.cancel();
                }
                if committed != last_reported {
                    self.announce_scan(run, ScanJobState::Running, committed);
                    last_reported = committed;
                }
                checkpoint_at = Instant::now() + PROGRESS_INTERVAL;
            }
        }
    }

    async fn publish(&self, run: &ScanRun, collected: CollectedScan) -> Result<ScanReport> {
        let mut transaction = self.pool.begin().await?;
        jobs::begin_publication(&mut transaction, &run.id).await?;
        let issue_count =
            sqlx::query_scalar!("SELECT count(*) FROM scan_issues WHERE job_id = ?", run.id,)
                .fetch_one(&mut *transaction)
                .await? as u64;
        if run.root_to_rebind.is_some() && issue_count > 0 {
            let issue = sqlx::query!(
                "SELECT path, message FROM scan_issues WHERE job_id = ? ORDER BY sequence LIMIT 1",
                run.id,
            )
            .fetch_one(&mut *transaction)
            .await?;
            return Err(Error::RebindIncomplete {
                path: PathBuf::from(&run.root_path),
                issue: format!("{} ({})", crate::display_path(&issue.path), issue.message),
            });
        }
        let root_id = match (&run.root_to_rebind, &run.root_to_refresh) {
            (Some(root_id), _) => {
                bind_existing_root(&mut transaction, root_id, &run.root_path).await?
            }
            (None, Some(root_id)) => root_id.clone(),
            (None, None) => {
                sqlx::query_scalar!(
                    r#"INSERT INTO library_roots (id, locator, added_at)
                   VALUES (lower(hex(randomblob(16))), ?, ?)
                   ON CONFLICT(locator) DO UPDATE SET locator = excluded.locator
                   WHERE storage_kind = 'desktop_directory'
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
            job_id: run.id.clone(),
            root_id: root_id.clone(),
            root_path: run.root_path.clone(),
            started_at: run.started_at.clone(),
            completed_at: completed_at.clone(),
            files_scanned: counts.scanned as u64,
            files_added: counts.added as u64,
            files_updated: counts.updated as u64,
            files_unchanged: counts.unchanged as u64,
            files_missing: 0,
            symlinks_skipped: collected.diagnostics.symlinks_skipped,
            issue_count,
            complete: issue_count == 0,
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
        let selected = run
            .selected_root
            .as_ref()
            .and_then(|root| root.as_ref().ok())
            .or(collected.opened_root.as_ref());
        let ntfs_key = selected.and_then(ScanRoot::ntfs_key);
        let rebound = run.root_to_rebind.is_some();
        sqlx::query!(
            "UPDATE library_roots SET last_scanned_at = ?,
             windows_ntfs_identity = coalesce(?2, iif(?3, NULL, windows_ntfs_identity))
             WHERE id = ?4",
            completed_at,
            ntfs_key,
            rebound,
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
        scanner::verify_root(Path::new(&report.root_path), selected)
            .map_err(|error| scan_source_error(run, error))?;
        if run.root_to_refresh.is_some() {
            verify_saved_root_path(Path::new(&report.root_path))?;
        }
        crate::inventory::advance_revision(&mut transaction).await?;
        transaction.commit().await?;
        Ok(report)
    }
}

fn scan_source_error(run: &ScanRun, source: io::Error) -> Error {
    let path = PathBuf::from(&run.root_path);
    if run.root_to_rebind.is_some() {
        Error::RebindIncomplete {
            path,
            issue: source.to_string(),
        }
    } else {
        Error::ScanSource { path, source }
    }
}

async fn bind_existing_root(
    connection: &mut SqliteConnection,
    root_id: &str,
    path: &str,
) -> Result<String> {
    let bound_id = sqlx::query_scalar!(
        r#"UPDATE library_roots SET locator = ?
           WHERE id = ? AND storage_kind = 'desktop_directory' AND NOT EXISTS (
               SELECT 1 FROM library_roots WHERE locator = ? AND id <> ?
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
    let existing = sqlx::query_scalar!(
        "SELECT id FROM library_roots WHERE id = ? AND storage_kind = 'desktop_directory'",
        root_id
    )
    .fetch_optional(connection)
    .await?;
    match existing {
        Some(_) => Err(Error::RootPathInUse(path.into())),
        None => Err(Error::RootNotFound(root_id.into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ErrorCode, Library, ScanIssue, ScanIssueCode, ScanIssuePageRequest, inventory,
        scanner::ScanObservation, schema::MIGRATIONS,
    };
    use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};

    #[cfg(unix)]
    #[tokio::test]
    async fn a_replaced_root_rolls_back_publication_after_collection() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("files");
        fs::create_dir(&root).unwrap();
        let file = root.join("source.bin");
        fs::write(&file, b"published").unwrap();
        let library = Library::open(temp.path().join("library.sqlite3"))
            .await
            .unwrap();
        let first = library.scan(&root).await.unwrap();
        let before = serde_json::to_value(library.snapshot().await.unwrap()).unwrap();
        fs::write(&file, b"pending observation").unwrap();
        let operation = Operation {
            pool: SqlitePoolOptions::new()
                .connect_with(
                    SqliteConnectOptions::new()
                        .filename(library.database_path())
                        .foreign_keys(true),
                )
                .await
                .unwrap(),
            database_path: library.database_path().into(),
            scan_updates: broadcast::Sender::new(1),
        };
        let _ownership = try_claim_scan(library.database_path()).unwrap().unwrap();
        let started_at = jobs::now();
        let id = jobs::start(
            &operation.pool,
            &first.root_path,
            None,
            None,
            None,
            None,
            &started_at,
        )
        .await
        .unwrap();
        let run = Arc::new(ScanRun {
            id,
            root_path: first.root_path,
            root_to_rebind: None,
            root_to_refresh: None,
            started_at,
            selected_root: None,
        });
        let progress = Arc::new(ScanProgress::default());
        let collected = operation.collect(&run, &progress).await.unwrap();
        assert_eq!(progress.examined(), 1);
        fs::rename(&root, temp.path().join("original")).unwrap();
        fs::create_dir(&root).unwrap();
        assert!(matches!(
            operation.publish(&run, collected).await,
            Err(Error::ScanSource { .. })
        ));
        assert_eq!(
            serde_json::to_value(library.snapshot().await.unwrap()).unwrap(),
            before
        );
    }

    #[tokio::test]
    async fn cancellation_keeps_diagnostics_already_in_the_bounded_queue() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("files");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("source.bin"), b"preserved").unwrap();
        let library = Library::open(temp.path().join("library.sqlite3"))
            .await
            .unwrap();
        let first = library.scan(&root).await.unwrap();
        let before = serde_json::to_value(library.snapshot().await.unwrap()).unwrap();
        let operation = Operation {
            pool: SqlitePoolOptions::new()
                .connect_with(
                    SqliteConnectOptions::new()
                        .filename(library.database_path())
                        .foreign_keys(true),
                )
                .await
                .unwrap(),
            database_path: library.database_path().into(),
            scan_updates: broadcast::Sender::new(16),
        };
        let _ownership = try_claim_scan(library.database_path()).unwrap().unwrap();
        let started_at = jobs::now();
        let id = jobs::start(
            &operation.pool,
            &first.root_path,
            None,
            None,
            None,
            None,
            &started_at,
        )
        .await
        .unwrap();
        let run = ScanRun {
            id: id.clone(),
            root_path: first.root_path,
            root_to_rebind: None,
            root_to_refresh: None,
            started_at,
            selected_root: None,
        };
        let progress = ScanProgress::default();
        let (sender, mut receiver) = mpsc::channel(staging::BATCH_SIZE);
        for index in 0..staging::BATCH_SIZE {
            sender
                .send(staging::Observation {
                    result: ScanObservation::Issue(ScanIssue {
                        path: format!("observed-{index}"),
                        code: ScanIssueCode::EntryUnreadable,
                        message: "fixture observation before cancellation".into(),
                    }),
                    examined: 0,
                })
                .await
                .unwrap();
        }
        drop(sender);
        jobs::request_cancel(&operation.pool, &id).await.unwrap();
        let error = operation
            .stage_observations(&run, &progress, &mut receiver)
            .await
            .unwrap_err();
        assert_eq!(error.code(), ErrorCode::ScanCancelled);
        assert_eq!(
            jobs::fail(&operation.pool, &id, &error).await.unwrap(),
            Some((ScanJobState::Cancelled, 0))
        );
        let detail = library
            .scan_issues(ScanIssuePageRequest {
                job_id: id,
                page_size: 200,
                cursor: None,
            })
            .await
            .unwrap();
        assert_eq!(detail.issues.len(), staging::BATCH_SIZE);
        assert_eq!(detail.issues[0].path, "observed-0");
        assert!(detail.next_cursor.is_none());
        assert_eq!(
            serde_json::to_value(library.snapshot().await.unwrap()).unwrap(),
            before
        );
        assert_eq!(fs::read(root.join("source.bin")).unwrap(), b"preserved");
    }

    #[tokio::test]
    async fn staged_work_stays_out_of_backups_and_cancelled_publications() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("library.sqlite3");
        let library = Library::open(&path).await.unwrap();
        let reader = Library::open(&path).await.unwrap();
        let operation = Operation {
            pool: SqlitePoolOptions::new()
                .connect_with(
                    SqliteConnectOptions::new()
                        .filename(&path)
                        .foreign_keys(true),
                )
                .await
                .unwrap(),
            database_path: library.database_path().into(),
            scan_updates: broadcast::Sender::new(16),
        };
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
        let id = jobs::start(
            &operation.pool,
            &root_path,
            None,
            None,
            None,
            None,
            &started_at,
        )
        .await
        .unwrap();
        assert_eq!(
            reader.scan_activity().await.unwrap().latest.unwrap().state,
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
            root_to_refresh: None,
            started_at,
            selected_root: None,
        });
        let collected = operation.collect(&run, &progress).await.unwrap();
        let staged_count = || {
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM scan_staged_files")
                .fetch_one(&operation.pool)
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
        let copied_jobs = jobs::page(
            &copied,
            &crate::ScanJobPageRequest {
                page_size: 2,
                cursor: None,
            },
        )
        .await
        .unwrap()
        .jobs;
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
            reader.scan_activity().await.unwrap().latest.unwrap().state,
            ScanJobState::Running
        );
        assert!(reader.cancel_scan(&run.id).await.unwrap().cancel_requested);
        assert_eq!(
            operation.publish(&run, collected).await.unwrap_err().code(),
            ErrorCode::ScanCancelled
        );
        drop(ownership);

        let cancelled = reader.scan_activity().await.unwrap().latest.unwrap();
        assert_eq!(cancelled.state, ScanJobState::Cancelled);
        assert_eq!(cancelled.error_code, Some(ErrorCode::ScanCancelled));
        assert_eq!(staged_count().await.unwrap(), 0);
        assert_eq!(
            serde_json::to_value(reader.snapshot().await.unwrap()).unwrap(),
            before
        );

        let report = reader.retry_scan(&cancelled.id).await.unwrap();
        assert_eq!(report.files_updated, 1);
        let completed = reader.scan_activity().await.unwrap().latest.unwrap();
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

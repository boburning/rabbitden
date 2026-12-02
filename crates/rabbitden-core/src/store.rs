use crate::{
    Availability, Compatibility, Error, LibraryEntry, LibraryRoot, LibrarySnapshot, Result,
    ScanReport, scanner,
};
use jiff::Timestamp;
use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions},
};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tokio::sync::Mutex;

/// One local inventory. Clone it to share a pool and a scan lock across adapters.
#[derive(Clone)]
pub struct Library {
    pool: SqlitePool,
    database_path: PathBuf,
    scan_lock: Arc<Mutex<()>>,
}

impl Library {
    pub async fn open(path: impl AsRef<Path>) -> Result<Self> {
        let requested = path.as_ref();
        let absolute = if requested.is_absolute() {
            requested.to_path_buf()
        } else {
            std::env::current_dir()
                .map_err(|source| Error::Io {
                    path: requested.into(),
                    source,
                })?
                .join(requested)
        };
        if let Some(parent) = absolute.parent() {
            fs::create_dir_all(parent).map_err(|source| Error::Io {
                path: parent.into(),
                source,
            })?;
        }
        let options = SqliteConnectOptions::new()
            .filename(&absolute)
            .create_if_missing(true)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal)
            .busy_timeout(Duration::from_secs(30));
        let pool = SqlitePoolOptions::new()
            .max_connections(4)
            .connect_with(options)
            .await?;
        sqlx::migrate!().run(&pool).await?;
        let database_path = fs::canonicalize(&absolute).map_err(|source| Error::Io {
            path: absolute,
            source,
        })?;
        Ok(Self {
            pool,
            database_path,
            scan_lock: Arc::new(Mutex::new(())),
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
        let _guard = self.scan_lock.lock().await;
        let requested = root.as_ref();
        let root = fs::canonicalize(requested).map_err(|source| Error::Io {
            path: requested.into(),
            source,
        })?;
        if !root.is_dir() {
            return Err(Error::InvalidRoot(root));
        }
        let root_path = root
            .to_str()
            .ok_or_else(|| Error::UnsupportedPath(root.clone()))?
            .to_owned();
        let root_id = scanner::identity(&root_path);
        let started_at = now();

        // Acquire SQLite's writer lock before reading the filesystem. This also
        // serializes scans started by a second CLI/native process using this DB.
        // WAL keeps other readers on the last committed snapshot during scanning.
        let mut transaction = self.pool.begin().await?;
        sqlx::query!(
            "INSERT INTO library_roots (id, path, added_at) VALUES (?, ?, ?) ON CONFLICT(id) DO NOTHING",
            root_id,
            root_path,
            started_at,
        )
        .execute(&mut *transaction)
        .await?;
        let scan_id = sqlx::query!(
            "INSERT INTO scan_history (root_id, completed_at, report_json) VALUES (?, ?, '{}')",
            root_id,
            started_at,
        )
        .execute(&mut *transaction)
        .await?
        .last_insert_rowid()
        .to_string();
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
        let database = self.database_path.clone();
        let collected =
            tokio::task::spawn_blocking(move || scanner::collect(&root, &database)).await?;
        let completed_at = now();
        let mut report = ScanReport {
            root_id: root_id.clone(),
            root_path,
            started_at,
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
            let id = scanner::identity(&format!("{root_id}\0{}", file.relative_path));
            let size_bytes = file.size_bytes as i64;
            sqlx::query!(
                "INSERT INTO library_entries (id, root_id, path, relative_path, file_name, extension, size_bytes, sha256, compatibility, availability, first_seen_at, scanned_at, seen_in_scan) VALUES (?, ?, ?, ?, ?, ?, ?, ?, 'not_checked', 'present', ?, ?, ?) ON CONFLICT(root_id, relative_path) DO UPDATE SET path = excluded.path, file_name = excluded.file_name, extension = excluded.extension, size_bytes = excluded.size_bytes, sha256 = excluded.sha256, compatibility = 'not_checked', availability = 'present', scanned_at = excluded.scanned_at, seen_in_scan = excluded.seen_in_scan",
                id,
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
            scan_id,
        )
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok(report)
    }
}

fn now() -> String {
    format!("{:.9}", Timestamp::now())
}

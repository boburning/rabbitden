use super::{MAX_ICON_BYTES, http::Policy};
use crate::{
    Error, Result,
    channel::reject_link,
    paths::{open_no_follow, try_claim_file, with_suffix, workspace_files},
};
use sha2::{Digest, Sha256};
use sqlx::{Connection, FromRow, SqliteConnection, sqlite::SqliteConnectOptions};
use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    time::Duration,
};

const CACHE_FILE: &str = "ra-game-icons-v1.sqlite3";
const APPLICATION_ID: u32 = 0x5244_4931;
// The live data budget includes an allowance for a row's metadata and index
// overhead even when the row is a small image or a negative entry.
const LIVE_BYTES: i64 = 24 * 1024 * 1024;
const MAX_PAGES: i64 = 64 * 1024 * 1024 / 4096;

fn check_file(path: &Path) -> Result<()> {
    reject_link(path)?;
    let metadata = match fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(source) if source.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(source) => {
            return Err(Error::Io {
                path: path.into(),
                source,
            });
        }
    };
    #[cfg(unix)]
    let single_link = {
        use std::os::unix::fs::MetadataExt;
        metadata.nlink() == 1
    };
    #[cfg(not(unix))]
    let single_link = true;
    if !metadata.is_file() || !single_link {
        return Err(Error::InvalidStoredValue(
            "The game icon cache requires a regular private file".into(),
        ));
    }
    Ok(())
}

#[derive(FromRow)]
pub(super) struct Record {
    pub png: Option<Vec<u8>>,
    pub sha256: Option<String>,
    pub max_age: Option<i64>,
    pub source_expires: Option<i64>,
    pub expires: i64,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
}

impl Record {
    pub(super) fn verified(&self) -> bool {
        match (&self.png, &self.sha256) {
            (Some(bytes), Some(digest)) => *digest == fingerprint(bytes),
            (None, None) => true,
            _ => false,
        }
    }
}

pub(super) fn fingerprint(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

pub(super) struct Cache {
    connection: SqliteConnection,
    lock_path: PathBuf,
}

fn file_error(path: &Path, source: io::Error) -> Error {
    Error::Io {
        path: path.into(),
        source,
    }
}

fn existing_file(path: &Path) -> Result<bool> {
    path.try_exists().map_err(|source| file_error(path, source))
}

fn verify_owned_database(path: &Path) -> Result<()> {
    check_file(path)?;
    let mut file = open_no_follow(path).map_err(|source| file_error(path, source))?;
    let mut header = [0; 72];
    if file.read_exact(&mut header).is_err()
        || &header[..16] != b"SQLite format 3\0"
        || header[68..72] != APPLICATION_ID.to_be_bytes()
    {
        return Err(Error::InvalidStoredValue(
            "The game icon cache path contains an unrecognized file".into(),
        ));
    }
    Ok(())
}

impl Cache {
    pub(super) async fn open(root: &Path, create: bool) -> Result<Option<Self>> {
        if let Some(parent) = root.parent() {
            reject_link(parent)?;
        }
        reject_link(root)?;
        let file = root.join(CACHE_FILE);
        if !existing_file(&file)? {
            if !create {
                return Ok(None);
            }
            fs::create_dir_all(root).map_err(|source| file_error(root, source))?;
            reject_link(root)?;
            Self::publish_new(root, &file).await?;
        }

        // SQLite may process or remove a journal on its first access. Verify
        // ownership from the file header before passing the path to SQLite.
        verify_owned_database(&file)?;
        for sidecar in &workspace_files(&file)[1..4] {
            check_file(sidecar)?;
        }
        let mut connection = Self::connect(&file).await?;
        let page_size: i64 = sqlx::query_scalar("PRAGMA page_size")
            .fetch_one(&mut connection)
            .await?;
        if page_size != 4096 {
            return Err(Error::InvalidStoredValue(
                "Unexpected game icon cache page size".into(),
            ));
        }
        let limit: i64 = sqlx::query_scalar("PRAGMA max_page_count = 16384")
            .fetch_one(&mut connection)
            .await?;
        if limit > MAX_PAGES {
            return Err(Error::InvalidStoredValue(
                "The game icon cache exceeds its disk limit".into(),
            ));
        }
        Ok(Some(Self {
            connection,
            lock_path: with_suffix(&file, "-refresh-lock"),
        }))
    }

    async fn connect(path: &Path) -> Result<SqliteConnection> {
        Ok(SqliteConnection::connect_with(
            &SqliteConnectOptions::new()
                .filename(path)
                .busy_timeout(Duration::from_secs(3))
                .pragma("trusted_schema", "OFF"),
        )
        .await?)
    }

    async fn publish_new(root: &Path, file: &Path) -> Result<()> {
        if !Self::clear_for_creation(file)? {
            return Ok(());
        }
        let temporary = tempfile::Builder::new()
            .prefix(".raden-icon-cache-")
            .tempfile_in(root)
            .map_err(|source| file_error(root, source))?;
        let mut connection = Self::connect(temporary.path()).await?;
        let mut write = connection.begin().await?;
        sqlx::query(
            "CREATE TABLE images (
                path TEXT PRIMARY KEY NOT NULL,
                png BLOB,
                sha256 TEXT,
                max_age INTEGER,
                source_expires INTEGER,
                expires INTEGER NOT NULL,
                etag TEXT,
                last_modified TEXT,
                used_at INTEGER NOT NULL,
                CHECK ((png IS NULL) = (sha256 IS NULL))
            ) STRICT, WITHOUT ROWID",
        )
        .execute(&mut *write)
        .await?;
        sqlx::query(
            "CREATE TABLE rate_limit (
                id INTEGER PRIMARY KEY CHECK(id = 1),
                retry_at INTEGER NOT NULL
            ) STRICT",
        )
        .execute(&mut *write)
        .await?;
        sqlx::query("PRAGMA application_id = 0x52444931")
            .execute(&mut *write)
            .await?;
        write.commit().await?;
        connection.close().await?;
        reject_link(root)?;
        if !Self::clear_for_creation(file)? {
            return Ok(());
        }
        match temporary.persist_noclobber(file) {
            Ok(_) => Ok(()),
            Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => Ok(()),
            Err(error) => Err(file_error(file, error.error)),
        }
    }

    fn clear_for_creation(file: &Path) -> Result<bool> {
        if existing_file(file)? {
            return Ok(false);
        }
        for sidecar in &workspace_files(file)[1..4] {
            match fs::symlink_metadata(sidecar) {
                Err(source) if source.kind() == io::ErrorKind::NotFound => continue,
                Err(source) => return Err(file_error(sidecar, source)),
                Ok(_) if existing_file(file)? => return Ok(false),
                Ok(_) => {
                    return Err(Error::InvalidStoredValue(
                        "A file already occupies the game icon cache journal path".into(),
                    ));
                }
            }
        }
        Ok(true)
    }

    pub(super) fn try_refresh(&self) -> Result<Option<File>> {
        check_file(&self.lock_path)?;
        try_claim_file(&self.lock_path)
    }

    pub(super) async fn record(&mut self, path: &str, now: i64) -> Result<Option<Record>> {
        let record = sqlx::query_as(
            "SELECT CASE WHEN length(png) BETWEEN 1 AND ? THEN png END AS png,
                    sha256, max_age, source_expires, expires, etag, last_modified
             FROM images WHERE path = ?",
        )
        .bind(MAX_ICON_BYTES as i64)
        .bind(path)
        .fetch_optional(&mut self.connection)
        .await?;
        if record.is_some() {
            sqlx::query(
                "UPDATE images SET used_at = max(used_at, ?) WHERE path = ? AND used_at < ?",
            )
            .bind(now)
            .bind(path)
            .bind(now)
            .execute(&mut self.connection)
            .await?;
        }
        Ok(record)
    }

    pub(super) async fn retry_at(&mut self) -> Result<Option<i64>> {
        Ok(
            sqlx::query_scalar("SELECT retry_at FROM rate_limit WHERE id = 1")
                .fetch_optional(&mut self.connection)
                .await?,
        )
    }

    pub(super) async fn limit(&mut self, retry_at: i64) -> Result<()> {
        sqlx::query(
            "INSERT INTO rate_limit(id, retry_at) VALUES (1, ?)
             ON CONFLICT(id) DO UPDATE SET retry_at = max(rate_limit.retry_at, excluded.retry_at)",
        )
        .bind(retry_at)
        .execute(&mut self.connection)
        .await?;
        Ok(())
    }

    pub(super) async fn replace(
        &mut self,
        path: &str,
        used_at: i64,
        png: Option<&[u8]>,
        sha256: Option<&str>,
        policy: &Policy,
    ) -> Result<()> {
        let mut write = self.connection.begin_with("BEGIN IMMEDIATE").await?;
        sqlx::query("DELETE FROM images WHERE path = ?")
            .bind(path)
            .execute(&mut *write)
            .await?;
        if policy.store {
            sqlx::query(
                "INSERT INTO images(path, png, sha256, max_age, source_expires, expires, etag, last_modified, used_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(path)
            .bind(png)
            .bind(sha256)
            .bind(policy.max_age)
            .bind(policy.source_expires)
            .bind(policy.expires)
            .bind(&policy.etag)
            .bind(&policy.last_modified)
            .bind(used_at)
            .execute(&mut *write)
            .await?;
            sqlx::query(
                "DELETE FROM images WHERE path IN (
                     SELECT path FROM (
                         SELECT path, sum(coalesce(length(png), 0) + 512) OVER (
                             ORDER BY (path = ?) DESC, used_at DESC, path
                         ) AS used_bytes FROM images
                     ) WHERE used_bytes > ?
                 )",
            )
            .bind(path)
            .bind(LIVE_BYTES)
            .execute(&mut *write)
            .await?;
        }
        write.commit().await?;
        Ok(())
    }
}

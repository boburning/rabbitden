use super::{MAX_ICON_BYTES, http::Policy};
use crate::{
    Error, Result, channel::reject_link, paths::workspace_files, store::resolve_database_path,
};
use sha2::{Digest, Sha256};
use sqlx::{Connection, FromRow, SqliteConnection, sqlite::SqliteConnectOptions};
use std::{fs, io, path::Path, time::Duration};

const CACHE_FILE: &str = "ra-game-icons-v1.sqlite3";
const APPLICATION_ID: i64 = 0x5244_4931;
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
    pub lifetime: i64,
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

pub(super) struct Cache(SqliteConnection);

impl Cache {
    pub(super) async fn open(root: &Path, create: bool) -> Result<Option<Self>> {
        if let Some(parent) = root.parent() {
            reject_link(parent)?;
        }
        reject_link(root)?;
        let file = root.join(CACHE_FILE);
        for path in &workspace_files(&file)[..4] {
            check_file(path)?;
        }
        if !create
            && !file.try_exists().map_err(|source| Error::Io {
                path: file.clone(),
                source,
            })?
        {
            return Ok(None);
        }
        let database = resolve_database_path(&file)?;
        reject_link(root)?;
        check_file(&file)?;
        if database.file_name() != file.file_name() {
            return Err(Error::InvalidStoredValue(
                "Unexpected game icon cache path".into(),
            ));
        }
        let mut connection = SqliteConnection::connect_with(
            &SqliteConnectOptions::new()
                .filename(&database)
                .busy_timeout(Duration::from_secs(3))
                .pragma("trusted_schema", "OFF"),
        )
        .await?;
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

        let id: i64 = sqlx::query_scalar("PRAGMA application_id")
            .fetch_one(&mut connection)
            .await?;
        if id != APPLICATION_ID {
            if !create || id != 0 {
                return Err(Error::InvalidStoredValue(
                    "Unexpected game icon cache identifier".into(),
                ));
            }
            Self::initialize(&mut connection).await?;
        }
        Ok(Some(Self(connection)))
    }

    async fn initialize(connection: &mut SqliteConnection) -> Result<()> {
        let mut write = connection.begin_with("BEGIN IMMEDIATE").await?;
        let id: i64 = sqlx::query_scalar("PRAGMA application_id")
            .fetch_one(&mut *write)
            .await?;
        if id == 0 {
            let empty: bool = sqlx::query_scalar("SELECT NOT EXISTS (SELECT 1 FROM sqlite_schema)")
                .fetch_one(&mut *write)
                .await?;
            if !empty {
                return Err(Error::InvalidStoredValue(
                    "The game icon cache path contains another database".into(),
                ));
            }
            sqlx::query(
                "CREATE TABLE images (
                    path TEXT PRIMARY KEY NOT NULL,
                    png BLOB,
                    sha256 TEXT,
                    lifetime INTEGER NOT NULL,
                    expires INTEGER NOT NULL,
                    etag TEXT,
                    last_modified TEXT,
                    checked_at INTEGER NOT NULL,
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
        } else if id != APPLICATION_ID {
            return Err(Error::InvalidStoredValue(
                "Unexpected game icon cache identifier".into(),
            ));
        }
        write.commit().await?;
        Ok(())
    }

    pub(super) async fn record(&mut self, path: &str, now: i64) -> Result<Option<Record>> {
        let record = sqlx::query_as(
            "SELECT CASE WHEN length(png) BETWEEN 1 AND ? THEN png END AS png,
                    sha256, lifetime, expires, etag, last_modified
             FROM images WHERE path = ?",
        )
        .bind(MAX_ICON_BYTES as i64)
        .bind(path)
        .fetch_optional(&mut self.0)
        .await?;
        if record.is_some() {
            sqlx::query(
                "UPDATE images SET used_at = max(used_at, ?) WHERE path = ? AND used_at < ?",
            )
            .bind(now)
            .bind(path)
            .bind(now)
            .execute(&mut self.0)
            .await?;
        }
        Ok(record)
    }

    pub(super) async fn retry_at(&mut self) -> Result<Option<i64>> {
        Ok(
            sqlx::query_scalar("SELECT retry_at FROM rate_limit WHERE id = 1")
                .fetch_optional(&mut self.0)
                .await?,
        )
    }

    pub(super) async fn limit(&mut self, retry_at: i64) -> Result<()> {
        sqlx::query(
            "INSERT INTO rate_limit(id, retry_at) VALUES (1, ?)
             ON CONFLICT(id) DO UPDATE SET retry_at = max(rate_limit.retry_at, excluded.retry_at)",
        )
        .bind(retry_at)
        .execute(&mut self.0)
        .await?;
        Ok(())
    }

    pub(super) async fn replace(
        &mut self,
        path: &str,
        checked_at: i64,
        png: Option<&[u8]>,
        sha256: Option<&str>,
        policy: &Policy,
    ) -> Result<()> {
        let mut write = self.0.begin_with("BEGIN IMMEDIATE").await?;
        // A concurrent process may have completed a later request first.
        sqlx::query("DELETE FROM images WHERE path = ? AND checked_at <= ?")
            .bind(path)
            .bind(checked_at)
            .execute(&mut *write)
            .await?;
        if policy.store {
            sqlx::query(
                "INSERT INTO images(path, png, sha256, lifetime, expires, etag, last_modified, checked_at, used_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT(path) DO NOTHING",
            )
            .bind(path)
            .bind(png)
            .bind(sha256)
            .bind(policy.lifetime)
            .bind(policy.expires)
            .bind(&policy.etag)
            .bind(&policy.last_modified)
            .bind(checked_at)
            .bind(checked_at)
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

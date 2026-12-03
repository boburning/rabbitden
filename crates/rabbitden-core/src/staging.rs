use crate::{Error, Result, scanner::ScannedFile};
use sqlx::{SqliteConnection, SqlitePool};

pub(crate) const BATCH_SIZE: usize = 128;

pub(crate) async fn write(pool: &SqlitePool, job: &str, files: &[ScannedFile]) -> Result<()> {
    let payload = serde_json::to_string(files)?;
    // The JSON array is one bounded, bound parameter. The checked statement
    // stages only for the still-running job and observes cancellation between batches.
    let written = sqlx::query!(
        r#"INSERT INTO scan_staged_files (job_id, relative_path, path, file_name, extension, size_bytes, sha256)
           SELECT ?, value ->> '$.relative_path', value ->> '$.path', value ->> '$.file_name',
                  value ->> '$.extension', value ->> '$.size_bytes', value ->> '$.sha256'
           FROM json_each(?)
           WHERE EXISTS (SELECT 1 FROM scan_jobs WHERE id = ? AND state = 'running' AND cancel_requested = 0)
           ON CONFLICT(job_id, relative_path) DO UPDATE SET
             path = excluded.path, file_name = excluded.file_name, extension = excluded.extension,
             size_bytes = excluded.size_bytes, sha256 = excluded.sha256"#,
        job,
        payload,
        job,
    )
    .execute(pool)
    .await?
    .rows_affected();
    if written == 0 {
        return Err(Error::ScanCancelled(job.into()));
    }
    Ok(())
}

pub(crate) struct Counts {
    pub scanned: i64,
    pub added: i64,
    pub updated: i64,
    pub unchanged: i64,
}

pub(crate) async fn counts(
    connection: &mut SqliteConnection,
    job: &str,
    root: &str,
) -> Result<Counts> {
    Ok(sqlx::query_as!(
        Counts,
        r#"SELECT count(*) AS "scanned!: i64",
                  count(*) FILTER (WHERE old.id IS NULL) AS "added!: i64",
                  count(*) FILTER (WHERE old.id IS NOT NULL AND (old.sha256 <> staged.sha256 OR old.availability <> 'present')) AS "updated!: i64",
                  count(*) FILTER (WHERE old.id IS NOT NULL AND old.sha256 = staged.sha256 AND old.availability = 'present') AS "unchanged!: i64"
           FROM scan_staged_files AS staged
           LEFT JOIN library_entries AS old ON old.root_id = ? AND old.relative_path = staged.relative_path
           WHERE staged.job_id = ?"#,
        root,
        job,
    )
    .fetch_one(connection)
    .await?)
}

pub(crate) async fn publish(
    connection: &mut SqliteConnection,
    job: &str,
    root: &str,
    timestamp: &str,
    scan: &str,
) -> Result<()> {
    sqlx::query!(
        r#"INSERT INTO library_entries (id, root_id, path, relative_path, file_name, extension, size_bytes, sha256,
                                        compatibility, availability, first_seen_at, scanned_at, seen_in_scan)
           SELECT lower(hex(randomblob(16))), ?, path, relative_path, file_name, extension, size_bytes, sha256,
                  'not_checked', 'present', ?, ?, ?
           FROM scan_staged_files WHERE job_id = ?
           ON CONFLICT(root_id, relative_path) DO UPDATE SET
             path = excluded.path, file_name = excluded.file_name, extension = excluded.extension,
             size_bytes = excluded.size_bytes, sha256 = excluded.sha256, compatibility = 'not_checked',
             availability = 'present', scanned_at = excluded.scanned_at, seen_in_scan = excluded.seen_in_scan"#,
        root,
        timestamp,
        timestamp,
        scan,
        job,
    )
    .execute(connection)
    .await?;
    Ok(())
}

pub(crate) async fn clear(connection: &mut SqliteConnection, job: &str) -> Result<()> {
    sqlx::query!("DELETE FROM scan_staged_files WHERE job_id = ?", job)
        .execute(connection)
        .await?;
    Ok(())
}

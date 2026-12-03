use crate::{Error, Result, scanner::ScanObservation};
use sqlx::{SqliteConnection, SqlitePool};

pub(super) const BATCH_SIZE: usize = 128;

pub(super) async fn write(
    pool: &SqlitePool,
    job: &str,
    observations: &[ScanObservation],
) -> Result<bool> {
    let payload = serde_json::to_string(observations)?;
    let mut transaction = pool.begin().await?;
    // Acquire the writer before reading cancellation. Persist already-observed
    // issues even after a cancel request; the owner drains its bounded queue.
    let cancelled = sqlx::query_scalar!(
        "UPDATE scan_jobs SET updated_at = updated_at WHERE id = ? AND state = 'running' RETURNING cancel_requested",
        job,
    )
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or_else(|| Error::ScanCancelled(job.into()))?;
    // Each JSON parameter contains at most BATCH_SIZE observations. File staging
    // and diagnostic evidence commit together without changing visible inventory.
    sqlx::query!(
        r#"INSERT INTO scan_staged_files (job_id, relative_path, path, file_name, extension, size_bytes, sha256)
           SELECT ?, value ->> '$.value.relative_path', value ->> '$.value.path', value ->> '$.value.file_name',
                  value ->> '$.value.extension', value ->> '$.value.size_bytes', value ->> '$.value.sha256'
           FROM json_each(?) WHERE value ->> '$.kind' = 'file'
           ON CONFLICT(job_id, relative_path) DO UPDATE SET
             path = excluded.path, file_name = excluded.file_name, extension = excluded.extension,
             size_bytes = excluded.size_bytes, sha256 = excluded.sha256"#,
        job,
        payload,
    )
    .execute(&mut *transaction)
    .await?;
    sqlx::query!(
        r#"INSERT INTO scan_issues (job_id, path, code, message)
           SELECT ?, value ->> '$.value.path', value ->> '$.value.code', value ->> '$.value.message'
           FROM json_each(?) WHERE value ->> '$.kind' = 'issue'
           ORDER BY CAST(key AS INTEGER)"#,
        job,
        payload,
    )
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(cancelled != 0)
}

pub(super) struct Counts {
    pub scanned: i64,
    pub added: i64,
    pub updated: i64,
    pub unchanged: i64,
}

pub(super) async fn counts(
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

pub(super) async fn publish(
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

pub(super) async fn clear(connection: &mut SqliteConnection, job: &str) -> Result<()> {
    sqlx::query!("DELETE FROM scan_staged_files WHERE job_id = ?", job)
        .execute(connection)
        .await?;
    Ok(())
}

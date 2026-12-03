use crate::{Error, Result, ScanJob, ScanJobState};
use jiff::Timestamp;
use sqlx::{SqliteConnection, SqlitePool};
pub(crate) async fn recover(pool: &SqlitePool) -> Result<()> {
    // The caller owns the workspace lock, so any running job lost its worker.
    let mut transaction = pool.begin().await?;
    let at = now();
    sqlx::query!(
        "UPDATE scan_jobs SET state = CASE WHEN cancel_requested THEN 'cancelled' ELSE 'interrupted' END, error_code = CASE WHEN cancel_requested THEN 'scan_cancelled' END, updated_at = ? WHERE state = 'running'",
        at,
    )
    .execute(&mut *transaction)
    .await?;
    sqlx::query!("DELETE FROM scan_staged_files")
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(())
}

pub(crate) async fn start(
    pool: &SqlitePool,
    root_path: &str,
    rebind_root_id: Option<&str>,
    retry_of: Option<&str>,
    started_at: &str,
) -> Result<String> {
    Ok(sqlx::query_scalar!(
        "INSERT INTO scan_jobs (id, root_path, rebind_root_id, retry_of, state, started_at, updated_at) VALUES (lower(hex(randomblob(16))), ?, ?, ?, 'running', ?, ?) RETURNING id",
        root_path,
        rebind_root_id,
        retry_of,
        started_at,
        started_at,
    )
    .fetch_one(pool)
    .await?)
}

pub(crate) async fn checkpoint(pool: &SqlitePool, id: &str, examined: i64) -> Result<bool> {
    let at = now();
    let requested = sqlx::query_scalar!(
        "UPDATE scan_jobs SET files_examined = ?, updated_at = ? WHERE id = ? AND state = 'running' RETURNING cancel_requested",
        examined,
        at,
        id,
    )
    .fetch_optional(pool)
    .await?;
    Ok(requested.unwrap_or(1) != 0)
}

pub(crate) async fn begin_publication(
    connection: &mut SqliteConnection,
    id: &str,
    examined: i64,
) -> Result<()> {
    // Acquire the writer and atomically choose between a prior cancel and publication.
    let result = sqlx::query!(
        "UPDATE scan_jobs SET files_examined = ? WHERE id = ? AND state = 'running' AND cancel_requested = 0",
        examined,
        id,
    )
    .execute(connection)
    .await?;
    if result.rows_affected() != 1 {
        return Err(Error::ScanCancelled(id.into()));
    }
    Ok(())
}

pub(crate) async fn complete(
    connection: &mut SqliteConnection,
    id: &str,
    scan_id: i64,
    completed_at: &str,
) -> Result<()> {
    sqlx::query!(
        "UPDATE scan_jobs SET state = 'completed', scan_id = ?, updated_at = ? WHERE id = ?",
        scan_id,
        completed_at,
        id,
    )
    .execute(connection)
    .await?;
    Ok(())
}

pub(crate) async fn fail(
    pool: &SqlitePool,
    id: &str,
    examined: i64,
    error: &Error,
) -> Result<Option<ScanJobState>> {
    let at = now();
    let failed = !matches!(error, Error::ScanCancelled(_));
    let code = error.code().to_string();
    let mut transaction = pool.begin().await?;
    let state = sqlx::query_scalar!(
        "UPDATE scan_jobs SET state = CASE WHEN cancel_requested OR NOT ? THEN 'cancelled' ELSE 'failed' END, error_code = CASE WHEN cancel_requested THEN 'scan_cancelled' ELSE ? END, files_examined = ?, updated_at = ? WHERE id = ? AND state = 'running' RETURNING state",
        failed,
        code,
        examined,
        at,
        id,
    )
    .fetch_optional(&mut *transaction)
    .await?;
    sqlx::query!("DELETE FROM scan_staged_files WHERE job_id = ?", id)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    match state.as_deref() {
        Some("cancelled") => Ok(Some(ScanJobState::Cancelled)),
        Some("failed") => Ok(Some(ScanJobState::Failed)),
        None => Ok(None),
        Some(other) => Err(Error::InvalidStoredValue(format!("job state {other}"))),
    }
}

pub(crate) async fn request_cancel(pool: &SqlitePool, id: &str) -> Result<()> {
    let at = now();
    sqlx::query!(
        "UPDATE scan_jobs SET cancel_requested = 1, updated_at = ? WHERE id = ? AND state = 'running' AND cancel_requested = 0",
        at,
        id,
    )
    .execute(pool)
    .await?;
    Ok(())
}

pub(crate) async fn recent(pool: &SqlitePool) -> Result<Vec<ScanJob>> {
    sqlx::query_as!(
        StoredJob,
        "SELECT id, root_path, rebind_root_id, retry_of, state, cancel_requested, files_examined, started_at, updated_at, error_code FROM scan_jobs ORDER BY sequence DESC LIMIT 50",
    )
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(TryInto::try_into)
    .collect()
}

pub(crate) async fn find(pool: &SqlitePool, id: &str) -> Result<ScanJob> {
    sqlx::query_as!(
        StoredJob,
        "SELECT id, root_path, rebind_root_id, retry_of, state, cancel_requested, files_examined, started_at, updated_at, error_code FROM scan_jobs WHERE id = ?",
        id,
    )
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| Error::ScanJobNotFound(id.into()))?
    .try_into()
}

struct StoredJob {
    id: String,
    root_path: String,
    rebind_root_id: Option<String>,
    retry_of: Option<String>,
    state: String,
    cancel_requested: i64,
    files_examined: i64,
    started_at: String,
    updated_at: String,
    error_code: Option<String>,
}

impl TryFrom<StoredJob> for ScanJob {
    type Error = Error;

    fn try_from(job: StoredJob) -> Result<Self> {
        let state = serde_json::from_value(serde_json::Value::String(job.state))?;
        let error_code = job
            .error_code
            .map(|code| serde_json::from_value(serde_json::Value::String(code)))
            .transpose()?;
        Ok(Self {
            id: job.id,
            root_path: job.root_path,
            rebind_root_id: job.rebind_root_id,
            retry_of: job.retry_of,
            state,
            cancel_requested: job.cancel_requested != 0,
            files_examined: u64::try_from(job.files_examined)
                .map_err(|_| Error::InvalidStoredValue("negative scan progress".into()))?,
            started_at: job.started_at,
            updated_at: job.updated_at,
            error_code,
        })
    }
}

pub(crate) fn can_retry(state: ScanJobState) -> bool {
    matches!(
        state,
        ScanJobState::Cancelled | ScanJobState::Interrupted | ScanJobState::Failed
    )
}

pub(crate) fn now() -> String {
    format!("{:.9}", Timestamp::now())
}

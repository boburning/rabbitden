use crate::{Error, Result, ScanActivity, ScanJob, ScanJobPage, ScanJobPageRequest, ScanJobState};
use jiff::Timestamp;
use sqlx::{SqliteConnection, SqlitePool};

const MAX_PAGE_SIZE: u16 = 200;
const CURSOR_PREFIX: &str = "scan-jobs:";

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
    rebind_ntfs_identity: Option<&[u8]>,
    refresh_root_id: Option<&str>,
    retry_of: Option<&str>,
    started_at: &str,
) -> Result<String> {
    Ok(sqlx::query_scalar!(
        "INSERT INTO scan_jobs (id, root_path, rebind_root_id, rebind_ntfs_identity, refresh_root_id, retry_of, state, started_at, updated_at)
         VALUES (lower(hex(randomblob(16))), ?, ?, ?, ?, ?, 'running', ?, ?) RETURNING id",
        root_path,
        rebind_root_id,
        rebind_ntfs_identity,
        refresh_root_id,
        retry_of,
        started_at,
        started_at,
    )
    .fetch_one(pool)
    .await?)
}

pub(crate) async fn rebind_ntfs_identity(pool: &SqlitePool, id: &str) -> Result<Option<Vec<u8>>> {
    sqlx::query_scalar!(
        "SELECT rebind_ntfs_identity FROM scan_jobs WHERE id = ?",
        id
    )
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| Error::ScanJobNotFound(id.into()))
}

pub(crate) async fn has_later_rebind(
    pool: &SqlitePool,
    root_id: &str,
    prior: &str,
) -> Result<bool> {
    let later = sqlx::query_scalar!(
        "SELECT EXISTS (
             SELECT 1 FROM scan_jobs
             WHERE rebind_root_id = ? AND state = 'completed'
               AND sequence > (SELECT sequence FROM scan_jobs WHERE id = ?)
         )",
        root_id,
        prior,
    )
    .fetch_one(pool)
    .await?;
    Ok(later != 0)
}

pub(crate) async fn poll_cancel_requested(pool: &SqlitePool, id: &str) -> Result<bool> {
    let at = now();
    let requested = sqlx::query_scalar!(
        "UPDATE scan_jobs SET updated_at = ? WHERE id = ? AND state = 'running' RETURNING cancel_requested",
        at,
        id,
    )
    .fetch_optional(pool)
    .await?;
    Ok(requested.unwrap_or(1) != 0)
}

pub(crate) async fn begin_publication(connection: &mut SqliteConnection, id: &str) -> Result<()> {
    // Acquire the writer and atomically choose between a prior cancel and publication.
    let result = sqlx::query!(
        "UPDATE scan_jobs SET files_examined = files_examined WHERE id = ? AND state = 'running' AND cancel_requested = 0",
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
    error: &Error,
) -> Result<Option<(ScanJobState, i64)>> {
    let at = now();
    let failed = !matches!(error, Error::ScanCancelled(_));
    let code = error.code().to_string();
    let mut transaction = pool.begin().await?;
    let checkpoint = sqlx::query!(
        "UPDATE scan_jobs SET state = CASE WHEN cancel_requested OR NOT ? THEN 'cancelled' ELSE 'failed' END, error_code = CASE WHEN cancel_requested THEN 'scan_cancelled' ELSE ? END, updated_at = ? WHERE id = ? AND state = 'running' RETURNING state, files_examined",
        failed,
        code,
        at,
        id,
    )
    .fetch_optional(&mut *transaction)
    .await?;
    sqlx::query!("DELETE FROM scan_staged_files WHERE job_id = ?", id)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    let Some(checkpoint) = checkpoint else {
        return Ok(None);
    };
    let state = match checkpoint.state.as_str() {
        "cancelled" => ScanJobState::Cancelled,
        "failed" => ScanJobState::Failed,
        other => return Err(Error::InvalidStoredValue(format!("job state {other}"))),
    };
    Ok(Some((state, checkpoint.files_examined)))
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

pub(crate) async fn page(pool: &SqlitePool, request: &ScanJobPageRequest) -> Result<ScanJobPage> {
    if !(1..=MAX_PAGE_SIZE).contains(&request.page_size) {
        return Err(Error::InvalidScanJobPage(
            "Page size must be between 1 and 200",
        ));
    }
    let mut read = pool.begin().await?;
    let ceiling = match &request.cursor {
        None => i64::MAX,
        Some(cursor) => {
            let (sequence, id) = cursor
                .strip_prefix(CURSOR_PREFIX)
                .and_then(|position| position.split_once(':'))
                .and_then(|(sequence, id)| Some((sequence.parse::<i64>().ok()?, id)))
                .ok_or(Error::InvalidScanJobPage("The page cursor is invalid"))?;
            let matches =
                sqlx::query_scalar!("SELECT id FROM scan_jobs WHERE sequence = ?", sequence,)
                    .fetch_optional(&mut *read)
                    .await?
                    .is_some_and(|saved| saved == id);
            if !matches {
                return Err(Error::InvalidScanJobPage(
                    "The page cursor attempt is unavailable",
                ));
            }
            sequence
        }
    };
    let limit = i64::from(request.page_size) + 1;
    let mut rows = sqlx::query_as!(
        StoredJob,
        "SELECT sequence, id, root_path, rebind_root_id, refresh_root_id, retry_of, state, cancel_requested, files_examined, started_at, updated_at, error_code FROM scan_jobs WHERE sequence <= ? ORDER BY sequence DESC LIMIT ?",
        ceiling,
        limit,
    )
    .fetch_all(&mut *read)
    .await?;
    read.commit().await?;
    let next_cursor = if rows.len() > usize::from(request.page_size) {
        rows.pop()
            .map(|next| format!("{CURSOR_PREFIX}{}:{}", next.sequence, next.id))
    } else {
        None
    };
    Ok(ScanJobPage {
        jobs: rows
            .into_iter()
            .map(TryInto::try_into)
            .collect::<Result<_>>()?,
        next_cursor,
    })
}

pub(crate) async fn activity(pool: &SqlitePool) -> Result<ScanActivity> {
    let mut snapshot = pool.begin().await?;
    let latest = sqlx::query_as!(
        StoredJob,
        "SELECT sequence, id, root_path, rebind_root_id, refresh_root_id, retry_of, state, cancel_requested, files_examined, started_at, updated_at, error_code FROM scan_jobs ORDER BY sequence DESC LIMIT 1",
    )
    .fetch_optional(&mut *snapshot)
    .await?
    .map(TryInto::try_into)
    .transpose()?;
    let last_completed_at =
        sqlx::query_scalar!("SELECT completed_at FROM scan_history ORDER BY id DESC LIMIT 1")
            .fetch_optional(&mut *snapshot)
            .await?;
    snapshot.commit().await?;
    Ok(ScanActivity {
        latest,
        last_completed_at,
    })
}

pub(crate) async fn validate_history(pool: &SqlitePool) -> Result<()> {
    let mut request = ScanJobPageRequest {
        page_size: MAX_PAGE_SIZE,
        cursor: None,
    };
    loop {
        let Some(cursor) = page(pool, &request).await?.next_cursor else {
            return Ok(());
        };
        request.cursor = Some(cursor);
    }
}

pub(crate) async fn find(pool: &SqlitePool, id: &str) -> Result<ScanJob> {
    sqlx::query_as!(
        StoredJob,
        "SELECT sequence, id, root_path, rebind_root_id, refresh_root_id, retry_of, state, cancel_requested, files_examined, started_at, updated_at, error_code FROM scan_jobs WHERE id = ?",
        id,
    )
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| Error::ScanJobNotFound(id.into()))?
    .try_into()
}

struct StoredJob {
    sequence: i64,
    id: String,
    root_path: String,
    rebind_root_id: Option<String>,
    refresh_root_id: Option<String>,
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
            refresh_root_id: job.refresh_root_id,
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

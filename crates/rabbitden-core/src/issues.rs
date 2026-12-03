use crate::{Error, Result, ScanIssue, ScanIssuePage, ScanIssuePageRequest};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

// A response/work window, never a cap on persisted evidence or traversal size.
const MAX_PAGE_SIZE: u16 = 200;
const MAX_CURSOR_BYTES: usize = 1024;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Cursor {
    version: u8,
    job_id: String,
    sequence: i64,
}

pub(crate) async fn page(
    pool: &SqlitePool,
    request: ScanIssuePageRequest,
) -> Result<ScanIssuePage> {
    if !(1..=MAX_PAGE_SIZE).contains(&request.page_size) {
        return Err(Error::InvalidScanIssuePage(
            "Page size must be between 1 and 200",
        ));
    }
    let cursor = request.cursor.as_deref().map(decode_cursor).transpose()?;
    if cursor
        .as_ref()
        .is_some_and(|cursor| cursor.job_id != request.job_id)
    {
        return Err(Error::InvalidScanIssuePage(
            "The page cursor belongs to another scan",
        ));
    }
    let mut transaction = pool.begin().await?;
    if sqlx::query_scalar!("SELECT id FROM scan_jobs WHERE id = ?", request.job_id)
        .fetch_optional(&mut *transaction)
        .await?
        .is_none()
    {
        return Err(Error::ScanJobNotFound(request.job_id));
    }
    let sequence = match cursor {
        Some(cursor) => {
            let anchor = sqlx::query_scalar!(
                "SELECT sequence FROM scan_issues WHERE job_id = ? AND sequence = ?",
                request.job_id,
                cursor.sequence,
            )
            .fetch_optional(&mut *transaction)
            .await?;
            anchor.ok_or(Error::InvalidScanIssuePage(
                "The page cursor issue is unavailable",
            ))?
        }
        None => 0,
    };
    let limit = i64::from(request.page_size) + 1;
    let rows = sqlx::query!(
        "SELECT sequence, path, code, message FROM scan_issues WHERE job_id = ? AND sequence > ? ORDER BY sequence LIMIT ?",
        request.job_id,
        sequence,
        limit,
    )
    .fetch_all(&mut *transaction)
    .await?;
    transaction.commit().await?;

    let page_size = usize::from(request.page_size);
    let next_cursor = if rows.len() > page_size {
        Some(hex::encode(serde_json::to_vec(&Cursor {
            version: 1,
            job_id: request.job_id.clone(),
            sequence: rows[page_size - 1].sequence,
        })?))
    } else {
        None
    };
    let issues = rows
        .into_iter()
        .take(page_size)
        .map(|row| {
            Ok(ScanIssue {
                path: row.path,
                code: serde_json::from_value(serde_json::Value::String(row.code))?,
                message: row.message,
            })
        })
        .collect::<Result<_>>()?;
    Ok(ScanIssuePage {
        job_id: request.job_id,
        issues,
        next_cursor,
    })
}

fn decode_cursor(encoded: &str) -> Result<Cursor> {
    if encoded.len() > MAX_CURSOR_BYTES {
        return Err(Error::InvalidScanIssuePage("The page cursor is invalid"));
    }
    let bytes = hex::decode(encoded)
        .map_err(|_| Error::InvalidScanIssuePage("The page cursor is invalid"))?;
    let cursor: Cursor = serde_json::from_slice(&bytes)
        .map_err(|_| Error::InvalidScanIssuePage("The page cursor is invalid"))?;
    if cursor.version != 1 || cursor.sequence <= 0 {
        return Err(Error::InvalidScanIssuePage("The page cursor is invalid"));
    }
    Ok(cursor)
}

use crate::{
    Availability, Compatibility, Error, LibraryCounts, LibraryEntry, LibraryOverview, LibraryPage,
    LibraryPageRequest, LibraryRoot, LibraryRootOverview, Result, ScanReport,
};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};

pub(crate) const MAX_PAGE_SIZE: u16 = 200;
const SEARCH_BATCH_SIZE: usize = 128;

pub(crate) async fn latest_scan_report(
    connection: &mut SqliteConnection,
) -> Result<Option<ScanReport>> {
    let report =
        sqlx::query_scalar!("SELECT report_json FROM scan_history ORDER BY id DESC LIMIT 1")
            .fetch_optional(connection)
            .await?;
    Ok(report.map(|json| serde_json::from_str(&json)).transpose()?)
}

pub(crate) async fn validate_scan_reports(pool: &SqlitePool) -> Result<()> {
    let mut ceiling = i64::MAX;
    let limit = i64::from(MAX_PAGE_SIZE);
    loop {
        let reports = sqlx::query!(
            "SELECT id, report_json FROM scan_history WHERE id <= ? ORDER BY id DESC LIMIT ?",
            ceiling,
            limit,
        )
        .fetch_all(pool)
        .await?;
        for report in &reports {
            serde_json::from_str::<ScanReport>(&report.report_json)?;
        }
        if reports.len() < usize::from(MAX_PAGE_SIZE) {
            return Ok(());
        }
        let Some(next) = reports.last().and_then(|report| report.id.checked_sub(1)) else {
            return Ok(());
        };
        ceiling = next;
    }
}

#[derive(Deserialize, Serialize)]
struct Cursor {
    revision: i64,
    root_id: Option<String>,
    availability: Option<Availability>,
    query: Option<String>,
    entry_id: String,
}

pub(crate) async fn page(pool: &SqlitePool, request: LibraryPageRequest) -> Result<LibraryPage> {
    let mut transaction = pool.begin().await?;
    let page = page_in_snapshot(&mut transaction, request).await?;
    transaction.commit().await?;
    Ok(page)
}

pub(crate) async fn page_in_snapshot(
    read: &mut SqliteConnection,
    mut request: LibraryPageRequest,
) -> Result<LibraryPage> {
    if !(1..=MAX_PAGE_SIZE).contains(&request.page_size) {
        return Err(Error::InvalidLibraryPage(
            "Page size must be between 1 and 200",
        ));
    }
    request.query = request
        .query
        .take()
        .map(|query| query.trim().to_lowercase())
        .filter(|query| !query.is_empty());

    let revision = published_revision(read).await?;
    let (path, id) = position(read, &request, revision).await?;
    let limit = usize::from(request.page_size) + 1;
    let rows = if let Some(query) = &request.query {
        search_rows(read, &request, query, path, id, limit).await?
    } else {
        page_rows(read, &request, &path, &id, limit).await?
    };

    let page_size = usize::from(request.page_size);
    let next_cursor = if rows.len() > page_size {
        Some(serde_json::to_string(&Cursor {
            revision,
            root_id: request.root_id,
            availability: request.availability,
            query: request.query,
            entry_id: rows[page_size - 1].id.clone(),
        })?)
    } else {
        None
    };
    Ok(LibraryPage {
        revision: revision.to_string(),
        entries: rows
            .into_iter()
            .take(page_size)
            .map(TryInto::try_into)
            .collect::<Result<_>>()?,
        next_cursor,
    })
}

pub(crate) async fn overview(pool: &SqlitePool) -> Result<LibraryOverview> {
    let mut transaction = pool.begin().await?;
    let revision = published_revision(&mut transaction).await?;
    let rows = sqlx::query!(
        r#"SELECT r.id, r.locator AS path, r.added_at, r.last_scanned_at,
                  count(e.root_id) AS "files!: i64",
                  count(*) FILTER (WHERE e.availability = 'present') AS "present!: i64",
                  count(*) FILTER (WHERE e.availability = 'missing') AS "missing!: i64"
           FROM library_roots r LEFT JOIN library_entries e ON e.root_id = r.id
           WHERE r.storage_kind = 'desktop_directory'
           GROUP BY r.id
           ORDER BY r.locator, r.id"#
    )
    .fetch_all(&mut *transaction)
    .await?;
    let last_scan = latest_scan_report(&mut transaction).await?;
    transaction.commit().await?;
    let mut counts = LibraryCounts::default();
    let roots = rows
        .into_iter()
        .map(|row| {
            let root_counts = LibraryCounts {
                files: row.files as u64,
                present: row.present as u64,
                missing: row.missing as u64,
            };
            counts.files += root_counts.files;
            counts.present += root_counts.present;
            counts.missing += root_counts.missing;
            LibraryRootOverview {
                root: LibraryRoot {
                    id: row.id,
                    path: row.path,
                    added_at: row.added_at,
                    last_scanned_at: row.last_scanned_at,
                },
                counts: root_counts,
            }
        })
        .collect();
    Ok(LibraryOverview {
        revision: revision.to_string(),
        counts,
        roots,
        last_scan,
    })
}

pub(crate) async fn published_revision(connection: &mut SqliteConnection) -> Result<i64> {
    Ok(
        sqlx::query_scalar!("SELECT revision FROM inventory_publication WHERE id = 1")
            .fetch_one(connection)
            .await?,
    )
}

pub(crate) async fn advance_revision(connection: &mut SqliteConnection) -> Result<()> {
    sqlx::query_scalar!(
        "UPDATE inventory_publication SET revision = revision + 1 WHERE id = 1 RETURNING revision"
    )
    .fetch_one(connection)
    .await?;
    Ok(())
}

async fn position(
    connection: &mut SqliteConnection,
    request: &LibraryPageRequest,
    revision: i64,
) -> Result<(String, String)> {
    let Some(encoded) = &request.cursor else {
        // Every inventoried path is absolute and nonempty.
        return Ok((String::new(), String::new()));
    };
    let cursor: Cursor = serde_json::from_str(encoded)
        .map_err(|_| Error::InvalidLibraryPage("The page cursor is invalid"))?;
    if cursor.root_id != request.root_id
        || cursor.availability != request.availability
        || cursor.query != request.query
    {
        return Err(Error::InvalidLibraryPage(
            "The page cursor belongs to different filters",
        ));
    }
    if cursor.revision != revision {
        return Err(Error::LibraryChanged);
    }
    let anchor = sqlx::query!(
        "SELECT path, root_id, availability, file_name, relative_path FROM library_entries WHERE id = ?",
        cursor.entry_id
    )
    .fetch_optional(connection)
    .await?
    .ok_or(Error::InvalidLibraryPage(
        "The page cursor entry does not exist",
    ))?;
    let root = request.root_id.as_deref();
    let availability = request.availability.as_ref().map(availability_key);
    if root.is_some_and(|root| root != anchor.root_id)
        || availability.is_some_and(|availability| availability != anchor.availability)
        || request
            .query
            .as_ref()
            .is_some_and(|query| !matches_search(&anchor.file_name, &anchor.relative_path, query))
    {
        return Err(Error::InvalidLibraryPage(
            "The page cursor entry is outside the filters",
        ));
    }
    Ok((anchor.path, cursor.entry_id))
}

async fn search_rows(
    connection: &mut SqliteConnection,
    request: &LibraryPageRequest,
    query: &str,
    mut path: String,
    mut id: String,
    limit: usize,
) -> Result<Vec<StoredEntry>> {
    let mut matches = Vec::with_capacity(limit);
    loop {
        let candidates = page_rows(connection, request, &path, &id, SEARCH_BATCH_SIZE).await?;
        let exhausted = candidates.len() < SEARCH_BATCH_SIZE;
        if let Some(last) = candidates.last() {
            path.clone_from(&last.path);
            id.clone_from(&last.id);
        }
        matches.extend(
            candidates
                .into_iter()
                .filter(|row| matches_search(&row.file_name, &row.relative_path, query))
                .take(limit - matches.len()),
        );
        if exhausted || matches.len() == limit {
            return Ok(matches);
        }
    }
}

fn matches_search(file_name: &str, relative_path: &str, query: &str) -> bool {
    file_name.to_lowercase().contains(query) || relative_path.to_lowercase().contains(query)
}

async fn page_rows(
    connection: &mut SqliteConnection,
    request: &LibraryPageRequest,
    path: &str,
    id: &str,
    limit: usize,
) -> Result<Vec<StoredEntry>> {
    let limit = limit as i64;
    let root = request.root_id.as_deref();
    let availability = request.availability.as_ref().map(availability_key);
    Ok(match (root, availability) {
        (None, None) => sqlx::query_as!(
            StoredEntry,
            "SELECT id, root_id, path, relative_path, file_name, extension, size_bytes, sha256, availability, first_seen_at, scanned_at FROM library_entries WHERE (path, id) > (?, ?) ORDER BY path, id LIMIT ?",
            path,
            id,
            limit,
        )
        .fetch_all(connection)
        .await?,
        (Some(root), None) => sqlx::query_as!(
            StoredEntry,
            "SELECT id, root_id, path, relative_path, file_name, extension, size_bytes, sha256, availability, first_seen_at, scanned_at FROM library_entries WHERE root_id = ? AND (path, id) > (?, ?) ORDER BY path, id LIMIT ?",
            root,
            path,
            id,
            limit,
        )
        .fetch_all(connection)
        .await?,
        (None, Some(availability)) => sqlx::query_as!(
            StoredEntry,
            "SELECT id, root_id, path, relative_path, file_name, extension, size_bytes, sha256, availability, first_seen_at, scanned_at FROM library_entries WHERE availability = ? AND (path, id) > (?, ?) ORDER BY path, id LIMIT ?",
            availability,
            path,
            id,
            limit,
        )
        .fetch_all(connection)
        .await?,
        (Some(root), Some(availability)) => sqlx::query_as!(
            StoredEntry,
            "SELECT id, root_id, path, relative_path, file_name, extension, size_bytes, sha256, availability, first_seen_at, scanned_at FROM library_entries WHERE root_id = ? AND availability = ? AND (path, id) > (?, ?) ORDER BY path, id LIMIT ?",
            root,
            availability,
            path,
            id,
            limit,
        )
        .fetch_all(connection)
        .await?,
    })
}

fn availability_key(availability: &Availability) -> &'static str {
    match availability {
        Availability::Present => "present",
        Availability::Missing => "missing",
    }
}

pub(crate) async fn entry_at_version(
    connection: &mut SqliteConnection,
    copy_id: &str,
    sha256: &str,
) -> Result<Option<LibraryEntry>> {
    sqlx::query_as!(
        StoredEntry,
        "SELECT id, root_id, path, relative_path, file_name, extension, size_bytes, sha256, availability, first_seen_at, scanned_at
         FROM library_entries WHERE id = ? AND sha256 = ?",
        copy_id,
        sha256,
    )
    .fetch_optional(connection)
    .await?
    .map(TryInto::try_into)
    .transpose()
}

pub(crate) async fn entry_at_path(
    connection: &mut SqliteConnection,
    root: &str,
    relative_path: &str,
) -> Result<Option<LibraryEntry>> {
    sqlx::query_as!(
        StoredEntry,
        "SELECT id, root_id, path, relative_path, file_name, extension, size_bytes, sha256, availability, first_seen_at, scanned_at
         FROM library_entries WHERE root_id = ? AND relative_path = ?",
        root,
        relative_path,
    )
    .fetch_optional(connection)
    .await?
    .map(TryInto::try_into)
    .transpose()
}

pub(crate) async fn insert_prepared_copy(
    connection: &mut SqliteConnection,
    mut entry: LibraryEntry,
) -> Result<LibraryEntry> {
    let size = i64::try_from(entry.size_bytes)
        .map_err(|_| Error::InvalidStoredValue("prepared copy size".into()))?;
    entry.id = sqlx::query_scalar!(
        "INSERT INTO library_entries
         (id, root_id, path, relative_path, file_name, extension, size_bytes, sha256, availability,
          first_seen_at, scanned_at, seen_in_scan)
         VALUES (lower(hex(randomblob(16))), ?, ?, ?, ?, ?, ?, ?, 'present', ?, ?, '')
         RETURNING id",
        entry.root_id,
        entry.path,
        entry.relative_path,
        entry.file_name,
        entry.extension,
        size,
        entry.sha256,
        entry.first_seen_at,
        entry.scanned_at,
    )
    .fetch_one(connection)
    .await?;
    Ok(entry)
}

pub(crate) async fn restore_prepared_copy(
    connection: &mut SqliteConnection,
    mut entry: LibraryEntry,
    checked_at: String,
) -> Result<LibraryEntry> {
    let updated = sqlx::query!(
        "UPDATE library_entries SET availability = 'present', scanned_at = ?
         WHERE id = ? AND availability = 'missing'",
        checked_at,
        entry.id,
    )
    .execute(connection)
    .await?;
    if updated.rows_affected() != 1 {
        return Err(Error::LibraryChanged);
    }
    entry.availability = Availability::Present;
    entry.scanned_at = checked_at;
    Ok(entry)
}

pub(crate) async fn snapshot_entries(
    connection: &mut SqliteConnection,
) -> Result<Vec<LibraryEntry>> {
    sqlx::query_as!(
        StoredEntry,
        "SELECT id, root_id, path, relative_path, file_name, extension, size_bytes, sha256, availability, first_seen_at, scanned_at FROM library_entries ORDER BY path, root_id",
    )
    .fetch_all(connection)
    .await?
    .into_iter()
    .map(TryInto::try_into)
    .collect()
}

struct StoredEntry {
    id: String,
    root_id: String,
    path: String,
    relative_path: String,
    file_name: String,
    extension: Option<String>,
    size_bytes: i64,
    sha256: String,
    availability: String,
    first_seen_at: String,
    scanned_at: String,
}

impl TryFrom<StoredEntry> for LibraryEntry {
    type Error = Error;

    fn try_from(row: StoredEntry) -> Result<Self> {
        let size_bytes = u64::try_from(row.size_bytes)
            .map_err(|_| Error::InvalidStoredValue("negative file size".into()))?;
        let availability = match row.availability.as_str() {
            "present" => Availability::Present,
            "missing" => Availability::Missing,
            other => return Err(Error::InvalidStoredValue(format!("availability {other}"))),
        };
        Ok(Self {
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
        })
    }
}

use super::{
    Capture, CapturedHash, MAX_CAPTURE_HASHES, capture_updates, normalize_ra_hash,
    parse_capture_time, read_saved_hash_page, valid_game_title, valid_labels,
};
use crate::{
    Error, LibraryLocation, Result, schema,
    store::{
        ra_identity::CartridgeSystem, ra_public_set_routes::route_database_path,
        ra_supported_files::is_rapatches_archive,
    },
};
use jiff::Timestamp;
use rabbitden_rcheevos::{VALIDATOR_REVISION, VERSION};
use serde::Serialize;
use sqlx::SqliteConnection;
use std::{collections::BTreeMap, io::ErrorKind, path::Path};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaHashPageReview {
    pub system_id: u32,
    pub page_game_id: u32,
    pub source_url: String,
    pub candidate: RaHashPageEvidence,
    pub previous: Option<RaHashPageEvidence>,
    pub would_update: bool,
    pub added: Vec<RaSupportedHash>,
    pub removed: Vec<RaSupportedHash>,
    pub changed: Vec<RaSupportedHashChange>,
    pub raw_copy_matches: RaHashPageRawCopyMatches,
}

#[derive(Debug, Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RaHashPageRawCopyMatches {
    WorkspaceUnavailable,
    SystemUnavailable,
    Available {
        counts_by_hash: BTreeMap<String, u64>,
    },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaHashPageEvidence {
    pub title: String,
    pub captured_at: String,
    pub capture_sha256: String,
    pub hash_count: usize,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaSupportedHash {
    pub ra_hash: String,
    pub labels: Vec<String>,
    pub patch_url: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaSupportedHashChange {
    pub before: RaSupportedHash,
    pub after: RaSupportedHash,
}

impl From<CapturedHash> for RaSupportedHash {
    fn from(row: CapturedHash) -> Self {
        Self {
            ra_hash: row.md5,
            labels: row.labels,
            patch_url: row.patch_url,
        }
    }
}

impl LibraryLocation {
    /// Compare a complete saved public hash page with the exact committed listing.
    pub async fn review_ra_hash_page(
        &self,
        path: &Path,
        captured_at: &str,
    ) -> Result<RaHashPageReview> {
        let (mut candidate, capture_sha256) = read_saved_hash_page(path, captured_at).await?;
        candidate.validate_listing()?;
        let capture_time = parse_capture_time(&candidate.captured_at)?;
        let opened = async {
            let workspace = route_database_path(self)?;
            let pool = schema::open_read_only(&workspace).await?;
            Ok((pool, workspace))
        }
        .await;
        let (pool, workspace) = match opened {
            Err(Error::Io { source, .. }) if source.kind() == ErrorKind::NotFound => {
                return review_listing(candidate, capture_sha256, capture_time, None).await;
            }
            result => result?,
        };
        let mut read = pool.begin().await?;
        if !schema::inspect_workspace(&mut read, &workspace).await? {
            return Err(Error::InvalidWorkspaceSchema(
                "Open this workspace in RAbbitDen to update it before reviewing a saved hash listing.",
            ));
        }
        let review =
            review_listing(candidate, capture_sha256, capture_time, Some(&mut read)).await?;
        read.commit().await?;
        pool.close().await;
        Ok(review)
    }
}

async fn review_listing(
    mut candidate: Capture,
    capture_sha256: String,
    capture_time: Timestamp,
    mut read: Option<&mut SqliteConnection>,
) -> Result<RaHashPageReview> {
    let (previous, mut hashes) = match read.as_deref_mut() {
        Some(read) => read_listing(read, candidate.system_id, candidate.page_game_id).await?,
        None => (None, BTreeMap::new()),
    };
    let would_update = capture_updates(
        previous.as_ref().map(|evidence| {
            (
                evidence.captured_at.as_str(),
                evidence.capture_sha256.as_str(),
            )
        }),
        capture_time,
        &capture_sha256,
    )?;
    let mut added = Vec::new();
    let mut changed = Vec::new();
    candidate.hashes.sort_unstable_by(|a, b| a.md5.cmp(&b.md5));
    for current in candidate.hashes.into_iter().map(RaSupportedHash::from) {
        match hashes.remove(&current.ra_hash) {
            Some(before) if before != current => {
                changed.push(RaSupportedHashChange {
                    before,
                    after: current,
                });
            }
            Some(_) => {}
            None => added.push(current),
        }
    }
    let removed: Vec<_> = hashes.into_values().collect();
    if !would_update && (!added.is_empty() || !removed.is_empty() || !changed.is_empty()) {
        return Err(invalid_saved_listing());
    }
    let system = CartridgeSystem::for_system(candidate.system_id);
    let raw_copy_matches = match (system, read) {
        (None, _) => RaHashPageRawCopyMatches::SystemUnavailable,
        (Some(system), Some(read)) => {
            let hashes = added
                .iter()
                .chain(&removed)
                .chain(changed.iter().map(|change| &change.after))
                .map(|row| row.ra_hash.clone());
            read_raw_copy_matches(read, candidate.system_id, system.reader_version(), hashes)
                .await?
        }
        (Some(_), None) => RaHashPageRawCopyMatches::WorkspaceUnavailable,
    };
    Ok(RaHashPageReview {
        system_id: candidate.system_id,
        page_game_id: candidate.page_game_id,
        source_url: candidate.source_url,
        candidate: RaHashPageEvidence {
            title: candidate.title,
            captured_at: format!("{capture_time:.9}"),
            capture_sha256,
            hash_count: candidate.listed_hash_count,
        },
        previous,
        would_update: would_update && system.is_some(),
        added,
        removed,
        changed,
        raw_copy_matches,
    })
}

async fn read_raw_copy_matches(
    read: &mut SqliteConnection,
    system_id: u32,
    reader_version: &'static str,
    hashes: impl Iterator<Item = String>,
) -> Result<RaHashPageRawCopyMatches> {
    let mut counts_by_hash: BTreeMap<_, _> = hashes.map(|hash| (hash, 0)).collect();
    if counts_by_hash.is_empty() {
        return Ok(RaHashPageRawCopyMatches::Available { counts_by_hash });
    }
    let hashes = serde_json::to_string(&counts_by_hash.keys().collect::<Vec<_>>())?;
    let system_id = i64::from(system_id);
    let rows = sqlx::query!(
        r#"SELECT o.ra_hash, COUNT(*) AS "copy_count!: i64"
           FROM json_each(?) AS changed
           CROSS JOIN ra_copy_hash_observations AS o ON o.system_id = ? AND o.ra_hash = changed.value
           CROSS JOIN library_entries AS e ON e.id = o.copy_id AND e.sha256 = o.file_sha256
           WHERE o.raw_input = 1 AND o.engine_version = ? AND o.reader_version = ?
             AND o.validator_version = ? AND e.availability = 'present'
           GROUP BY o.ra_hash"#,
        hashes,
        system_id,
        VERSION,
        reader_version,
        VALIDATOR_REVISION,
    )
    .fetch_all(read)
    .await?;
    for row in rows {
        let count = u64::try_from(row.copy_count)
            .map_err(|_| Error::InvalidStoredValue("Invalid saved raw-copy count".into()))?;
        counts_by_hash.insert(row.ra_hash, count);
    }
    Ok(RaHashPageRawCopyMatches::Available { counts_by_hash })
}

async fn read_listing(
    read: &mut SqliteConnection,
    system_id: u32,
    page_game_id: u32,
) -> Result<(
    Option<RaHashPageEvidence>,
    BTreeMap<String, RaSupportedHash>,
)> {
    let system_id = i64::from(system_id);
    let page_game_id = i64::from(page_game_id);
    let limit = (MAX_CAPTURE_HASHES + 1) as i64;
    let rows = sqlx::query!(
        r#"SELECT c.title, c.captured_at, c.capture_sha256, h.ra_hash AS "ra_hash?",
                  h.labels AS "labels?", h.patch_url
           FROM ra_catalog_captures AS c
           LEFT JOIN ra_catalog_hashes AS h USING (system_id, page_game_id)
           WHERE c.system_id = ? AND c.page_game_id = ?
           ORDER BY h.ra_hash
           LIMIT ?"#,
        system_id,
        page_game_id,
        limit,
    )
    .fetch_all(read)
    .await?;
    let Some(previous) = rows.first() else {
        return Ok((None, BTreeMap::new()));
    };
    if rows.len() > MAX_CAPTURE_HASHES
        || !valid_game_title(&previous.title)
        || previous.captured_at.parse::<jiff::Timestamp>().is_err()
        || previous.capture_sha256.len() != 64
        || !previous
            .capture_sha256
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(invalid_saved_listing());
    }
    let mut evidence = RaHashPageEvidence {
        title: previous.title.clone(),
        captured_at: previous.captured_at.clone(),
        capture_sha256: previous.capture_sha256.clone(),
        hash_count: 0,
    };
    let mut hashes = BTreeMap::new();
    for row in rows {
        let Some(ra_hash) = row.ra_hash else {
            continue;
        };
        let mut normalized = ra_hash.clone();
        let labels = row.labels.as_deref().ok_or_else(invalid_saved_listing)?;
        let labels: Vec<String> =
            serde_json::from_str(labels).map_err(|_| invalid_saved_listing())?;
        if !normalize_ra_hash(&mut normalized)
            || normalized != ra_hash
            || !valid_labels(&labels)
            || row
                .patch_url
                .as_deref()
                .is_some_and(|url| !is_rapatches_archive(url))
        {
            return Err(invalid_saved_listing());
        }
        hashes.insert(
            ra_hash.clone(),
            RaSupportedHash {
                ra_hash,
                labels,
                patch_url: row.patch_url,
            },
        );
    }
    evidence.hash_count = hashes.len();
    Ok((Some(evidence), hashes))
}

fn invalid_saved_listing() -> Error {
    Error::InvalidStoredValue("Invalid saved RetroAchievements hash listing".into())
}

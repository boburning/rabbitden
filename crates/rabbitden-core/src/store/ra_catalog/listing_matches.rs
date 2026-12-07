use super::{RaListingMatch, normalize_ra_hash, source_url, valid_labels};
use crate::{
    Error, LibraryLocation, Result, inventory, schema,
    store::ra_public_set_routes::route_database_path,
};
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaListingMatchPage {
    pub system_id: u32,
    pub ra_hash: String,
    pub revision: String,
    pub listings: Vec<RaListingMatch>,
    pub next_cursor: Option<String>,
}

#[derive(Deserialize, Serialize)]
struct MatchCursor {
    system_id: u32,
    ra_hash: String,
    revision: i64,
    page_game_id: u32,
}

impl LibraryLocation {
    /// Read the saved public listings for an exact system and hash.
    pub async fn ra_listing_matches(
        &self,
        system_id: u32,
        ra_hash: &str,
        page_size: u16,
        cursor: Option<&str>,
    ) -> Result<RaListingMatchPage> {
        let mut ra_hash = ra_hash.to_owned();
        if system_id == 0 || !normalize_ra_hash(&mut ra_hash) || !(1..=50).contains(&page_size) {
            return Err(Error::InvalidLibraryPage(
                "Choose a positive system ID, a 32-digit RetroAchievements hash and a page size of 1 to 50",
            ));
        }
        let cursor = cursor
            .map(|cursor| {
                let cursor: MatchCursor = serde_json::from_str(cursor).map_err(|_| {
                    Error::InvalidLibraryPage("The listing match cursor is invalid")
                })?;
                if cursor.system_id != system_id || cursor.ra_hash != ra_hash {
                    return Err(Error::InvalidLibraryPage(
                        "The listing match cursor belongs to another system or hash",
                    ));
                }
                Ok(cursor)
            })
            .transpose()?;
        let workspace = route_database_path(self)?;
        let pool = schema::open_read_only(&workspace).await?;
        let mut read = pool.begin().await?;
        if !schema::inspect_workspace(&mut read, &workspace).await? {
            return Err(Error::InvalidWorkspaceSchema(
                "Open this workspace in RAbbitDen to update it before reviewing saved listings.",
            ));
        }
        let revision = inventory::published_revision(&mut read).await?;
        if cursor
            .as_ref()
            .is_some_and(|cursor| cursor.revision != revision)
        {
            return Err(Error::LibraryChanged);
        }
        let first_page_game_id = cursor
            .as_ref()
            .map_or(i64::MIN, |cursor| i64::from(cursor.page_game_id) + 1);
        let mut listings = matches_from(
            &mut read,
            i64::from(system_id),
            &ra_hash,
            first_page_game_id,
            i64::from(page_size) + 1,
        )
        .await?;
        read.commit().await?;

        let page_size = usize::from(page_size);
        let next_cursor = if listings.len() > page_size {
            listings.truncate(page_size);
            listings
                .last()
                .map(|listing| {
                    serde_json::to_string(&MatchCursor {
                        system_id,
                        ra_hash: ra_hash.clone(),
                        revision,
                        page_game_id: listing.page_game_id,
                    })
                })
                .transpose()?
        } else {
            None
        };
        Ok(RaListingMatchPage {
            system_id,
            ra_hash,
            revision: revision.to_string(),
            listings,
            next_cursor,
        })
    }
}

pub(in crate::store) async fn matches(
    read: &mut SqliteConnection,
    system_id: i64,
    ra_hash: &str,
) -> Result<Vec<RaListingMatch>> {
    matches_from(read, system_id, ra_hash, i64::MIN, 2).await
}

async fn matches_from(
    read: &mut SqliteConnection,
    system_id: i64,
    ra_hash: &str,
    first_page_game_id: i64,
    limit: i64,
) -> Result<Vec<RaListingMatch>> {
    sqlx::query!(
        "SELECT c.page_game_id, c.title, c.captured_at, c.capture_sha256, h.labels
         FROM ra_catalog_hashes AS h INDEXED BY ra_catalog_match
         CROSS JOIN ra_catalog_captures AS c USING (system_id, page_game_id)
         WHERE h.system_id = ? AND h.ra_hash = ? AND h.page_game_id >= ?
         ORDER BY h.page_game_id LIMIT ?",
        system_id,
        ra_hash,
        first_page_game_id,
        limit,
    )
    .fetch_all(read)
    .await?
    .into_iter()
    .map(|row| {
        let page_game_id = u32::try_from(row.page_game_id)
            .ok()
            .filter(|id| *id > 0)
            .ok_or_else(|| Error::InvalidStoredValue("Invalid RA listing page ID".into()))?;
        let labels = serde_json::from_str::<Vec<String>>(&row.labels)
            .ok()
            .filter(|labels| valid_labels(labels))
            .ok_or_else(|| Error::InvalidStoredValue("Invalid saved RA listing labels".into()))?;
        Ok(RaListingMatch {
            page_game_id,
            title: row.title,
            source_url: source_url(row.page_game_id),
            captured_at: row.captured_at,
            capture_sha256: row.capture_sha256,
            labels,
        })
    })
    .collect()
}

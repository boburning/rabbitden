use super::read_last_retroarch_play;
use crate::{
    Error, LibraryLocation, Result, schema,
    store::{
        ra_catalog::{matches, normalize_ra_hash, source_url},
        ra_public_set_routes::route_database_path,
    },
};
use jiff::Timestamp;
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RetroArchSupportContext {
    NoSavedPlay,
    ObservedPlay {
        system_id: u32,
        page_game_id: u32,
        source_url: String,
        ra_hash: String,
        started_at: String,
        current_listing: RetroArchSupportListing,
    },
}

#[derive(Debug, Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RetroArchSupportListing {
    Unlisted,
    Conflicting,
    DifferentPage { page_game_id: u32 },
    SamePage { capture_sha256: String },
}

impl LibraryLocation {
    /// Read local play and its association in the saved catalog without opening the game.
    pub async fn retroarch_support_context(
        &self,
        copy_id: &str,
    ) -> Result<RetroArchSupportContext> {
        let database = route_database_path(self)?;
        let pool = schema::open_read_only(&database).await?;
        let mut read = pool.begin().await?;
        if !schema::inspect_workspace(&mut read, &database).await? {
            return Err(Error::InvalidWorkspaceSchema(
                "Open this workspace in RAbbitDen to update it before reading local play context.",
            ));
        }
        let Some(play) = read_last_retroarch_play(&mut read, copy_id).await? else {
            read.commit().await?;
            return Ok(RetroArchSupportContext::NoSavedPlay);
        };

        let mut ra_hash = play.ra_hash;
        let invalid = || Error::InvalidStoredValue("Invalid saved RetroArch play context".into());
        if play.system_id == 0 || play.page_game_id == 0 || !normalize_ra_hash(&mut ra_hash) {
            return Err(invalid());
        }
        let started_at = play
            .started_at
            .parse::<Timestamp>()
            .map_err(|_| invalid())?;
        let listings = matches(&mut read, i64::from(play.system_id), &ra_hash).await?;
        read.commit().await?;

        use RetroArchSupportListing as Listing;
        let current_listing = match listings.as_slice() {
            [] => Listing::Unlisted,
            [listing] if listing.page_game_id == play.page_game_id => {
                let capture_sha256 = &listing.capture_sha256;
                if capture_sha256.len() != 64
                    || !capture_sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
                {
                    return Err(Error::InvalidStoredValue(
                        "Invalid saved public listing capture fingerprint".into(),
                    ));
                }
                Listing::SamePage {
                    capture_sha256: capture_sha256.to_ascii_lowercase(),
                }
            }
            [listing] => Listing::DifferentPage {
                page_game_id: listing.page_game_id,
            },
            _ => Listing::Conflicting,
        };
        Ok(RetroArchSupportContext::ObservedPlay {
            system_id: play.system_id,
            page_game_id: play.page_game_id,
            source_url: source_url(i64::from(play.page_game_id)),
            ra_hash,
            started_at: format!("{started_at:.9}"),
            current_listing,
        })
    }
}

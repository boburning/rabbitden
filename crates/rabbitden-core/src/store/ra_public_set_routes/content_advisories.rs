use super::{
    RaSavedPublicSetRoute, published_achievements::ROUTE_SCHEMA_VERSION, read_route,
    route_database_path,
};
use crate::{Error, LibraryLocation, Result, schema};
use serde::Serialize;
use sqlx::SqliteConnection;
use std::num::NonZeroU32;

const ADVISORY_SCHEMA_VERSION: i64 = 63;

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPublicGameAdvisory {
    pub kind: RaPublicGameAdvisoryKind,
    pub game_id: u32,
    pub official_url: &'static str,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RaPublicGameAdvisoryKind {
    MatureContent,
    PhotosensitiveEpilepsyWarning,
}

impl RaPublicGameAdvisoryKind {
    pub(crate) fn for_game(self, game_id: u32) -> RaPublicGameAdvisory {
        let official_url = match self {
            Self::MatureContent => "https://retroachievements.org/hub/7869",
            Self::PhotosensitiveEpilepsyWarning => "https://retroachievements.org/hub/25577",
        };
        RaPublicGameAdvisory {
            kind: self,
            game_id,
            official_url,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaSavedPublicSetAdvisories {
    #[serde(flatten)]
    pub route: RaSavedPublicSetRoute,
    /// Positive notices in this capture, or unknown when no notice was observed.
    pub advisories: Option<Vec<RaPublicGameAdvisory>>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaSavedArtworkAdvisory {
    pub notice: RaPublicGameAdvisory,
    pub source_game_id: u32,
    pub set_id: u32,
    pub captured_at: String,
    pub page_sha256: String,
}

impl LibraryLocation {
    /// Read positive advisory evidence from one exact saved route without opening for updates.
    pub async fn ra_saved_public_set_advisories(
        &self,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
    ) -> Result<Option<RaSavedPublicSetAdvisories>> {
        let path = route_database_path(self)?;
        let pool = schema::open_read_only(&path).await?;
        let mut read = pool.begin().await?;
        let (version, _) = schema::inspect_workspace_version(&mut read, &path).await?;
        if version < ROUTE_SCHEMA_VERSION {
            return Err(Error::InvalidWorkspaceSchema(
                "This workspace predates saved public set routes",
            ));
        }
        let Some(route) = read_route(&mut read, game_id.get(), set_id.get()).await? else {
            read.commit().await?;
            pool.close().await;
            return Ok(None);
        };
        let advisories = if version >= ADVISORY_SCHEMA_VERSION {
            let game = i64::from(game_id.get());
            let set = i64::from(set_id.get());
            let row = sqlx::query!(
                "SELECT mature_content_seen, photosensitivity_warning_seen
                 FROM ra_public_set_routes WHERE game_id = ? AND set_id = ?",
                game,
                set,
            )
            .fetch_one(&mut *read)
            .await?;
            observed_advisories(
                &route,
                row.mature_content_seen,
                row.photosensitivity_warning_seen,
            )?
        } else {
            None
        };
        read.commit().await?;
        pool.close().await;
        Ok(Some(RaSavedPublicSetAdvisories { route, advisories }))
    }

    /// Read the latest saved positive evidence of each kind that applies to this game's artwork.
    pub async fn ra_saved_public_artwork_advisories(
        &self,
        game_id: NonZeroU32,
    ) -> Result<Vec<RaSavedArtworkAdvisory>> {
        let path = route_database_path(self)?;
        let pool = schema::open_read_only(&path).await?;
        let mut read = pool.begin().await?;
        let (version, _) = schema::inspect_workspace_version(&mut read, &path).await?;
        let artwork = if version >= ADVISORY_SCHEMA_VERSION {
            read_artwork_advisories(&mut read, game_id.get()).await?
        } else {
            Vec::new()
        };
        read.commit().await?;
        pool.close().await;
        Ok(artwork)
    }
}

async fn read_artwork_advisories(
    read: &mut SqliteConnection,
    game_id: u32,
) -> Result<Vec<RaSavedArtworkAdvisory>> {
    let game = i64::from(game_id);
    let candidates = sqlx::query!(
        "WITH mature AS (
             SELECT game_id, set_id FROM ra_public_set_routes
             WHERE backing_game_id = ?1 AND mature_content_seen = 1
             ORDER BY captured_at DESC, game_id DESC, set_id DESC LIMIT 1
         ), photosensitive AS (
             SELECT game_id, set_id FROM ra_public_set_routes
             WHERE game_id = ?1 AND photosensitivity_warning_seen = 1
             ORDER BY captured_at DESC, set_id DESC LIMIT 1
         )
         SELECT game_id, set_id, mature_content_seen, photosensitivity_warning_seen
         FROM ra_public_set_routes
         WHERE (game_id, set_id) IN (
             SELECT game_id, set_id FROM mature UNION SELECT game_id, set_id FROM photosensitive
         )
         ORDER BY captured_at DESC, game_id DESC, set_id DESC",
        game,
    )
    .fetch_all(&mut *read)
    .await?;
    let mut result: Vec<RaSavedArtworkAdvisory> = Vec::new();
    for candidate in candidates {
        let source_game_id = u32::try_from(candidate.game_id)
            .map_err(|_| Error::InvalidStoredValue("Invalid artwork advisory game ID".into()))?;
        let set_id = u32::try_from(candidate.set_id)
            .map_err(|_| Error::InvalidStoredValue("Invalid artwork advisory set ID".into()))?;
        let route = read_route(read, source_game_id, set_id)
            .await?
            .ok_or_else(|| {
                Error::InvalidStoredValue("Missing artwork advisory set route".into())
            })?;
        let notices = observed_advisories(
            &route,
            candidate.mature_content_seen,
            candidate.photosensitivity_warning_seen,
        )?;
        for notice in notices
            .into_iter()
            .flatten()
            .filter(|notice| notice.game_id == game_id)
        {
            if !result.iter().any(|known| known.notice.kind == notice.kind) {
                result.push(RaSavedArtworkAdvisory {
                    notice,
                    source_game_id,
                    set_id,
                    captured_at: route.captured_at.clone(),
                    page_sha256: route.page_sha256.clone(),
                });
            }
        }
    }
    Ok(result)
}

fn observed_advisories(
    route: &RaSavedPublicSetRoute,
    mature: i64,
    warning: i64,
) -> Result<Option<Vec<RaPublicGameAdvisory>>> {
    if !matches!(mature, 0 | 1)
        || !matches!(warning, 0 | 1)
        || (mature == 1 && !route.has_observed_backing_game())
    {
        return Err(Error::InvalidStoredValue(
            "Invalid saved RetroAchievements content advisory".into(),
        ));
    }
    let mut advisories = Vec::new();
    if mature == 1 {
        advisories.push(RaPublicGameAdvisoryKind::MatureContent.for_game(route.backing_game_id));
    }
    if warning == 1 {
        advisories
            .push(RaPublicGameAdvisoryKind::PhotosensitiveEpilepsyWarning.for_game(route.game_id));
    }
    Ok((!advisories.is_empty()).then_some(advisories))
}

#[cfg(feature = "ra-public-html")]
pub(super) fn captured_advisory_flags(
    route: &RaSavedPublicSetRoute,
    advisories: &[RaPublicGameAdvisory],
) -> (i64, i64) {
    let mature = route.has_observed_backing_game()
        && advisories.iter().any(|advisory| {
            matches!(advisory.kind, RaPublicGameAdvisoryKind::MatureContent)
                && advisory.game_id == route.backing_game_id
        });
    let warning = advisories.iter().any(|advisory| {
        matches!(
            advisory.kind,
            RaPublicGameAdvisoryKind::PhotosensitiveEpilepsyWarning
        ) && advisory.game_id == route.game_id
    });
    (i64::from(mature), i64::from(warning))
}

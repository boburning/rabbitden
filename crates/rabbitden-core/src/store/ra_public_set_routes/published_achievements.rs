use super::{RaSavedPublicSetRoute, read_route, route_database_path};
use crate::{Error, LibraryLocation, Result, schema};
use serde::Serialize;
use sqlx::SqliteConnection;
use std::{collections::HashSet, num::NonZeroU32};

pub(super) const ROUTE_SCHEMA_VERSION: i64 = 43;
const PUBLISHED_MEMBERSHIP_SCHEMA_VERSION: i64 = 59;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaSavedPublicSetAchievements {
    #[serde(flatten)]
    pub route: RaSavedPublicSetRoute,
    pub published_achievement_ids: Option<Vec<NonZeroU32>>,
}

impl LibraryLocation {
    /// Read the saved published membership of one exact route without opening for updates.
    pub async fn ra_saved_public_set_achievements(
        &self,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
    ) -> Result<Option<RaSavedPublicSetAchievements>> {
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
        let published_achievement_ids = if version >= PUBLISHED_MEMBERSHIP_SCHEMA_VERSION {
            read_published_ids(&mut read, &route).await?
        } else {
            None
        };
        read.commit().await?;
        pool.close().await;
        Ok(Some(RaSavedPublicSetAchievements {
            route,
            published_achievement_ids,
        }))
    }
}

pub(in crate::store) async fn read_exact_published_ids(
    read: &mut SqliteConnection,
    game_id: NonZeroU32,
    set_id: NonZeroU32,
) -> Result<Option<Vec<NonZeroU32>>> {
    Ok(read_exact_published_route(read, game_id, set_id)
        .await?
        .and_then(|saved| saved.published_achievement_ids))
}

pub(in crate::store) async fn read_exact_published_route(
    read: &mut SqliteConnection,
    game_id: NonZeroU32,
    set_id: NonZeroU32,
) -> Result<Option<RaSavedPublicSetAchievements>> {
    let Some(route) = read_route(read, game_id.get(), set_id.get()).await? else {
        return Ok(None);
    };
    let published_achievement_ids = read_published_ids(read, &route).await?;
    Ok(Some(RaSavedPublicSetAchievements {
        route,
        published_achievement_ids,
    }))
}

pub(super) async fn read_published_ids(
    read: &mut SqliteConnection,
    route: &RaSavedPublicSetRoute,
) -> Result<Option<Vec<NonZeroU32>>> {
    let game_id = i64::from(route.game_id);
    let set_id = i64::from(route.set_id);
    let stored = sqlx::query_scalar!(
        "SELECT published_achievement_ids FROM ra_public_set_routes WHERE game_id = ? AND set_id = ?",
        game_id,
        set_id,
    )
    .fetch_one(read)
    .await?;
    stored
        .map(|ids| {
            let invalid =
                || Error::InvalidStoredValue("Invalid saved public set membership".into());
            let ids: Vec<NonZeroU32> = serde_json::from_str(&ids).map_err(|_| invalid())?;
            let count = u32::try_from(ids.len()).map_err(|_| invalid())?;
            if route.memberships.is_empty()
                || route
                    .memberships
                    .iter()
                    .any(|row| row.set_id != route.set_id || row.published_achievements != count)
                || ids.iter().copied().collect::<HashSet<_>>().len() != ids.len()
            {
                return Err(invalid());
            }
            Ok(ids)
        })
        .transpose()
}

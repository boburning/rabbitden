use super::{
    RaSavedPublicSetRoute,
    published_achievements::{ROUTE_SCHEMA_VERSION, read_published_ids},
    read_route, route_database_path,
};
use crate::{Error, LibraryLocation, Result, schema, store::ra_catalog::valid_game_title};
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use std::{collections::HashSet, num::NonZeroU32};

const GROUPS_SCHEMA_VERSION: i64 = 62;

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPublicAchievementGroups {
    pub groups: Vec<RaPublicAchievementGroup>,
    pub ungrouped_achievement_ids: Vec<NonZeroU32>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPublicAchievementGroup {
    pub group_id: NonZeroU32,
    pub label: String,
    pub order: u32,
    pub published_achievement_ids: Vec<NonZeroU32>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaSavedPublicSetGroups {
    #[serde(flatten)]
    pub route: RaSavedPublicSetRoute,
    pub achievement_groups: Option<RaPublicAchievementGroups>,
}

impl LibraryLocation {
    /// Read qualified groups for an exact saved route without opening it for updates.
    pub async fn ra_saved_public_set_groups(
        &self,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
    ) -> Result<Option<RaSavedPublicSetGroups>> {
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
        let achievement_groups = if version >= GROUPS_SCHEMA_VERSION {
            read_groups(&mut read, &route).await?
        } else {
            None
        };
        read.commit().await?;
        pool.close().await;
        Ok(Some(RaSavedPublicSetGroups {
            route,
            achievement_groups,
        }))
    }
}

async fn read_groups(
    read: &mut SqliteConnection,
    route: &RaSavedPublicSetRoute,
) -> Result<Option<RaPublicAchievementGroups>> {
    let game_id = i64::from(route.game_id);
    let set_id = i64::from(route.set_id);
    let stored = sqlx::query_scalar!(
        "SELECT achievement_groups FROM ra_public_set_routes WHERE game_id = ? AND set_id = ?",
        game_id,
        set_id,
    )
    .fetch_one(&mut *read)
    .await?;
    let Some(stored) = stored else {
        return Ok(None);
    };
    let invalid = || Error::InvalidStoredValue("Invalid saved Achievement Groups".into());
    let grouping: RaPublicAchievementGroups =
        serde_json::from_str(&stored).map_err(|_| invalid())?;
    let ids = read_published_ids(read, route).await?.ok_or_else(invalid)?;
    let mut remaining: HashSet<_> = ids.into_iter().collect();
    let mut group_ids = HashSet::with_capacity(grouping.groups.len());
    if grouping
        .groups
        .windows(2)
        .any(|pair| pair[0].order > pair[1].order)
        || grouping.groups.iter().any(|group| {
            !group_ids.insert(group.group_id)
                || !valid_game_title(&group.label)
                || group
                    .published_achievement_ids
                    .iter()
                    .any(|id| !remaining.remove(id))
        })
        || grouping
            .ungrouped_achievement_ids
            .iter()
            .any(|id| !remaining.remove(id))
        || !remaining.is_empty()
    {
        return Err(invalid());
    }
    Ok(Some(grouping))
}

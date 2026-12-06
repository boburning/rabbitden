#[cfg(feature = "ra-public-html")]
use super::ra_catalog::{capture_updates, inspect_ra_public_game_set_page, parse_capture_time};
use crate::{
    Error, Library, LibraryLocation, RaChecklistPreview, RaChecklistReference, Result,
    backup::file_error,
    schema::{self, BACKUP_APPLICATION_ID},
};
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
};

#[cfg(feature = "ra-public-html")]
use std::path::Path;

mod content_advisories;
pub use content_advisories::{
    RaPublicGameAdvisory, RaPublicGameAdvisoryKind, RaSavedArtworkAdvisory,
    RaSavedPublicSetAdvisories,
};
mod achievement_groups;
mod published_achievements;
pub use achievement_groups::{
    RaPublicAchievementGroup, RaPublicAchievementGroups, RaSavedPublicSetGroups,
};
pub use published_achievements::RaSavedPublicSetAchievements;
pub(super) use published_achievements::{read_exact_published_ids, read_exact_published_route};

const MAX_PAGE_SIZE: u16 = 100;

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPublicGameSetMembership {
    pub relationship_id: u32,
    pub set_id: u32,
    pub source_type: String,
    pub title: Option<String>,
    pub published_achievements: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaSavedPublicSetRoute {
    pub game_id: u32,
    pub set_id: u32,
    pub backing_game_id: u32,
    pub system_id: u32,
    pub game_title: String,
    pub source_url: String,
    pub captured_at: String,
    pub page_sha256: String,
    pub memberships: Vec<RaPublicGameSetMembership>,
}

impl RaSavedPublicSetRoute {
    /// Whether this capture identifies the selected set's backing game.
    pub fn has_observed_backing_game(&self) -> bool {
        // A selected page can fall back to its parent when the backing game is unavailable.
        self.backing_game_id != self.game_id
            || self
                .memberships
                .iter()
                .any(|member| member.source_type == "core")
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaChecklistSavedSetRoute {
    pub game_id: u32,
    pub set_id: u32,
    pub evidence: Option<RaSavedPublicSetRoute>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaChecklistPageSetRoute {
    pub page_index: u16,
    pub status: RaChecklistPageSetRouteStatus,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RaChecklistPageSetRouteStatus {
    Saved {
        backing_game_id: u32,
        captured_at: String,
    },
    NoSavedRoute,
    AmbiguousGroup,
}

#[cfg(feature = "ra-public-html")]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPublicSetRouteImport {
    pub updated: bool,
    pub route: RaSavedPublicSetRoute,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPublicSetRoutePage {
    pub backing_game_id: u32,
    pub routes: Vec<RaSavedPublicSetRoute>,
    pub next_cursor: Option<String>,
}

#[derive(Deserialize, Serialize)]
struct Cursor {
    backing_game_id: u32,
    game_id: u32,
    set_id: u32,
}

impl LibraryLocation {
    /// Find saved public evidence for the checklist's distinct parent and set pairs.
    pub async fn preview_saved_checklist_set_routes(
        &self,
        preview: &RaChecklistPreview,
    ) -> Result<Vec<RaChecklistSavedSetRoute>> {
        let mut seen = HashSet::new();
        let pairs: Vec<_> = preview
            .groups
            .iter()
            .flat_map(|group| &group.references)
            .filter_map(|reference| match reference {
                RaChecklistReference::GameSet { game_id, set_id } => Some((*game_id, *set_id)),
                _ => None,
            })
            .filter(|pair| seen.insert(*pair))
            .collect();
        self.read_checklist_set_routes(pairs).await
    }

    /// Check only the distinct set references needed for the visible page.
    /// An occurrence can be ambiguous because of another parent outside the page.
    pub async fn preview_saved_checklist_set_route_page(
        &self,
        preview: &RaChecklistPreview,
        mut offset: u32,
        page_size: u16,
    ) -> Result<Vec<RaChecklistPageSetRoute>> {
        if !(1..=MAX_PAGE_SIZE).contains(&page_size) {
            return Err(Error::InvalidLibraryPage(
                "Choose a page size between 1 and 100",
            ));
        }
        let mut remaining = page_size;
        let mut references = Vec::new();
        let mut seen = HashSet::new();
        let mut pairs = Vec::new();
        for group in &preview.groups {
            let count = u32::try_from(group.references.len()).map_err(|_| {
                Error::InvalidLibraryPage("This checklist contains too many references.")
            })?;
            if offset >= count {
                offset -= count;
                continue;
            }
            let visible = group
                .references
                .iter()
                .skip(offset as usize)
                .take(remaining.into());
            let ambiguous = group.ambiguous_set_ids();
            for reference in visible {
                if let RaChecklistReference::GameSet { game_id, set_id } = *reference {
                    let pair = (game_id, set_id);
                    let conflicted = ambiguous.contains(&set_id);
                    if !conflicted && seen.insert(pair) {
                        pairs.push(pair);
                    }
                    references.push((page_size - remaining, pair, conflicted));
                }
                remaining -= 1;
            }
            offset = 0;
            if remaining == 0 {
                break;
            }
        }
        let evidence: HashMap<_, _> = self
            .read_checklist_set_routes(pairs)
            .await?
            .into_iter()
            .filter_map(|route| {
                route
                    .evidence
                    .map(|evidence| ((route.game_id, route.set_id), evidence))
            })
            .collect();
        Ok(references
            .into_iter()
            .map(|(page_index, pair, conflicted)| {
                let status = if conflicted {
                    RaChecklistPageSetRouteStatus::AmbiguousGroup
                } else if let Some(route) = evidence.get(&pair) {
                    RaChecklistPageSetRouteStatus::Saved {
                        backing_game_id: route.backing_game_id,
                        captured_at: route.captured_at.clone(),
                    }
                } else {
                    RaChecklistPageSetRouteStatus::NoSavedRoute
                };
                RaChecklistPageSetRoute { page_index, status }
            })
            .collect())
    }

    async fn read_checklist_set_routes(
        &self,
        pairs: Vec<(u32, u32)>,
    ) -> Result<Vec<RaChecklistSavedSetRoute>> {
        if pairs.is_empty() {
            return Ok(Vec::new());
        }

        let path = route_database_path(self)?;
        let pool = schema::open_read_only(&path).await?;
        let mut read = pool.begin().await?;
        if schema::application_id(&mut read).await? == BACKUP_APPLICATION_ID {
            return Err(Error::WorkspaceIsBackup(path));
        }
        let mut routes = Vec::with_capacity(pairs.len());
        for (game_id, set_id) in pairs {
            let evidence = checklist_route_evidence(&mut read, game_id, set_id).await?;
            routes.push(RaChecklistSavedSetRoute {
                game_id,
                set_id,
                evidence,
            });
        }
        read.commit().await?;
        pool.close().await;
        Ok(routes)
    }
}

pub(super) fn route_database_path(location: &LibraryLocation) -> Result<PathBuf> {
    match location {
        LibraryLocation::Channel(channel) => channel.checked_database_path(),
        LibraryLocation::Explicit(path) => {
            std::fs::canonicalize(path).map_err(|error| file_error(path, error))
        }
    }
}

pub(super) async fn checklist_route_evidence(
    connection: &mut SqliteConnection,
    game_id: u32,
    set_id: u32,
) -> Result<Option<RaSavedPublicSetRoute>> {
    Ok(read_route(connection, game_id, set_id)
        .await?
        .filter(|route| {
            let has_non_core = route
                .memberships
                .iter()
                .any(|member| member.source_type != "core");
            has_non_core && route.has_observed_backing_game()
        }))
}

impl Library {
    #[cfg(feature = "ra-public-html")]
    /// Save the parent/set relationship described by a public selected-set page.
    pub async fn import_ra_public_set_route(
        &self,
        path: impl AsRef<Path>,
        captured_at: &str,
    ) -> Result<RaPublicSetRouteImport> {
        let overview = inspect_ra_public_game_set_page(path, captured_at).await?;
        let observed_at = parse_capture_time(&overview.game.captured_at)?;
        let published_achievement_ids = overview
            .published_achievement_ids
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;
        let achievement_groups = overview
            .achievement_groups
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;
        let updated_route = RaSavedPublicSetRoute {
            game_id: overview.game.game_id,
            set_id: overview.selected_set_id,
            backing_game_id: overview.backing_game_id,
            system_id: overview.game.system_id,
            game_title: overview.game.title,
            source_url: overview.game.source_url,
            captured_at: overview.game.captured_at,
            page_sha256: overview.game.page_sha256,
            memberships: overview
                .game
                .selectable_sets
                .into_iter()
                .filter(|membership| membership.set_id == overview.selected_set_id)
                .collect(),
        };
        let advisories = &overview.game.advisories;
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let previous = read_route(&mut write, updated_route.game_id, updated_route.set_id).await?;
        let mut updated = capture_updates(
            previous
                .as_ref()
                .map(|row| (row.captured_at.as_str(), row.page_sha256.as_str())),
            observed_at,
            &updated_route.page_sha256,
        )?;
        let route = if updated {
            let (mature_content_seen, photosensitivity_warning_seen) =
                content_advisories::captured_advisory_flags(&updated_route, advisories);
            let memberships = serde_json::to_string(&updated_route.memberships)?;
            let game_id = i64::from(updated_route.game_id);
            let set_id = i64::from(updated_route.set_id);
            let backing_game_id = i64::from(updated_route.backing_game_id);
            let system_id = i64::from(updated_route.system_id);
            sqlx::query!(
                "INSERT INTO ra_public_set_routes (game_id, set_id, backing_game_id, system_id,
                     game_title, source_url, captured_at, page_sha256, memberships,
                     published_achievement_ids, achievement_groups, mature_content_seen,
                     photosensitivity_warning_seen)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                 ON CONFLICT (game_id, set_id) DO UPDATE SET
                     backing_game_id = excluded.backing_game_id, system_id = excluded.system_id,
                     game_title = excluded.game_title, source_url = excluded.source_url,
                     captured_at = excluded.captured_at, page_sha256 = excluded.page_sha256,
                     memberships = excluded.memberships,
                     published_achievement_ids = excluded.published_achievement_ids,
                     achievement_groups = excluded.achievement_groups,
                     mature_content_seen = excluded.mature_content_seen,
                     photosensitivity_warning_seen = excluded.photosensitivity_warning_seen",
                game_id,
                set_id,
                backing_game_id,
                system_id,
                updated_route.game_title,
                updated_route.source_url,
                updated_route.captured_at,
                updated_route.page_sha256,
                memberships,
                published_achievement_ids,
                achievement_groups,
                mature_content_seen,
                photosensitivity_warning_seen,
            )
            .execute(&mut *write)
            .await?;
            updated_route
        } else {
            let previous = previous.ok_or_else(|| {
                Error::InvalidStoredValue("The saved public set route is missing".into())
            })?;
            // The identical source can supply newly supported fields at its existing capture time.
            let (mature_content_seen, photosensitivity_warning_seen) =
                content_advisories::captured_advisory_flags(&previous, advisories);
            if published_achievement_ids.is_some()
                || achievement_groups.is_some()
                || mature_content_seen != 0
                || photosensitivity_warning_seen != 0
            {
                let game_id = i64::from(previous.game_id);
                let set_id = i64::from(previous.set_id);
                updated = sqlx::query!(
                    "UPDATE ra_public_set_routes SET
                       published_achievement_ids = COALESCE(published_achievement_ids, ?1),
                       achievement_groups = CASE
                         WHEN ?1 IS NOT NULL AND (published_achievement_ids IS NULL
                           OR published_achievement_ids = ?1)
                         THEN COALESCE(achievement_groups, ?2) ELSE achievement_groups END,
                       mature_content_seen = MAX(mature_content_seen, ?3),
                       photosensitivity_warning_seen = MAX(photosensitivity_warning_seen, ?4)
                     WHERE game_id = ?5 AND set_id = ?6
                       AND ((?1 IS NOT NULL AND published_achievement_ids IS NULL)
                         OR (?2 IS NOT NULL AND achievement_groups IS NULL
                             AND published_achievement_ids = ?1)
                         OR (mature_content_seen = 0 AND ?3 = 1)
                         OR (photosensitivity_warning_seen = 0 AND ?4 = 1))",
                    published_achievement_ids,
                    achievement_groups,
                    mature_content_seen,
                    photosensitivity_warning_seen,
                    game_id,
                    set_id,
                )
                .execute(&mut *write)
                .await?
                .rows_affected()
                    != 0;
            }
            previous
        };
        write.commit().await?;
        Ok(RaPublicSetRouteImport { updated, route })
    }

    /// Read a saved route by its parent game and canonical set IDs.
    pub async fn ra_public_set_route(
        &self,
        game_id: u32,
        set_id: u32,
    ) -> Result<Option<RaSavedPublicSetRoute>> {
        read_route(&mut *self.pool.acquire().await?, game_id, set_id).await
    }

    /// Page the currently saved routes sharing a backing game.
    pub async fn ra_public_set_routes_for_backing_game(
        &self,
        backing_game_id: u32,
        page_size: u16,
        cursor: Option<&str>,
    ) -> Result<RaPublicSetRoutePage> {
        if backing_game_id == 0 || !(1..=MAX_PAGE_SIZE).contains(&page_size) {
            return Err(Error::InvalidLibraryPage(
                "Choose a backing game ID and a page size between 1 and 100",
            ));
        }
        let invalid = || Error::InvalidLibraryPage("The public set route cursor is invalid");
        let (after_game, after_set) = if let Some(cursor) = cursor {
            if cursor.len() > 256 {
                return Err(invalid());
            }
            let cursor: Cursor = serde_json::from_str(cursor).map_err(|_| invalid())?;
            if cursor.backing_game_id != backing_game_id
                || cursor.game_id == 0
                || cursor.set_id == 0
            {
                return Err(invalid());
            }
            (i64::from(cursor.game_id), i64::from(cursor.set_id))
        } else {
            (0, 0)
        };
        let database_id = i64::from(backing_game_id);
        let fetch_limit = i64::from(page_size) + 1;
        let mut rows = sqlx::query_as!(
            StoredRoute,
            "SELECT game_id, set_id, backing_game_id, system_id, game_title, source_url,
                 captured_at, page_sha256, memberships
             FROM ra_public_set_routes WHERE backing_game_id = ? AND (game_id, set_id) > (?, ?)
             ORDER BY game_id, set_id LIMIT ?",
            database_id,
            after_game,
            after_set,
            fetch_limit
        )
        .fetch_all(&self.pool)
        .await?;
        let next_cursor = if rows.len() > usize::from(page_size) {
            rows.truncate(usize::from(page_size));
            rows.last()
                .map(|last| {
                    serde_json::to_string(&Cursor {
                        backing_game_id,
                        game_id: last.game_id as u32,
                        set_id: last.set_id as u32,
                    })
                })
                .transpose()?
        } else {
            None
        };
        let routes = rows
            .into_iter()
            .map(RaSavedPublicSetRoute::try_from)
            .collect::<Result<_>>()?;
        Ok(RaPublicSetRoutePage {
            backing_game_id,
            routes,
            next_cursor,
        })
    }
}

struct StoredRoute {
    game_id: i64,
    set_id: i64,
    backing_game_id: i64,
    system_id: i64,
    game_title: String,
    source_url: String,
    captured_at: String,
    page_sha256: String,
    memberships: String,
}

impl TryFrom<StoredRoute> for RaSavedPublicSetRoute {
    type Error = Error;

    fn try_from(row: StoredRoute) -> Result<Self> {
        Ok(Self {
            game_id: row.game_id as u32,
            set_id: row.set_id as u32,
            backing_game_id: row.backing_game_id as u32,
            system_id: row.system_id as u32,
            game_title: row.game_title,
            source_url: row.source_url,
            captured_at: row.captured_at,
            page_sha256: row.page_sha256,
            memberships: serde_json::from_str(&row.memberships)?,
        })
    }
}

async fn read_route(
    connection: &mut SqliteConnection,
    game_id: u32,
    set_id: u32,
) -> Result<Option<RaSavedPublicSetRoute>> {
    let game_id = i64::from(game_id);
    let set_id = i64::from(set_id);
    let route = sqlx::query_as!(
        StoredRoute,
        "SELECT game_id, set_id, backing_game_id, system_id, game_title, source_url,
             captured_at, page_sha256, memberships
         FROM ra_public_set_routes WHERE game_id = ? AND set_id = ?",
        game_id,
        set_id
    )
    .fetch_optional(connection)
    .await?;
    route.map(RaSavedPublicSetRoute::try_from).transpose()
}

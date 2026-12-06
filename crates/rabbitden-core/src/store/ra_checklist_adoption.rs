use super::ra_library_shelves::{
    SHELF_ARCHIVE_SCHEMA_VERSION, insert_shelf, normalize_shelf_id, read_active_shelf, read_shelf,
    validated_shelf_name,
};
use super::ra_public_set_routes::checklist_route_evidence;
use crate::{
    Error, Library, LibraryLocation, RaChecklistGroup, RaChecklistKind, RaChecklistPreview,
    RaChecklistReference, RaLibraryShelf, Result, backup::file_error, preview_ra_checklist, schema,
};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::SqliteConnection;
use std::{
    collections::{HashMap, HashSet, hash_map::Entry},
    num::NonZeroU32,
    path::PathBuf,
};

mod reading_reference;
pub use reading_reference::RaChecklistReadingReference;
mod revisions;
mod source_page;
pub use revisions::RaGameChecklistRevisionAdoption;
use revisions::{CHECKLIST_REVISION_SCHEMA_VERSION, read_checklist_pin};
pub use source_page::RaChecklistSourcePage;

const CHECKLIST_ADOPTION_SCHEMA_VERSION: i64 = 55;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaAdoptedGameChecklist {
    pub shelf: RaLibraryShelf,
    pub revision: NonZeroU32,
    pub source_url: String,
    pub adopted_at: String,
    pub contents: RaAdoptedChecklistContents,
}

/// A fixed record of the submitted definition and what was available at adoption.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaAdoptedChecklistContents {
    pub target_account: String,
    pub groups: Vec<RaAdoptedChecklistGroup>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct RaAdoptedChecklistGroup {
    pub heading: Option<String>,
    pub entries: Vec<RaAdoptedChecklistEntry>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaAdoptedChecklistEntry {
    pub reference: RaChecklistReference,
    pub verified_set: Option<RaAdoptedChecklistSet>,
    pub initial_shelf_game_id: Option<u32>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaAdoptedChecklistSet {
    pub backing_game_id: u32,
    pub source_url: String,
    pub captured_at: String,
    pub page_sha256: String,
}

/// Compare two public definitions without moving the shelf's pin.
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaGameChecklistComparison {
    pub pinned_revision: NonZeroU32,
    pub pinned_revision_token: String,
    pub pinned: RaChecklistPreview,
    pub candidate: RaChecklistPreview,
    pub target_account_changed: bool,
    pub ordered_groups_changed: bool,
    pub added_references: Vec<RaChecklistReference>,
    pub absent_references: Vec<RaChecklistReference>,
}

#[derive(Debug)]
struct StoredAdoption {
    shelf_id: String,
    source_url: String,
    adopted_at: String,
    contents: String,
}

impl Library {
    /// Create a shelf and pin a game checklist. Repeating the same import returns its existing pin.
    pub async fn adopt_ra_game_checklist(
        &self,
        name: &str,
        link: &str,
    ) -> Result<RaAdoptedGameChecklist> {
        self.adopt_ra_game_checklist_with_archive_state(name, link)
            .await
            .map(|(adoption, _)| adoption)
    }

    /// Return the saved adoption and whether the shelf is archived in the same transaction.
    pub async fn adopt_ra_game_checklist_with_archive_state(
        &self,
        name: &str,
        link: &str,
    ) -> Result<(RaAdoptedGameChecklist, bool)> {
        let name = validated_shelf_name(name)?;
        let preview = preview_game_checklist(link)?;

        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let existing = sqlx::query_as!(
            StoredAdoption,
            "SELECT shelf_id, source_url, adopted_at, contents FROM ra_game_checklist_adoptions
             WHERE name_at_adoption = ? AND source_url = ?",
            name,
            preview.source_url
        )
        .fetch_optional(&mut *write)
        .await?;
        if let Some(existing) = existing {
            let shelf = read_shelf(&mut write, &existing.shelf_id).await?;
            let archived = sqlx::query_scalar!(
                "SELECT archived FROM ra_library_shelves WHERE shelf_id = ?",
                existing.shelf_id,
            )
            .fetch_one(&mut *write)
            .await?
                != 0;
            let adoption = existing.into_adoption(shelf, NonZeroU32::MIN)?;
            write.commit().await?;
            return Ok((adoption, archived));
        }

        let (contents, members) =
            resolve_checklist_contents(&mut write, preview.target_account, preview.groups, None)
                .await?;
        let members = serde_json::to_string(&members)?;
        let serialized = serde_json::to_string(&contents)?;
        let adopted_at = format!("{:.9}", Timestamp::now());
        let shelf = insert_shelf(&mut write, name).await?;
        sqlx::query!(
            "INSERT INTO ra_library_shelf_games (shelf_id, game_id, position)
             SELECT ?, value, key + 1 FROM json_each(?)",
            shelf.shelf_id,
            members
        )
        .execute(&mut *write)
        .await?;
        sqlx::query!(
            "INSERT INTO ra_game_checklist_adoptions
                (shelf_id, name_at_adoption, source_url, adopted_at, contents)
             VALUES (?, ?, ?, ?, ?)",
            shelf.shelf_id,
            name,
            preview.source_url,
            adopted_at,
            serialized
        )
        .execute(&mut *write)
        .await?;
        write.commit().await?;
        Ok((
            RaAdoptedGameChecklist {
                shelf,
                revision: NonZeroU32::MIN,
                source_url: preview.source_url,
                adopted_at,
                contents,
            },
            false,
        ))
    }

    /// Read the current pin or one earlier public revision.
    pub async fn ra_library_shelf_checklist_source(
        &self,
        shelf_id: &str,
        revision: Option<NonZeroU32>,
    ) -> Result<Option<RaAdoptedGameChecklist>> {
        let shelf_id = normalize_shelf_id(shelf_id)?;
        let mut read = self.pool.begin().await?;
        let shelf = read_shelf(&mut read, &shelf_id).await?;
        let stored = read_checklist_pin(&mut read, &shelf_id, revision, true).await?;
        read.commit().await?;
        stored
            .map(|(record, revision)| record.into_adoption(shelf, revision))
            .transpose()
    }
}

impl LibraryLocation {
    /// Compare the pinned source with a proposed game checklist link.
    pub async fn compare_ra_library_shelf_checklist(
        &self,
        shelf_id: &str,
        link: &str,
    ) -> Result<Option<RaGameChecklistComparison>> {
        self.compare_shelf_checklist(shelf_id, link, false).await
    }

    /// Compare a proposed checklist for a shelf that is still active.
    pub async fn compare_active_ra_library_shelf_checklist(
        &self,
        shelf_id: &str,
        link: &str,
    ) -> Result<Option<RaGameChecklistComparison>> {
        self.compare_shelf_checklist(shelf_id, link, true).await
    }

    async fn compare_shelf_checklist(
        &self,
        shelf_id: &str,
        link: &str,
        active_only: bool,
    ) -> Result<Option<RaGameChecklistComparison>> {
        let candidate = preview_game_checklist(link)?;
        let shelf_id = normalize_shelf_id(shelf_id)?;
        let path = existing_workspace_database_path(self)?;
        let pool = schema::open_read_only(&path).await?;
        let mut read = pool.begin().await?;
        let (version, _) = schema::inspect_workspace_version(&mut read, &path).await?;
        if version < CHECKLIST_ADOPTION_SCHEMA_VERSION {
            return Err(Error::InvalidWorkspaceSchema(
                "This workspace predates checklist adoption. Choose a workspace with a pinned checklist.",
            ));
        }
        if active_only && version >= SHELF_ARCHIVE_SCHEMA_VERSION {
            read_active_shelf(&mut read, &shelf_id).await?;
        } else {
            read_shelf(&mut read, &shelf_id).await?;
        }
        let stored = read_checklist_pin(
            &mut read,
            &shelf_id,
            None,
            version >= CHECKLIST_REVISION_SCHEMA_VERSION,
        )
        .await?;
        read.commit().await?;
        pool.close().await;
        let Some((stored, pinned_revision)) = stored else {
            return Ok(None);
        };
        let contents = stored.contents()?;
        let pinned_revision_token = checklist_revision_token(pinned_revision, &stored.source_url);
        let pinned = RaChecklistPreview {
            kind: RaChecklistKind::Game,
            source_url: stored.source_url,
            target_account: contents.target_account,
            groups: contents
                .groups
                .into_iter()
                .map(|group| RaChecklistGroup {
                    heading: group.heading,
                    references: group
                        .entries
                        .into_iter()
                        .map(|entry| entry.reference)
                        .collect(),
                })
                .collect(),
        };
        Ok(Some(RaGameChecklistComparison {
            pinned_revision,
            pinned_revision_token,
            target_account_changed: pinned.target_account != candidate.target_account,
            ordered_groups_changed: pinned.groups != candidate.groups,
            added_references: extra_references(&candidate.groups, &pinned.groups),
            absent_references: extra_references(&pinned.groups, &candidate.groups),
            pinned,
            candidate,
        }))
    }
}

fn checklist_revision_token(revision: NonZeroU32, source_url: &str) -> String {
    hex::encode(Sha256::digest(format!("{revision}\n{source_url}")))
}

fn existing_workspace_database_path(location: &LibraryLocation) -> Result<PathBuf> {
    match location {
        LibraryLocation::Channel(channel) => channel.checked_database_path(),
        LibraryLocation::Explicit(path) => {
            std::fs::canonicalize(path).map_err(|error| file_error(path, error))
        }
    }
}

async fn read_checklist_source(
    read: &mut SqliteConnection,
    shelf_id: &str,
) -> Result<Option<StoredAdoption>> {
    Ok(sqlx::query_as!(
        StoredAdoption,
        "SELECT shelf_id, source_url, adopted_at, contents FROM ra_game_checklist_adoptions
             WHERE shelf_id = ?",
        shelf_id
    )
    .fetch_optional(read)
    .await?)
}

fn preview_game_checklist(link: &str) -> Result<RaChecklistPreview> {
    let preview = preview_ra_checklist(link)?;
    if preview.kind != RaChecklistKind::Game {
        return Err(Error::InvalidRaChecklistLink(
            "Choose a game checklist link",
        ));
    }
    Ok(preview)
}

fn extra_references(
    groups: &[RaChecklistGroup],
    baseline: &[RaChecklistGroup],
) -> Vec<RaChecklistReference> {
    let mut remaining = HashMap::new();
    for reference in baseline.iter().flat_map(|group| &group.references) {
        *remaining.entry(reference).or_insert(0_usize) += 1;
    }
    let mut extra = Vec::new();
    for reference in groups.iter().flat_map(|group| &group.references) {
        match remaining.get_mut(reference) {
            Some(count) if *count > 0 => *count -= 1,
            _ => extra.push(reference.clone()),
        }
    }
    extra
}

impl StoredAdoption {
    fn contents(&self) -> Result<RaAdoptedChecklistContents> {
        serde_json::from_str(&self.contents).map_err(|_| {
            Error::InvalidStoredValue("The shelf's saved checklist source cannot be read".into())
        })
    }

    fn into_adoption(
        self,
        shelf: RaLibraryShelf,
        revision: NonZeroU32,
    ) -> Result<RaAdoptedGameChecklist> {
        let contents = self.contents()?;
        Ok(RaAdoptedGameChecklist {
            shelf,
            revision,
            source_url: self.source_url,
            adopted_at: self.adopted_at,
            contents,
        })
    }
}

impl RaAdoptedChecklistEntry {
    fn candidate_game_id(&self) -> Option<u32> {
        match self.reference {
            RaChecklistReference::Game { game_id } => Some(game_id),
            RaChecklistReference::GameSet { .. } => {
                self.verified_set.as_ref().map(|set| set.backing_game_id)
            }
            RaChecklistReference::Achievement { .. } => None,
        }
    }
}

async fn resolve_checklist_contents(
    connection: &mut SqliteConnection,
    target_account: String,
    groups: Vec<RaChecklistGroup>,
    shelf_id: Option<&str>,
) -> Result<(RaAdoptedChecklistContents, Vec<u32>)> {
    let mut groups = gather_checklist_entries(connection, groups).await?;
    let candidate_ids: HashSet<_> = groups
        .iter()
        .flat_map(|group| &group.entries)
        .filter_map(RaAdoptedChecklistEntry::candidate_game_id)
        .collect();
    let candidate_ids = serde_json::to_string(&candidate_ids)?;
    let available: HashSet<_> = sqlx::query_scalar!(
        r#"SELECT games.game_id AS "game_id!: u32" FROM json_each(?) AS selected
           JOIN ra_library_game_membership AS games ON games.game_id = selected.value
           WHERE games.removed_at IS NULL AND NOT EXISTS (
               SELECT 1 FROM ra_library_shelf_games AS shelf
               WHERE shelf.shelf_id = ? AND shelf.game_id = games.game_id AND shelf.removed_at IS NOT NULL
           )"#,
        candidate_ids,
        shelf_id,
    )
    .fetch_all(connection)
    .await?
    .into_iter()
    .collect();

    let mut members = Vec::new();
    let mut seen = HashSet::new();
    for entry in groups.iter_mut().flat_map(|group| &mut group.entries) {
        entry.initial_shelf_game_id = entry
            .candidate_game_id()
            .filter(|id| available.contains(id));
        if let Some(game_id) = entry.initial_shelf_game_id.filter(|id| seen.insert(*id)) {
            members.push(game_id);
        }
    }
    Ok((
        RaAdoptedChecklistContents {
            target_account,
            groups,
        },
        members,
    ))
}

async fn gather_checklist_entries(
    connection: &mut SqliteConnection,
    groups: Vec<RaChecklistGroup>,
) -> Result<Vec<RaAdoptedChecklistGroup>> {
    let mut result = Vec::with_capacity(groups.len());
    let mut evidence = HashMap::new();
    for group in groups {
        let ambiguous = group.ambiguous_set_ids();
        let mut entries = Vec::with_capacity(group.references.len());
        for reference in group.references {
            let verified_set = match reference {
                RaChecklistReference::GameSet { game_id, set_id }
                    if !ambiguous.contains(&set_id) =>
                {
                    let stored = match evidence.entry((game_id, set_id)) {
                        Entry::Occupied(value) => value.into_mut(),
                        Entry::Vacant(value) => value.insert(
                            checklist_route_evidence(connection, game_id, set_id)
                                .await?
                                .map(|route| RaAdoptedChecklistSet {
                                    backing_game_id: route.backing_game_id,
                                    source_url: route.source_url,
                                    captured_at: route.captured_at,
                                    page_sha256: route.page_sha256,
                                }),
                        ),
                    };
                    stored.clone()
                }
                _ => None,
            };
            entries.push(RaAdoptedChecklistEntry {
                reference,
                verified_set,
                initial_shelf_game_id: None,
            });
        }
        result.push(RaAdoptedChecklistGroup {
            heading: group.heading,
            entries,
        });
    }
    Ok(result)
}

use super::{
    CHECKLIST_ADOPTION_SCHEMA_VERSION, CHECKLIST_REVISION_SCHEMA_VERSION,
    existing_workspace_database_path, normalize_shelf_id, read_checklist_pin, read_shelf,
};
use crate::store::ra_library_shelves::{SHELF_ARCHIVE_SCHEMA_VERSION, read_active_shelf};
use crate::{Error, LibraryLocation, RaChecklistReference, Result, schema};
use serde::Serialize;
use std::num::NonZeroU32;

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaChecklistSourcePage {
    pub revision: NonZeroU32,
    pub target_account: String,
    pub saved_at: String,
    pub reference_count: u32,
    pub groups: Vec<RaChecklistSourceGroup>,
    pub next_offset: Option<u32>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaChecklistSourceGroup {
    pub heading: Option<String>,
    pub first_position: u32,
    pub entries: Vec<RaChecklistSourceEntry>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaChecklistSourceEntry {
    pub reference: RaChecklistReference,
    pub backing: Option<RaChecklistSourceBacking>,
    pub included_when_saved: bool,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaChecklistSourceBacking {
    pub game_id: u32,
    pub captured_at: String,
}

impl LibraryLocation {
    /// Page the current pin or an exact previously opened revision, without changing the workspace.
    pub async fn ra_library_shelf_checklist_source_page(
        &self,
        shelf_id: &str,
        revision: Option<NonZeroU32>,
        offset: u32,
        page_size: u16,
    ) -> Result<Option<RaChecklistSourcePage>> {
        if !(1..=100).contains(&page_size) {
            return Err(Error::InvalidLibraryPage(
                "Choose a page size between 1 and 100",
            ));
        }
        let shelf_id = normalize_shelf_id(shelf_id)?;
        let path = existing_workspace_database_path(self)?;
        let pool = schema::open_read_only(&path).await?;
        let mut read = pool.begin().await?;
        let (version, _) = schema::inspect_workspace_version(&mut read, &path).await?;
        if version < CHECKLIST_ADOPTION_SCHEMA_VERSION {
            return Err(Error::InvalidWorkspaceSchema(
                "Open this workspace in RAbbitDen to update it before reading a saved checklist.",
            ));
        }
        if version >= SHELF_ARCHIVE_SCHEMA_VERSION {
            read_active_shelf(&mut read, &shelf_id).await?;
        } else {
            read_shelf(&mut read, &shelf_id).await?;
        }
        let stored = read_checklist_pin(
            &mut read,
            &shelf_id,
            revision,
            version >= CHECKLIST_REVISION_SCHEMA_VERSION,
        )
        .await?;
        read.commit().await?;
        pool.close().await;
        let Some((stored, revision)) = stored else {
            return Ok(None);
        };
        let contents = stored.contents()?;
        let mut count = 0usize;
        let offset = offset as usize;
        let end = offset.saturating_add(usize::from(page_size));
        let mut groups = Vec::new();
        for group in contents.groups {
            let first = offset.saturating_sub(count);
            let last = end.saturating_sub(count).min(group.entries.len());
            count += group.entries.len();
            if first < last {
                groups.push(RaChecklistSourceGroup {
                    heading: group.heading,
                    first_position: source_position(first + 1)?,
                    entries: group
                        .entries
                        .into_iter()
                        .skip(first)
                        .take(last - first)
                        .map(|entry| RaChecklistSourceEntry {
                            reference: entry.reference,
                            backing: entry.verified_set.map(|backing| RaChecklistSourceBacking {
                                game_id: backing.backing_game_id,
                                captured_at: backing.captured_at,
                            }),
                            included_when_saved: entry.initial_shelf_game_id.is_some(),
                        })
                        .collect(),
                });
            }
        }
        Ok(Some(RaChecklistSourcePage {
            revision,
            target_account: contents.target_account,
            saved_at: stored.adopted_at,
            reference_count: source_position(count)?,
            groups,
            next_offset: (end < count).then(|| source_position(end)).transpose()?,
        }))
    }
}

fn source_position(position: usize) -> Result<u32> {
    u32::try_from(position)
        .map_err(|_| Error::InvalidStoredValue("Too many saved checklist references".into()))
}

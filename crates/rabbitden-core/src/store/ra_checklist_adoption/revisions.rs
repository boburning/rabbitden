use super::{
    RaAdoptedGameChecklist, StoredAdoption, checklist_revision_token,
    existing_workspace_database_path, preview_game_checklist, read_checklist_source,
    resolve_checklist_contents,
};
use crate::{
    Error, Library, LibraryLocation, RaChecklistPreview, Result, schema,
    store::ra_library_shelves::{normalize_shelf_id, read_active_shelf, read_shelf},
};
use jiff::Timestamp;
use serde::Serialize;
use sqlx::SqliteConnection;
use std::num::NonZeroU32;

pub(super) const CHECKLIST_REVISION_SCHEMA_VERSION: i64 = 57;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaGameChecklistRevisionAdoption {
    pub updated: bool,
    pub added_games: u64,
    #[serde(flatten)]
    pub adoption: RaAdoptedGameChecklist,
}

struct StoredRevision {
    revision: i64,
    source_url: String,
    adopted_at: String,
    contents: String,
}

impl LibraryLocation {
    /// Adopt a reviewed definition for an existing shelf without changing its personal edits.
    pub async fn adopt_ra_game_checklist_revision(
        &self,
        shelf_id: &str,
        link: &str,
        reviewed_token: &str,
    ) -> Result<RaGameChecklistRevisionAdoption> {
        self.adopt_shelf_checklist_revision(shelf_id, link, reviewed_token, false)
            .await
    }

    /// Adopt a reviewed source while the selected shelf is still active.
    pub async fn adopt_active_ra_game_checklist_revision(
        &self,
        shelf_id: &str,
        link: &str,
        reviewed_token: &str,
    ) -> Result<RaGameChecklistRevisionAdoption> {
        self.adopt_shelf_checklist_revision(shelf_id, link, reviewed_token, true)
            .await
    }

    async fn adopt_shelf_checklist_revision(
        &self,
        shelf_id: &str,
        link: &str,
        reviewed_token: &str,
        active_only: bool,
    ) -> Result<RaGameChecklistRevisionAdoption> {
        if reviewed_token.len() != 64
            || !reviewed_token.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return Err(Error::InvalidRaLibraryShelf(
                "Use the pinned revision token from compare-checklist",
            ));
        }
        let preview = preview_game_checklist(link)?;
        let shelf_id = normalize_shelf_id(shelf_id)?;
        let path = existing_workspace_database_path(self)?;
        schema::require_database_file(&path)?;
        let library = Library::open(path).await?;
        library
            .adopt_checklist_revision(&shelf_id, preview, reviewed_token, active_only)
            .await
    }
}

impl Library {
    async fn adopt_checklist_revision(
        &self,
        shelf_id: &str,
        preview: RaChecklistPreview,
        reviewed_token: &str,
        active_only: bool,
    ) -> Result<RaGameChecklistRevisionAdoption> {
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let shelf = if active_only {
            read_active_shelf(&mut write, shelf_id).await?
        } else {
            read_shelf(&mut write, shelf_id).await?
        };
        let (pinned, current_revision) = read_checklist_pin(&mut write, shelf_id, None, true)
            .await?
            .ok_or(Error::InvalidRaLibraryShelf(
                "This shelf has no adopted checklist source",
            ))?;
        let same_link = pinned.source_url == preview.source_url;
        let matches_current = checklist_revision_token(current_revision, &pinned.source_url)
            .eq_ignore_ascii_case(reviewed_token);
        let previous = NonZeroU32::new(current_revision.get() - 1);
        let matches_previous =
            if let Some(previous) = previous.filter(|_| same_link && !matches_current) {
                read_checklist_pin(&mut write, shelf_id, Some(previous), true)
                    .await?
                    .is_some_and(|(record, revision)| {
                        checklist_revision_token(revision, &record.source_url)
                            .eq_ignore_ascii_case(reviewed_token)
                    })
            } else {
                false
            };
        if !matches_current && !matches_previous {
            return Err(Error::InvalidRaLibraryShelf(
                "The pinned checklist changed. Compare the proposed link again before adopting it.",
            ));
        }
        if same_link {
            let adoption = pinned.into_adoption(shelf, current_revision)?;
            write.commit().await?;
            return Ok(RaGameChecklistRevisionAdoption {
                updated: false,
                added_games: 0,
                adoption,
            });
        }
        let revision = current_revision
            .checked_add(1)
            .ok_or(Error::InvalidRaLibraryShelf(
                "The checklist has reached its revision limit",
            ))?;
        let (contents, members) = resolve_checklist_contents(
            &mut write,
            preview.target_account,
            preview.groups,
            Some(shelf_id),
        )
        .await?;
        let members = serde_json::to_string(&members)?;
        let added_games = sqlx::query!(
            "INSERT INTO ra_library_shelf_games (shelf_id, game_id, position)
             SELECT ?, incoming.value,
                    COALESCE((SELECT MAX(position) FROM ra_library_shelf_games WHERE shelf_id = ?), 0)
                    + ROW_NUMBER() OVER (ORDER BY incoming.key)
             FROM json_each(?) AS incoming
             WHERE NOT EXISTS (
                 SELECT 1 FROM ra_library_shelf_games AS existing
                 WHERE existing.shelf_id = ? AND existing.game_id = incoming.value
             )",
            shelf_id,
            shelf_id,
            members,
            shelf_id,
        )
        .execute(&mut *write)
        .await?
        .rows_affected();
        let revision_number = i64::from(revision.get());
        let adopted_at = format!("{:.9}", Timestamp::now());
        let serialized = serde_json::to_string(&contents)?;
        sqlx::query!(
            "INSERT INTO ra_game_checklist_revisions (shelf_id, revision, source_url, adopted_at, contents)
             VALUES (?, ?, ?, ?, ?)",
            shelf_id,
            revision_number,
            preview.source_url,
            adopted_at,
            serialized,
        )
        .execute(&mut *write)
        .await?;
        write.commit().await?;
        Ok(RaGameChecklistRevisionAdoption {
            updated: true,
            added_games,
            adoption: RaAdoptedGameChecklist {
                shelf,
                revision,
                source_url: preview.source_url,
                adopted_at,
                contents,
            },
        })
    }
}

pub(super) async fn read_checklist_pin(
    read: &mut SqliteConnection,
    shelf_id: &str,
    requested: Option<NonZeroU32>,
    has_revision_schema: bool,
) -> Result<Option<(StoredAdoption, NonZeroU32)>> {
    let revision_one = NonZeroU32::MIN;
    if has_revision_schema && requested != Some(revision_one) {
        let upper = i64::from(requested.unwrap_or(NonZeroU32::MAX).get());
        let stored = sqlx::query_as!(
            StoredRevision,
            "SELECT revision, source_url, adopted_at, contents
             FROM ra_game_checklist_revisions WHERE shelf_id = ? AND revision <= ?
             ORDER BY revision DESC LIMIT 1",
            shelf_id,
            upper,
        )
        .fetch_optional(&mut *read)
        .await?;
        if let Some(stored) = stored {
            let revision = u32::try_from(stored.revision)
                .ok()
                .and_then(NonZeroU32::new)
                .ok_or_else(|| {
                    Error::InvalidStoredValue("Invalid game checklist revision".into())
                })?;
            if requested.is_some_and(|requested| requested != revision) {
                return Ok(None);
            }
            return Ok(Some((
                StoredAdoption {
                    shelf_id: shelf_id.to_owned(),
                    source_url: stored.source_url,
                    adopted_at: stored.adopted_at,
                    contents: stored.contents,
                },
                revision,
            )));
        }
    }
    if requested.is_some_and(|requested| requested != revision_one) {
        return Ok(None);
    }
    Ok(read_checklist_source(read, shelf_id)
        .await?
        .map(|record| (record, revision_one)))
}

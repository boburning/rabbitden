use super::ra_catalog::{RaPublicGameOverview, inspect_ra_public_game_overview, invalid};
use super::ra_public_set_routes::route_database_path;
use crate::{Error, Library, LibraryLocation, Result, schema};
use jiff::Timestamp;
use serde::Serialize;
use sqlx::SqliteConnection;
use std::{num::NonZeroU32, path::Path};

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaLibraryGameMembership {
    pub game_id: u32,
    pub system_id: u32,
    pub title: String,
    pub in_library: bool,
    pub saved_at: String,
    pub source_url: String,
    pub captured_at: String,
    pub page_sha256: String,
    pub removed_at: Option<String>,
    pub removal_id: Option<String>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaLibraryGamePage {
    pub games: Vec<RaLibraryGameMembership>,
    pub next_after_game_id: Option<u32>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RaLibraryGameUndo {
    Restored { membership: RaLibraryGameMembership },
    Unavailable,
}

impl LibraryLocation {
    /// Preview matching active Library members in an existing workspace without writing it.
    pub async fn preview_ra_library_games(
        &self,
        system_id: NonZeroU32,
        query: Option<&str>,
        after_game_id: Option<u32>,
        page_size: u16,
    ) -> Result<RaLibraryGamePage> {
        self.preview_ra_library_membership(Some(system_id), query, after_game_id, page_size)
            .await
    }

    pub(super) async fn preview_ra_library_membership(
        &self,
        system_id: Option<NonZeroU32>,
        query: Option<&str>,
        after_game_id: Option<u32>,
        page_size: u16,
    ) -> Result<RaLibraryGamePage> {
        let path = route_database_path(self)?;
        let pool = schema::open_read_only(&path).await?;
        let mut read = pool.begin().await?;
        if !schema::inspect_workspace(&mut read, &path).await? {
            return Err(Error::InvalidWorkspaceSchema(
                "Open this workspace in RAbbitDen to update it before previewing Library matches.",
            ));
        }
        let page =
            read_library_game_page(&mut read, page_size, after_game_id, query, system_id).await?;
        read.commit().await?;
        pool.close().await;
        Ok(page)
    }
}

impl Library {
    /// Read an explicit membership choice for a catalog game.
    pub async fn ra_library_game_membership(
        &self,
        game_id: u32,
    ) -> Result<Option<RaLibraryGameMembership>> {
        read_membership(&mut *self.pool.acquire().await?, game_id).await
    }

    /// Read the explicit Home choice only while its Library membership is active.
    pub async fn ra_home_game_choice(&self) -> Result<Option<RaLibraryGameMembership>> {
        let choice = sqlx::query_as!(
            StoredMembership,
            "SELECT game_id, system_id, title, saved_at, source_url, captured_at, page_sha256,
                    removed_at, removal_id
             FROM ra_library_game_membership
             WHERE game_id = (SELECT game_id FROM ra_home_game_choice WHERE singleton = 1)
               AND removed_at IS NULL"
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(choice.map(Into::into))
    }

    /// Choose an active saved game for Home, or return Home to its automatic choice.
    pub async fn set_ra_home_game_choice(
        &self,
        game_id: Option<u32>,
    ) -> Result<Option<RaLibraryGameMembership>> {
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let choice = if let Some(game_id) = game_id {
            let membership = read_membership(&mut write, game_id)
                .await?
                .filter(|membership| membership.in_library)
                .ok_or(Error::InvalidLibraryPage(
                    "This game is no longer saved in Library",
                ))?;
            let stored_game = i64::from(game_id);
            sqlx::query!(
                "INSERT INTO ra_home_game_choice (singleton, game_id) VALUES (1, ?)
                 ON CONFLICT (singleton) DO UPDATE SET game_id = excluded.game_id",
                stored_game
            )
            .execute(&mut *write)
            .await?;
            Some(membership)
        } else {
            sqlx::query!("DELETE FROM ra_home_game_choice WHERE singleton = 1")
                .execute(&mut *write)
                .await?;
            None
        };
        write.commit().await?;
        Ok(choice)
    }

    /// Search current membership before paging in canonical game ID order.
    pub async fn ra_library_games(
        &self,
        page_size: u16,
        after_game_id: Option<u32>,
        query: Option<&str>,
    ) -> Result<RaLibraryGamePage> {
        read_library_game_page(
            &mut *self.pool.acquire().await?,
            page_size,
            after_game_id,
            query,
            None,
        )
        .await
    }

    /// Save a canonical game to Library using its default public page as identity evidence.
    pub async fn save_ra_library_game(
        &self,
        game_id: u32,
        page: impl AsRef<Path>,
        captured_at: &str,
    ) -> Result<RaLibraryGameMembership> {
        let overview = inspect_ra_public_game_overview(page, captured_at).await?;
        if overview.game_id != game_id {
            return Err(invalid("The saved public page belongs to a different game"));
        }
        self.save_inspected_ra_library_game(overview).await
    }

    /// Save the game identified by a default public page chosen by the player.
    pub async fn save_ra_library_game_from_public_page(
        &self,
        page: impl AsRef<Path>,
        captured_at: &str,
    ) -> Result<RaLibraryGameMembership> {
        let overview = inspect_ra_public_game_overview(page, captured_at).await?;
        self.save_inspected_ra_library_game(overview).await
    }

    async fn save_inspected_ra_library_game(
        &self,
        overview: RaPublicGameOverview,
    ) -> Result<RaLibraryGameMembership> {
        let game_id = overview.game_id;
        let saved_at = format!("{:.9}", Timestamp::now());
        let stored_game = i64::from(game_id);
        let system_id = i64::from(overview.system_id);
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        sqlx::query!(
            "INSERT INTO ra_library_game_membership
                 (game_id, system_id, title, saved_at, source_url, captured_at, page_sha256)
             VALUES (?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (game_id) DO UPDATE SET system_id = excluded.system_id,
                 title = excluded.title, saved_at = excluded.saved_at,
                 source_url = excluded.source_url, captured_at = excluded.captured_at,
                 page_sha256 = excluded.page_sha256, removed_at = NULL, removal_id = NULL
             WHERE ra_library_game_membership.removed_at IS NOT NULL",
            stored_game,
            system_id,
            overview.title,
            saved_at,
            overview.source_url,
            overview.captured_at,
            overview.page_sha256
        )
        .execute(&mut *write)
        .await?;
        let membership = read_membership(&mut write, game_id).await?.ok_or_else(|| {
            crate::Error::InvalidStoredValue("The saved membership is missing".into())
        })?;
        write.commit().await?;
        Ok(membership)
    }

    /// Remove membership and return the receipt for this exact removal.
    pub async fn remove_ra_library_game(
        &self,
        game_id: u32,
    ) -> Result<Option<RaLibraryGameMembership>> {
        self.remove_ra_library_game_with_review(game_id, None).await
    }

    /// Remove membership only if the active choice still matches the displayed row.
    pub async fn remove_reviewed_ra_library_game(
        &self,
        game_id: u32,
        saved_at: &str,
    ) -> Result<Option<RaLibraryGameMembership>> {
        self.remove_ra_library_game_with_review(game_id, Some(saved_at))
            .await
    }

    async fn remove_ra_library_game_with_review(
        &self,
        game_id: u32,
        reviewed_saved_at: Option<&str>,
    ) -> Result<Option<RaLibraryGameMembership>> {
        let stored_game = i64::from(game_id);
        let removed_at = format!("{:.9}", Timestamp::now());
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        if let Some(saved_at) = reviewed_saved_at
            && !read_membership(&mut write, game_id)
                .await?
                .is_some_and(|current| current.in_library && current.saved_at == saved_at)
        {
            return Ok(None);
        }
        sqlx::query!(
            "UPDATE ra_library_game_membership
             SET removed_at = ?, removal_id = lower(hex(randomblob(16)))
             WHERE game_id = ? AND removed_at IS NULL",
            removed_at,
            stored_game
        )
        .execute(&mut *write)
        .await?;
        sqlx::query!(
            "DELETE FROM ra_home_game_choice WHERE game_id = ?",
            stored_game
        )
        .execute(&mut *write)
        .await?;
        let membership = read_membership(&mut write, game_id).await?;
        write.commit().await?;
        Ok(membership)
    }

    /// Restore only the removal named by the receipt. Later choices invalidate older receipts.
    pub async fn undo_ra_library_game_removal(
        &self,
        game_id: u32,
        removal_id: &str,
    ) -> Result<RaLibraryGameUndo> {
        if removal_id.len() != 32 || !removal_id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Ok(RaLibraryGameUndo::Unavailable);
        }
        let stored_game = i64::from(game_id);
        let removal_id = removal_id.to_ascii_lowercase();
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let result = sqlx::query!(
            "UPDATE ra_library_game_membership SET removed_at = NULL, removal_id = NULL
             WHERE game_id = ? AND removal_id = ?",
            stored_game,
            removal_id
        )
        .execute(&mut *write)
        .await?;
        let outcome = if result.rows_affected() == 0 {
            RaLibraryGameUndo::Unavailable
        } else {
            let membership = read_membership(&mut write, game_id).await?.ok_or_else(|| {
                crate::Error::InvalidStoredValue("The restored membership is missing".into())
            })?;
            RaLibraryGameUndo::Restored { membership }
        };
        write.commit().await?;
        Ok(outcome)
    }
}

pub(super) async fn read_library_game_page(
    connection: &mut SqliteConnection,
    page_size: u16,
    after_game_id: Option<u32>,
    query: Option<&str>,
    system_id: Option<NonZeroU32>,
) -> Result<RaLibraryGamePage> {
    if !(1..=100).contains(&page_size) || after_game_id == Some(0) {
        return Err(Error::InvalidLibraryPage(
            "Choose a page size between 1 and 100 and a positive game ID to continue",
        ));
    }
    let after = i64::from(after_game_id.unwrap_or_default());
    let limit = i64::from(page_size) + 1;
    let title = query.map(str::trim).filter(|query| !query.is_empty());
    let exact_id = title
        .and_then(|query| query.parse::<u32>().ok())
        .map(i64::from);
    let system_id = system_id.map(|id| i64::from(id.get()));
    let mut rows = sqlx::query_as!(
        StoredMembership,
        "SELECT game_id, system_id, title, saved_at, source_url, captured_at, page_sha256,
                removed_at, removal_id
         FROM ra_library_game_membership
         WHERE game_id > ? AND removed_at IS NULL
           AND (? IS NULL OR system_id = ?)
           AND (? IS NULL OR instr(lower(title), lower(?)) > 0 OR game_id = ?)
         ORDER BY game_id LIMIT ?",
        after,
        system_id,
        system_id,
        title,
        title,
        exact_id,
        limit
    )
    .fetch_all(connection)
    .await?;
    let page_size = usize::from(page_size);
    let next_after_game_id = if rows.len() > page_size {
        rows.truncate(page_size);
        rows.last().map(|row| row.game_id as u32)
    } else {
        None
    };
    Ok(RaLibraryGamePage {
        games: rows.into_iter().map(Into::into).collect(),
        next_after_game_id,
    })
}

pub(super) async fn read_membership(
    connection: &mut SqliteConnection,
    game_id: u32,
) -> Result<Option<RaLibraryGameMembership>> {
    let stored_game = i64::from(game_id);
    let saved = sqlx::query_as!(
        StoredMembership,
        "SELECT game_id, system_id, title, saved_at, source_url, captured_at, page_sha256,
                removed_at, removal_id
         FROM ra_library_game_membership WHERE game_id = ?",
        stored_game
    )
    .fetch_optional(connection)
    .await?;
    Ok(saved.map(Into::into))
}

struct StoredMembership {
    game_id: i64,
    system_id: i64,
    title: String,
    saved_at: String,
    source_url: String,
    captured_at: String,
    page_sha256: String,
    removed_at: Option<String>,
    removal_id: Option<String>,
}

impl From<StoredMembership> for RaLibraryGameMembership {
    fn from(saved: StoredMembership) -> Self {
        Self {
            game_id: saved.game_id as u32,
            system_id: saved.system_id as u32,
            title: saved.title,
            in_library: saved.removed_at.is_none(),
            saved_at: saved.saved_at,
            source_url: saved.source_url,
            captured_at: saved.captured_at,
            page_sha256: saved.page_sha256,
            removed_at: saved.removed_at,
            removal_id: saved.removal_id,
        }
    }
}

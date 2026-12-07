use super::{
    ra_library_game_membership::read_library_game_page,
    ra_library_shelves::{normalize_shelf_id, validated_shelf_name},
    ra_public_set_routes::route_database_path,
};
use crate::{
    Error, LibraryLocation, RaLibraryGameMembership, RaLibraryGamePage, Result, backup::file_error,
    schema,
};
use serde::Serialize;
use sqlx::{Sqlite, SqliteConnection, Transaction};
use std::num::NonZeroU32;

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaSmartLibraryShelf {
    pub shelf_id: String,
    pub revision: String,
    pub name: String,
    pub system_id: Option<NonZeroU32>,
    pub query: Option<String>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaSmartLibraryShelfPage {
    pub shelves: Vec<RaSmartLibraryShelf>,
    pub next_after_shelf_id: Option<String>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaSmartLibraryShelfMatches {
    pub shelf: RaSmartLibraryShelf,
    pub games: Vec<RaLibraryGameMembership>,
    pub next_cursor: Option<String>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RaSmartLibraryShelfEdit {
    Saved { shelf: RaSmartLibraryShelf },
    Changed { shelf: RaSmartLibraryShelf },
}

impl LibraryLocation {
    /// Save a named search over current Library membership.
    pub async fn create_ra_smart_library_shelf(
        &self,
        name: &str,
        system_id: Option<NonZeroU32>,
        query: Option<&str>,
    ) -> Result<RaSmartLibraryShelf> {
        let name = validated_shelf_name(name)?;
        let query = validated_query(query)?;
        let system_id = system_id.map(|id| i64::from(id.get()));
        let library = self.open().await?;
        let shelf = sqlx::query_as!(
            StoredShelf,
            "INSERT INTO ra_smart_library_shelves (shelf_id, revision, name, system_id, query)
             VALUES (lower(hex(randomblob(16))), lower(hex(randomblob(16))), ?, ?, ?)
             RETURNING shelf_id, revision, name, system_id, query",
            name,
            system_id,
            query,
        )
        .fetch_one(&library.pool)
        .await?;
        shelf.try_into()
    }

    /// Replace one existing shelf's name and rules after comparing the version the player saw.
    pub async fn edit_ra_smart_library_shelf(
        &self,
        shelf_id: &str,
        expected_revision: &str,
        name: &str,
        system: Option<NonZeroU32>,
        query: Option<&str>,
    ) -> Result<RaSmartLibraryShelfEdit> {
        let shelf_id = normalize_shelf_id(shelf_id)?;
        let expected_revision = normalize_shelf_id(expected_revision).map_err(|_| {
            Error::InvalidRaLibraryShelf(
                "Use the current smart shelf revision shown by list or matches",
            )
        })?;
        let name = validated_shelf_name(name)?;
        let query = validated_query(query)?;
        let path = route_database_path(self)?;
        std::fs::metadata(&path).map_err(|error| file_error(&path, error))?;
        let library = self.open().await?;
        let mut write = library.pool.begin_with("BEGIN IMMEDIATE").await?;
        let current = read_shelf(&mut write, &shelf_id).await?;
        if current.revision != expected_revision {
            return Ok(RaSmartLibraryShelfEdit::Changed { shelf: current });
        }
        if current.name == name && current.system_id == system && current.query.as_deref() == query
        {
            return Ok(RaSmartLibraryShelfEdit::Saved { shelf: current });
        }
        let system_id = system.map(|id| i64::from(id.get()));
        let shelf = sqlx::query_as!(
            StoredShelf,
            "UPDATE ra_smart_library_shelves
             SET revision = lower(hex(randomblob(16))), name = ?, system_id = ?, query = ?
             WHERE shelf_id = ?
             RETURNING shelf_id, revision, name, system_id, query",
            name,
            system_id,
            query,
            shelf_id,
        )
        .fetch_one(&mut *write)
        .await?
        .try_into()?;
        write.commit().await?;
        Ok(RaSmartLibraryShelfEdit::Saved { shelf })
    }

    /// Preview current membership for an unsaved rule without altering the workspace.
    pub async fn preview_ra_smart_shelf_rule(
        &self,
        system_id: Option<NonZeroU32>,
        query: Option<&str>,
        after_game_id: Option<u32>,
        limit: u16,
    ) -> Result<RaLibraryGamePage> {
        self.preview_ra_library_membership(system_id, validated_query(query)?, after_game_id, limit)
            .await
    }

    /// List saved queries by stable shelf ID.
    pub async fn ra_smart_library_shelves(
        &self,
        after: Option<&str>,
        limit: u16,
    ) -> Result<RaSmartLibraryShelfPage> {
        validate_limit(limit)?;
        let after = after
            .map(normalize_shelf_id)
            .transpose()?
            .unwrap_or_default();
        let fetch_limit = i64::from(limit) + 1;
        let mut read = self.open_smart_library_shelves().await?;
        let mut rows = sqlx::query_as!(
            StoredShelf,
            "SELECT shelf_id, revision, name, system_id, query FROM ra_smart_library_shelves
             WHERE shelf_id > ? ORDER BY shelf_id LIMIT ?",
            after,
            fetch_limit,
        )
        .fetch_all(&mut *read)
        .await?;
        read.commit().await?;
        let next_after_shelf_id = if rows.len() > usize::from(limit) {
            rows.pop();
            rows.last().map(|row| row.shelf_id.clone())
        } else {
            None
        };
        let shelves = rows
            .into_iter()
            .map(TryInto::try_into)
            .collect::<Result<_>>()?;
        Ok(RaSmartLibraryShelfPage {
            shelves,
            next_after_shelf_id,
        })
    }

    /// Evaluate a saved query against the current active membership in one read snapshot.
    pub async fn ra_smart_library_shelf_matches(
        &self,
        shelf_id: &str,
        cursor: Option<&str>,
        limit: u16,
    ) -> Result<RaSmartLibraryShelfMatches> {
        validate_limit(limit)?;
        let shelf_id = normalize_shelf_id(shelf_id)?;
        let mut read = self.open_smart_library_shelves().await?;
        let shelf = read_shelf(&mut read, &shelf_id).await?;
        let scope = format!("{}:{}", shelf.shelf_id, shelf.revision);
        let after = cursor
            .map(|cursor| {
                cursor
                    .rsplit_once(':')
                    .filter(|(actual, _)| *actual == scope)
                    .and_then(|(_, id)| id.parse::<NonZeroU32>().ok())
                    .map(NonZeroU32::get)
                    .ok_or(Error::InvalidLibraryPage(
                        "The smart shelf or its rules changed. Start at the first page",
                    ))
            })
            .transpose()?;
        let page = read_library_game_page(
            &mut read,
            limit,
            after,
            shelf.query.as_deref(),
            shelf.system_id,
        )
        .await?;
        read.commit().await?;
        Ok(RaSmartLibraryShelfMatches {
            shelf,
            games: page.games,
            next_cursor: page.next_after_game_id.map(|id| format!("{scope}:{id}")),
        })
    }

    async fn open_smart_library_shelves(&self) -> Result<Transaction<'static, Sqlite>> {
        let path = route_database_path(self)?;
        let pool = schema::open_read_only(&path).await?;
        let mut read = pool.begin().await?;
        if !schema::inspect_workspace(&mut read, &path).await? {
            return Err(Error::InvalidWorkspaceSchema(
                "Open this workspace in RAbbitDen to update it before reading smart shelves.",
            ));
        }
        Ok(read)
    }
}

fn validated_query(query: Option<&str>) -> Result<Option<&str>> {
    let query = query.map(str::trim).filter(|text| !text.is_empty());
    if query.is_some_and(|text| text.chars().count() > 256 || text.chars().any(char::is_control)) {
        return Err(Error::InvalidRaLibraryShelf(
            "Use a search term of up to 256 characters without control characters",
        ));
    }
    Ok(query)
}

fn validate_limit(limit: u16) -> Result<()> {
    if !(1..=100).contains(&limit) {
        return Err(Error::InvalidLibraryPage(
            "Choose a page size between 1 and 100",
        ));
    }
    Ok(())
}

async fn read_shelf(
    connection: &mut SqliteConnection,
    shelf_id: &str,
) -> Result<RaSmartLibraryShelf> {
    sqlx::query_as!(
        StoredShelf,
        "SELECT shelf_id, revision, name, system_id, query FROM ra_smart_library_shelves
         WHERE shelf_id = ?",
        shelf_id,
    )
    .fetch_optional(connection)
    .await?
    .ok_or(Error::InvalidRaLibraryShelf(
        "This smart shelf could not be found in the selected workspace",
    ))?
    .try_into()
}

struct StoredShelf {
    shelf_id: String,
    revision: String,
    name: String,
    system_id: Option<i64>,
    query: Option<String>,
}

impl TryFrom<StoredShelf> for RaSmartLibraryShelf {
    type Error = Error;

    fn try_from(stored: StoredShelf) -> Result<Self> {
        let system_id = stored
            .system_id
            .map(|id| {
                u32::try_from(id)
                    .ok()
                    .and_then(NonZeroU32::new)
                    .ok_or_else(|| {
                        Error::InvalidStoredValue("Invalid smart shelf system ID".into())
                    })
            })
            .transpose()?;
        Ok(Self {
            shelf_id: stored.shelf_id,
            revision: stored.revision,
            name: stored.name,
            system_id,
            query: stored.query,
        })
    }
}

use super::private_notes::{MAX_NOTES_BYTES, read_notes_file};
use crate::{Error, Library, LibraryLocation, Result, backup::file_error, schema};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use sqlx::{Sqlite, SqliteConnection, Transaction};
use std::{num::NonZeroU32, path::Path};

pub(super) const SHELF_ARCHIVE_SCHEMA_VERSION: i64 = 58;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
pub struct RaLibraryShelf {
    pub shelf_id: String,
    pub name: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
pub struct RaLibraryShelfPage {
    pub shelves: Vec<RaLibraryShelf>,
    pub next_after_shelf_id: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaLibraryShelfGame {
    pub game_id: u32,
    pub title: String,
    pub position: i64,
    pub in_library: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaLibraryShelfGamePage {
    pub shelf: RaLibraryShelf,
    pub games: Vec<RaLibraryShelfGame>,
    pub next_after_position: Option<i64>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RaLibraryShelfRename {
    Renamed { shelf: RaLibraryShelf },
    NameChanged { shelf: RaLibraryShelf },
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum RaLibraryShelfNoteSave {
    Saved,
    NotesChanged,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum RaLibraryShelfMoveDirection {
    Earlier,
    Later,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum RaLibraryShelfGameMove {
    Moved,
    Boundary,
    GameMissing,
}

struct ShelfPosition {
    game_id: i64,
    position: i64,
}

impl Library {
    /// Create an empty manual shelf with a stable workspace identity.
    pub async fn create_ra_library_shelf(&self, name: &str) -> Result<RaLibraryShelf> {
        let name = validated_shelf_name(name)?;
        insert_shelf(&mut *self.pool.acquire().await?, name).await
    }

    /// Change the name of an existing shelf while keeping its identity.
    pub async fn rename_ra_library_shelf(
        &self,
        shelf_id: &str,
        name: &str,
    ) -> Result<RaLibraryShelf> {
        let shelf_id = normalize_shelf_id(shelf_id)?;
        let name = validated_shelf_name(name)?;
        write_shelf_name(&mut *self.pool.acquire().await?, &shelf_id, name).await
    }

    /// Rename an active shelf only while its last shown name still matches.
    pub async fn rename_active_ra_library_shelf(
        &self,
        shelf_id: &str,
        expected_name: &str,
        name: &str,
    ) -> Result<RaLibraryShelfRename> {
        let shelf_id = normalize_shelf_id(shelf_id)?;
        let name = validated_shelf_name(name)?;
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let current = read_active_shelf(&mut write, &shelf_id).await?;
        if current.name != expected_name {
            return Ok(RaLibraryShelfRename::NameChanged { shelf: current });
        }
        let shelf = if current.name == name {
            current
        } else {
            write_shelf_name(&mut write, &shelf_id, name).await?
        };
        write.commit().await?;
        Ok(RaLibraryShelfRename::Renamed { shelf })
    }

    /// Read private notes for one shelf on explicit request.
    pub async fn ra_library_shelf_notes(&self, shelf_id: &str) -> Result<String> {
        let shelf_id = normalize_shelf_id(shelf_id)?;
        read_shelf_notes(&mut *self.pool.acquire().await?, &shelf_id).await
    }

    /// Read the private notes of an active shelf from one snapshot.
    pub async fn active_ra_library_shelf_notes(&self, shelf_id: &str) -> Result<String> {
        let shelf_id = normalize_shelf_id(shelf_id)?;
        let mut read = self.pool.begin().await?;
        read_active_shelf(&mut read, &shelf_id).await?;
        let notes = read_shelf_notes(&mut read, &shelf_id).await?;
        read.commit().await?;
        Ok(notes)
    }

    /// Replace private notes. An empty string clears the notes.
    pub async fn set_ra_library_shelf_notes(&self, shelf_id: &str, notes: &str) -> Result<()> {
        let shelf_id = normalize_shelf_id(shelf_id)?;
        validate_shelf_notes(notes)?;
        write_shelf_notes(&mut *self.pool.acquire().await?, &shelf_id, notes).await
    }

    /// Save notes for an active shelf only while the last read notes still match.
    pub async fn save_active_ra_library_shelf_notes(
        &self,
        shelf_id: &str,
        expected_notes: &str,
        notes: &str,
    ) -> Result<RaLibraryShelfNoteSave> {
        let shelf_id = normalize_shelf_id(shelf_id)?;
        validate_shelf_notes(notes)?;
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        read_active_shelf(&mut write, &shelf_id).await?;
        let current = read_shelf_notes(&mut write, &shelf_id).await?;
        if current != expected_notes {
            return Ok(RaLibraryShelfNoteSave::NotesChanged);
        }
        if current != notes {
            write_shelf_notes(&mut write, &shelf_id, notes).await?;
        }
        write.commit().await?;
        Ok(RaLibraryShelfNoteSave::Saved)
    }

    /// Replace private notes with the exact UTF-8 text in a chosen local file.
    pub async fn set_ra_library_shelf_notes_from_file(
        &self,
        shelf_id: &str,
        path: impl AsRef<Path>,
    ) -> Result<()> {
        let path = path.as_ref().to_owned();
        let notes = tokio::task::spawn_blocking(move || {
            read_notes_file(
                &path,
                "Shelf notes can be at most 64 KiB",
                Error::InvalidRaLibraryShelf,
            )
        })
        .await??;
        self.set_ra_library_shelf_notes(shelf_id, &notes).await
    }

    /// Archive or restore a manual shelf while retaining its contents and stable ID.
    pub async fn set_ra_library_shelf_archived(
        &self,
        shelf_id: &str,
        archived: bool,
    ) -> Result<bool> {
        let shelf_id = normalize_shelf_id(shelf_id)?;
        let archived = i64::from(archived);
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let changed = sqlx::query!(
            "UPDATE ra_library_shelves SET archived = ? WHERE shelf_id = ? AND archived != ?",
            archived,
            shelf_id,
            archived,
        )
        .execute(&mut *write)
        .await?
        .rows_affected()
            != 0;
        if !changed {
            read_shelf(&mut write, &shelf_id).await?;
        }
        write.commit().await?;
        Ok(changed)
    }

    /// Browse active or archived manual shelves using stable shelf IDs as continuation points.
    pub async fn ra_library_shelves(
        &self,
        page_size: u16,
        after_shelf_id: Option<&str>,
        archived: bool,
    ) -> Result<RaLibraryShelfPage> {
        read_shelves(
            &mut *self.pool.acquire().await?,
            page_size,
            after_shelf_id,
            archived,
        )
        .await
    }

    /// Read a shelf and one page of its active entries from the same snapshot.
    pub async fn ra_library_shelf_games(
        &self,
        shelf_id: &str,
        page_size: u16,
        after_position: Option<i64>,
    ) -> Result<RaLibraryShelfGamePage> {
        let mut read = self.pool.begin().await?;
        let page = read_shelf_games(&mut read, shelf_id, page_size, after_position, false).await?;
        read.commit().await?;
        Ok(page)
    }

    /// Append a saved Library game or restore its earlier position on this shelf.
    /// Returns whether the shelf changed.
    pub async fn add_ra_library_shelf_game(
        &self,
        shelf_id: &str,
        game_id: NonZeroU32,
    ) -> Result<bool> {
        self.add_game_to_shelf(shelf_id, game_id, false).await
    }

    /// Add a saved game while the destination shelf is still active.
    pub async fn add_ra_library_game_to_active_shelf(
        &self,
        shelf_id: &str,
        game_id: NonZeroU32,
    ) -> Result<bool> {
        self.add_game_to_shelf(shelf_id, game_id, true).await
    }

    async fn add_game_to_shelf(
        &self,
        shelf_id: &str,
        game_id: NonZeroU32,
        active_only: bool,
    ) -> Result<bool> {
        let shelf_id = normalize_shelf_id(shelf_id)?;
        let game_id = i64::from(game_id.get());
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        if active_only {
            read_active_shelf(&mut write, &shelf_id).await?;
        } else {
            read_shelf(&mut write, &shelf_id).await?;
        }
        let saved = sqlx::query_scalar!(
            r#"SELECT EXISTS (
                SELECT 1 FROM ra_library_game_membership WHERE game_id = ? AND removed_at IS NULL
            ) AS "saved!: bool""#,
            game_id
        )
        .fetch_one(&mut *write)
        .await?;
        if !saved {
            return Err(Error::InvalidRaLibraryShelf(
                "Save this game to Library before adding it to a shelf",
            ));
        }

        let changed = sqlx::query!(
            "INSERT INTO ra_library_shelf_games (shelf_id, game_id, position)
             SELECT ?, ?, coalesce(max(position), 0) + 1
             FROM ra_library_shelf_games WHERE shelf_id = ?
             ON CONFLICT (shelf_id, game_id) DO UPDATE SET removed_at = NULL, removal_id = NULL
             WHERE ra_library_shelf_games.removed_at IS NOT NULL",
            shelf_id,
            game_id,
            shelf_id
        )
        .execute(&mut *write)
        .await?
        .rows_affected();
        write.commit().await?;
        Ok(changed != 0)
    }

    /// Keep the membership decision and position after removing a game's visible entry.
    pub async fn remove_ra_library_shelf_game(
        &self,
        shelf_id: &str,
        game_id: NonZeroU32,
    ) -> Result<bool> {
        Ok(self
            .remove_game_from_shelf(shelf_id, game_id, false)
            .await?
            .is_some())
    }

    /// Remove a visible game while the shelf is still active, returning its exact removal receipt.
    pub async fn remove_ra_library_game_from_active_shelf(
        &self,
        shelf_id: &str,
        game_id: NonZeroU32,
    ) -> Result<Option<String>> {
        self.remove_game_from_shelf(shelf_id, game_id, true).await
    }

    async fn remove_game_from_shelf(
        &self,
        shelf_id: &str,
        game_id: NonZeroU32,
        active_only: bool,
    ) -> Result<Option<String>> {
        let shelf_id = normalize_shelf_id(shelf_id)?;
        let game_id = i64::from(game_id.get());
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        if active_only {
            read_active_shelf(&mut write, &shelf_id).await?;
        } else {
            read_shelf(&mut write, &shelf_id).await?;
        }
        let removed_at = format!("{:.9}", Timestamp::now());
        let removal_id = sqlx::query_scalar!(
            r#"UPDATE ra_library_shelf_games
               SET removed_at = ?, removal_id = lower(hex(randomblob(16)))
               WHERE shelf_id = ? AND game_id = ? AND removed_at IS NULL
               RETURNING removal_id AS "removal_id!""#,
            removed_at,
            shelf_id,
            game_id,
        )
        .fetch_optional(&mut *write)
        .await?;
        write.commit().await?;
        Ok(removal_id)
    }

    /// Restore the entry at its saved position only when the exact removal still matches.
    pub async fn undo_ra_library_game_removal_from_active_shelf(
        &self,
        shelf_id: &str,
        game_id: NonZeroU32,
        removal_id: &str,
    ) -> Result<bool> {
        let shelf_id = normalize_shelf_id(shelf_id)?;
        if removal_id.len() != 32 || !removal_id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Ok(false);
        }
        let game_id = i64::from(game_id.get());
        let removal_id = removal_id.to_ascii_lowercase();
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        read_active_shelf(&mut write, &shelf_id).await?;
        let changed = sqlx::query!(
            "UPDATE ra_library_shelf_games SET removed_at = NULL, removal_id = NULL
             WHERE shelf_id = ? AND game_id = ? AND removal_id = ?",
            shelf_id,
            game_id,
            removal_id,
        )
        .execute(&mut *write)
        .await?
        .rows_affected()
            != 0;
        write.commit().await?;
        Ok(changed)
    }

    /// Move a visible entry past its neighbor in one transaction.
    pub async fn move_ra_library_shelf_game(
        &self,
        shelf_id: &str,
        game_id: NonZeroU32,
        direction: RaLibraryShelfMoveDirection,
    ) -> Result<bool> {
        match self
            .move_shelf_game(shelf_id, game_id, direction, false)
            .await?
        {
            RaLibraryShelfGameMove::Moved => Ok(true),
            RaLibraryShelfGameMove::Boundary => Ok(false),
            RaLibraryShelfGameMove::GameMissing => Err(Error::InvalidRaLibraryShelf(
                "Choose an active game on this shelf",
            )),
        }
    }

    /// Move a visible entry while its shelf is still active.
    pub async fn move_active_ra_library_shelf_game(
        &self,
        shelf_id: &str,
        game_id: NonZeroU32,
        direction: RaLibraryShelfMoveDirection,
    ) -> Result<RaLibraryShelfGameMove> {
        self.move_shelf_game(shelf_id, game_id, direction, true)
            .await
    }

    async fn move_shelf_game(
        &self,
        shelf_id: &str,
        game_id: NonZeroU32,
        direction: RaLibraryShelfMoveDirection,
        active_only: bool,
    ) -> Result<RaLibraryShelfGameMove> {
        let shelf_id = normalize_shelf_id(shelf_id)?;
        let game_id = i64::from(game_id.get());
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        if active_only {
            read_active_shelf(&mut write, &shelf_id).await?;
        } else {
            read_shelf(&mut write, &shelf_id).await?;
        }
        let Some(position) = sqlx::query_scalar!(
            "SELECT position FROM ra_library_shelf_games
             WHERE shelf_id = ? AND game_id = ? AND removed_at IS NULL",
            shelf_id,
            game_id
        )
        .fetch_optional(&mut *write)
        .await?
        else {
            return Ok(RaLibraryShelfGameMove::GameMissing);
        };
        let neighbor = match direction {
            RaLibraryShelfMoveDirection::Earlier => {
                sqlx::query_as!(
                    ShelfPosition,
                    r#"SELECT game_id AS "game_id!", position AS "position!"
                     FROM ra_library_shelf_games
                     WHERE shelf_id = ? AND position < ? AND removed_at IS NULL
                     ORDER BY position DESC LIMIT 1"#,
                    shelf_id,
                    position
                )
                .fetch_optional(&mut *write)
                .await?
            }
            RaLibraryShelfMoveDirection::Later => {
                sqlx::query_as!(
                    ShelfPosition,
                    r#"SELECT game_id AS "game_id!", position AS "position!"
                     FROM ra_library_shelf_games
                     WHERE shelf_id = ? AND position > ? AND removed_at IS NULL
                     ORDER BY position LIMIT 1"#,
                    shelf_id,
                    position
                )
                .fetch_optional(&mut *write)
                .await?
            }
        };
        let Some(neighbor) = neighbor else {
            write.commit().await?;
            return Ok(RaLibraryShelfGameMove::Boundary);
        };

        // The unique position index includes removed rows, whose positions stay reserved.
        // Use an unoccupied position until both active entries have exchanged their places.
        let last = sqlx::query_scalar!(
            r#"SELECT max(position) AS "position!: i64" FROM ra_library_shelf_games WHERE shelf_id = ?"#,
            shelf_id
        )
        .fetch_one(&mut *write)
        .await?;
        let spare = last.checked_add(1).ok_or_else(|| {
            Error::InvalidStoredValue("The shelf has no available position for the move".into())
        })?;
        for (game_id, position) in [
            (game_id, spare),
            (neighbor.game_id, position),
            (game_id, neighbor.position),
        ] {
            sqlx::query!(
                "UPDATE ra_library_shelf_games SET position = ?
                 WHERE shelf_id = ? AND game_id = ?",
                position,
                shelf_id,
                game_id
            )
            .execute(&mut *write)
            .await?;
        }
        write.commit().await?;
        Ok(RaLibraryShelfGameMove::Moved)
    }
}

impl LibraryLocation {
    /// Browse shelves by archive state in an existing workspace without changing it.
    pub async fn ra_library_shelf_page(
        &self,
        page_size: u16,
        after_shelf_id: Option<&str>,
        archived: bool,
    ) -> Result<RaLibraryShelfPage> {
        let mut read = self.open_shelf_snapshot().await?;
        let page = read_shelves(&mut read, page_size, after_shelf_id, archived).await?;
        read.commit().await?;
        Ok(page)
    }

    /// Browse an active shelf and its ordered members from one read-only snapshot.
    pub async fn active_ra_library_shelf_games(
        &self,
        shelf_id: &str,
        page_size: u16,
        after_position: Option<i64>,
    ) -> Result<RaLibraryShelfGamePage> {
        let mut read = self.open_shelf_snapshot().await?;
        let page = read_shelf_games(&mut read, shelf_id, page_size, after_position, true).await?;
        read.commit().await?;
        Ok(page)
    }

    async fn open_shelf_snapshot(&self) -> Result<Transaction<'static, Sqlite>> {
        let path = match self {
            Self::Channel(channel) => channel.checked_database_path()?,
            Self::Explicit(path) => {
                std::fs::canonicalize(path).map_err(|error| file_error(path, error))?
            }
        };
        let pool = schema::open_read_only(&path).await?;
        let mut read = pool.begin().await?;
        if !schema::inspect_workspace(&mut read, &path).await? {
            return Err(Error::InvalidWorkspaceSchema(
                "Open this workspace in RAbbitDen to update it before browsing saved shelves.",
            ));
        }
        Ok(read)
    }
}

async fn read_shelves(
    connection: &mut SqliteConnection,
    page_size: u16,
    after_shelf_id: Option<&str>,
    archived: bool,
) -> Result<RaLibraryShelfPage> {
    let limit = page_limit(page_size)?;
    let after = after_shelf_id
        .map(normalize_shelf_id)
        .transpose()?
        .unwrap_or_default();
    let archived = i64::from(archived);
    let mut shelves = sqlx::query_as!(
        RaLibraryShelf,
        "SELECT shelf_id, name FROM ra_library_shelves WHERE archived = ? AND shelf_id > ?
             ORDER BY shelf_id LIMIT ?",
        archived,
        after,
        limit
    )
    .fetch_all(connection)
    .await?;
    let next_after_shelf_id = if shelves.len() > usize::from(page_size) {
        shelves.truncate(usize::from(page_size));
        shelves.last().map(|shelf| shelf.shelf_id.clone())
    } else {
        None
    };
    Ok(RaLibraryShelfPage {
        shelves,
        next_after_shelf_id,
    })
}

async fn read_shelf_games(
    connection: &mut SqliteConnection,
    shelf_id: &str,
    page_size: u16,
    after_position: Option<i64>,
    active_only: bool,
) -> Result<RaLibraryShelfGamePage> {
    let shelf_id = normalize_shelf_id(shelf_id)?;
    let limit = page_limit(page_size)?;
    let after = after_position.unwrap_or_default();
    if after_position.is_some() && after <= 0 {
        return Err(Error::InvalidLibraryPage(
            "Choose a positive shelf position to continue",
        ));
    }

    let shelf = if active_only {
        read_active_shelf(connection, &shelf_id).await?
    } else {
        read_shelf(connection, &shelf_id).await?
    };
    let mut games = sqlx::query_as!(
        RaLibraryShelfGame,
        r#"SELECT games.game_id AS "game_id: u32", games.title, members.position,
                      (games.removed_at IS NULL) AS "in_library!: bool"
               FROM ra_library_shelf_games AS members
               JOIN ra_library_game_membership AS games ON games.game_id = members.game_id
               WHERE members.shelf_id = ? AND members.position > ? AND members.removed_at IS NULL
               ORDER BY members.position LIMIT ?"#,
        shelf_id,
        after,
        limit
    )
    .fetch_all(connection)
    .await?;

    let next_after_position = if games.len() > usize::from(page_size) {
        games.truncate(usize::from(page_size));
        games.last().map(|game| game.position)
    } else {
        None
    };
    Ok(RaLibraryShelfGamePage {
        shelf,
        games,
        next_after_position,
    })
}

pub(super) async fn read_shelf_notes(
    connection: &mut SqliteConnection,
    shelf_id: &str,
) -> Result<String> {
    sqlx::query_scalar!(
        "SELECT notes FROM ra_library_shelves WHERE shelf_id = ?",
        shelf_id
    )
    .fetch_optional(connection)
    .await?
    .ok_or_else(shelf_missing)
}

fn validate_shelf_notes(notes: &str) -> Result<()> {
    if notes.len() > MAX_NOTES_BYTES {
        return Err(Error::InvalidRaLibraryShelf(
            "Shelf notes can be at most 64 KiB",
        ));
    }
    Ok(())
}

async fn write_shelf_notes(
    connection: &mut SqliteConnection,
    shelf_id: &str,
    notes: &str,
) -> Result<()> {
    let change = sqlx::query!(
        "UPDATE ra_library_shelves SET notes = ? WHERE shelf_id = ?",
        notes,
        shelf_id
    )
    .execute(connection)
    .await?;
    if change.rows_affected() == 0 {
        return Err(shelf_missing());
    }
    Ok(())
}

pub(super) async fn read_active_shelf(
    connection: &mut SqliteConnection,
    shelf_id: &str,
) -> Result<RaLibraryShelf> {
    sqlx::query_as!(
        RaLibraryShelf,
        "SELECT shelf_id, name FROM ra_library_shelves WHERE shelf_id = ? AND archived = 0",
        shelf_id
    )
    .fetch_optional(connection)
    .await?
    .ok_or_else(shelf_missing)
}

pub(super) async fn read_shelf(
    connection: &mut SqliteConnection,
    shelf_id: &str,
) -> Result<RaLibraryShelf> {
    sqlx::query_as!(
        RaLibraryShelf,
        "SELECT shelf_id, name FROM ra_library_shelves WHERE shelf_id = ?",
        shelf_id
    )
    .fetch_optional(connection)
    .await?
    .ok_or_else(shelf_missing)
}

async fn write_shelf_name(
    connection: &mut SqliteConnection,
    shelf_id: &str,
    name: &str,
) -> Result<RaLibraryShelf> {
    sqlx::query_as!(
        RaLibraryShelf,
        "UPDATE ra_library_shelves SET name = ? WHERE shelf_id = ? RETURNING shelf_id, name",
        name,
        shelf_id
    )
    .fetch_optional(connection)
    .await?
    .ok_or_else(shelf_missing)
}

fn shelf_missing() -> Error {
    Error::InvalidRaLibraryShelf("This shelf could not be found in the selected workspace")
}

pub(super) fn normalize_shelf_id(shelf_id: &str) -> Result<String> {
    if shelf_id.len() != 32 || !shelf_id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(Error::InvalidRaLibraryShelf(
            "Choose a shelf ID from the saved shelves",
        ));
    }
    Ok(shelf_id.to_ascii_lowercase())
}

pub(super) fn validated_shelf_name(name: &str) -> Result<&str> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 120 || name.chars().any(char::is_control) {
        return Err(Error::InvalidRaLibraryShelf(
            "Choose a shelf name of 1 to 120 characters without control characters",
        ));
    }
    Ok(trimmed)
}

pub(super) async fn insert_shelf(
    connection: &mut SqliteConnection,
    name: &str,
) -> Result<RaLibraryShelf> {
    Ok(sqlx::query_as!(
        RaLibraryShelf,
        "INSERT INTO ra_library_shelves (shelf_id, name) VALUES (lower(hex(randomblob(16))), ?)
             RETURNING shelf_id, name",
        name
    )
    .fetch_one(connection)
    .await?)
}

fn page_limit(page_size: u16) -> Result<i64> {
    if !(1..=100).contains(&page_size) {
        return Err(Error::InvalidLibraryPage(
            "Choose a page size between 1 and 100",
        ));
    }
    Ok(i64::from(page_size) + 1)
}

#[cfg(test)]
mod tests {
    use crate::schema::MIGRATIONS;
    use sqlx::{Connection, SqliteConnection};

    #[tokio::test]
    async fn migration_accepts_only_canonical_shelf_ids() {
        let mut connection = SqliteConnection::connect("sqlite::memory:").await.unwrap();
        MIGRATIONS.run(&mut connection).await.unwrap();
        let insert = "INSERT INTO ra_library_shelves (shelf_id, name) VALUES (?, 'Game shelf')";
        let lowercase = "0123456789abcdef0123456789abcdef";
        let uppercase = lowercase.to_ascii_uppercase();
        let null_suffix = format!("{lowercase}\0");
        for invalid in [uppercase.as_str(), null_suffix.as_str()] {
            let error = sqlx::query(insert)
                .bind(invalid)
                .execute(&mut connection)
                .await
                .unwrap_err();
            assert!(
                error
                    .as_database_error()
                    .is_some_and(|error| error.is_check_violation()),
                "{error:?}"
            );
        }
        sqlx::query(insert)
            .bind(lowercase)
            .execute(&mut connection)
            .await
            .unwrap();
    }
}

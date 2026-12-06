use crate::{Error, Library, Result};
use jiff::Timestamp;
use serde::Serialize;
use sqlx::SqliteConnection;
use std::num::NonZeroU32;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaLibraryShelf {
    pub shelf_id: String,
    pub name: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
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

impl Library {
    /// Create an empty manual shelf with a stable workspace identity.
    pub async fn create_ra_library_shelf(&self, name: &str) -> Result<RaLibraryShelf> {
        let name = validated_shelf_name(name)?;
        insert_shelf(&mut *self.pool.acquire().await?, name).await
    }

    /// Browse manual shelves using stable shelf IDs as continuation points.
    pub async fn ra_library_shelves(
        &self,
        page_size: u16,
        after_shelf_id: Option<&str>,
    ) -> Result<RaLibraryShelfPage> {
        let limit = page_limit(page_size)?;
        let after = after_shelf_id
            .map(normalize_shelf_id)
            .transpose()?
            .unwrap_or_default();
        let mut shelves = sqlx::query_as!(
            RaLibraryShelf,
            "SELECT shelf_id, name FROM ra_library_shelves WHERE shelf_id > ?
             ORDER BY shelf_id LIMIT ?",
            after,
            limit
        )
        .fetch_all(&self.pool)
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

    /// Read a shelf and one page of its active entries from the same snapshot.
    pub async fn ra_library_shelf_games(
        &self,
        shelf_id: &str,
        page_size: u16,
        after_position: Option<i64>,
    ) -> Result<RaLibraryShelfGamePage> {
        let shelf_id = normalize_shelf_id(shelf_id)?;
        let limit = page_limit(page_size)?;
        let after = after_position.unwrap_or_default();
        if after_position.is_some() && after <= 0 {
            return Err(Error::InvalidLibraryPage(
                "Choose a positive shelf position to continue",
            ));
        }

        let mut read = self.pool.begin().await?;
        let shelf = read_shelf(&mut read, &shelf_id).await?;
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
        .fetch_all(&mut *read)
        .await?;
        read.commit().await?;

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

    /// Append a saved Library game or restore its earlier position on this shelf.
    /// Returns whether the shelf changed.
    pub async fn add_ra_library_shelf_game(
        &self,
        shelf_id: &str,
        game_id: NonZeroU32,
    ) -> Result<bool> {
        let shelf_id = normalize_shelf_id(shelf_id)?;
        let game_id = i64::from(game_id.get());
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        read_shelf(&mut write, &shelf_id).await?;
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
             ON CONFLICT (shelf_id, game_id) DO UPDATE SET removed_at = NULL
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
        let shelf_id = normalize_shelf_id(shelf_id)?;
        let game_id = i64::from(game_id.get());
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        read_shelf(&mut write, &shelf_id).await?;
        let removed_at = format!("{:.9}", Timestamp::now());
        let changed = sqlx::query!(
            "UPDATE ra_library_shelf_games SET removed_at = ?
             WHERE shelf_id = ? AND game_id = ? AND removed_at IS NULL",
            removed_at,
            shelf_id,
            game_id
        )
        .execute(&mut *write)
        .await?
        .rows_affected();
        write.commit().await?;
        Ok(changed != 0)
    }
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
    .ok_or(Error::InvalidRaLibraryShelf(
        "This shelf could not be found in the selected workspace",
    ))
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

//! Private memories: a dated title and note, an optional game and an optional imported image.
//! They are local records only. They cannot create points, awards, sessions or playtime.

use super::{
    blind_mode::blind_enabled, notification_profiles::is_hidden_character,
    private_notes::MAX_NOTES_BYTES, ra_public_set_routes::route_database_path,
};
use crate::{
    Error, LibraryLocation, Result,
    backup::{StagedOutput, available_destination, file_error},
    paths::open_no_follow,
    schema,
};
use jiff::{Timestamp, civil::Date};
use serde::{Deserialize, Serialize};
use sqlx::{Sqlite, SqliteConnection, Transaction};
use std::{
    io::{Read, Write},
    num::NonZeroU32,
    path::{Path, PathBuf},
};

mod recap;
pub use recap::{MemoryRecap, MemoryRecapExport, MemoryRecapSelection};

const MAX_TITLE_CHARS: usize = 120;
/// The largest image a memory keeps, so backups and pages stay bounded.
pub const MAX_MEMORY_IMAGE_BYTES: usize = 8 * 1024 * 1024;

/// The editable parts of a memory.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct MemoryFields {
    /// The calendar day the player chose, as `YYYY-MM-DD`. It is not a measured play time.
    pub day: String,
    pub game_id: Option<NonZeroU32>,
    pub title: String,
    pub note: String,
    pub favorite: bool,
    pub spoiler: bool,
}

/// What an edit does to the memory's image.
#[derive(Clone, Debug, Default)]
pub enum MemoryImageChange {
    #[default]
    Keep,
    /// Copy a new image from this file. The file itself is not changed.
    Replace(PathBuf),
    Remove,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Memory {
    pub memory_id: String,
    pub day: String,
    pub game_id: Option<NonZeroU32>,
    pub title: String,
    pub note: String,
    pub favorite: bool,
    pub spoiler: bool,
    /// `image/png`, `image/jpeg`, `image/webp` or `image/gif`, from the file signature.
    pub image_type: Option<String>,
    pub image_bytes: Option<u32>,
    pub created_at: String,
    /// Pass this back to edit or remove the memory. A different value means it changed.
    pub updated_at: String,
}

/// A memory in a list. A spoiler memory's title is withheld unless the reader reveals spoilers.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct MemorySummary {
    pub memory_id: String,
    pub day: String,
    pub game_id: Option<NonZeroU32>,
    pub title: Option<String>,
    pub favorite: bool,
    pub spoiler: bool,
    pub has_image: bool,
    pub updated_at: String,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct MemoryPage {
    pub memories: Vec<MemorySummary>,
    pub next_after: Option<String>,
    /// Blind was on, so spoiler titles stayed hidden even if the reader asked to reveal them.
    pub blind: bool,
}

/// Which memories a page lists.
#[derive(Clone, Copy, Debug, Default)]
pub struct MemoryFilter {
    pub game_id: Option<NonZeroU32>,
    pub favorites_only: bool,
    pub reveal_spoilers: bool,
}

#[derive(Debug)]
pub struct MemoryImage {
    pub image_type: &'static str,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct MemoryImageExport {
    pub path: PathBuf,
    pub image_type: String,
    pub bytes: u32,
}

impl LibraryLocation {
    /// Save a new memory. An image is read from `image` and copied into the workspace.
    pub async fn add_memory(&self, fields: MemoryFields, image: Option<PathBuf>) -> Result<Memory> {
        let fields = normalize(fields)?;
        let image = read_optional_image(image).await?;
        let library = self.open().await?;
        let mut write = library.pool.begin_with("BEGIN IMMEDIATE").await?;
        let now = Timestamp::now().to_string();
        let game = fields.game_id.map(|id| i64::from(id.get()));
        let (image_type, image_bytes) = split_image(image);
        let memory_id = sqlx::query_scalar!(
            r#"INSERT INTO memories
                   (memory_id, day, game_id, title, note, favorite, spoiler,
                    image_type, image, created_at, updated_at)
               VALUES (lower(hex(randomblob(16))), ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
               RETURNING memory_id AS "memory_id!: String""#,
            fields.day,
            game,
            fields.title,
            fields.note,
            fields.favorite,
            fields.spoiler,
            image_type,
            image_bytes,
            now,
            now,
        )
        .fetch_one(&mut *write)
        .await?;
        let memory = read_memory(&mut write, &memory_id)
            .await?
            .ok_or(Error::MemoryChanged)?;
        write.commit().await?;
        Ok(memory)
    }

    /// Read one memory, including a spoiler memory's title and note.
    pub async fn memory(&self, memory_id: &str) -> Result<Option<Memory>> {
        let memory_id = normalize_id(memory_id)?;
        let mut read = self.open_memories().await?;
        let memory = read_memory(&mut read, &memory_id).await?;
        read.commit().await?;
        Ok(memory)
    }

    /// List memories, newest day first. Pages never read image bytes.
    pub async fn memories(
        &self,
        filter: MemoryFilter,
        limit: u16,
        after: Option<&str>,
    ) -> Result<MemoryPage> {
        if !(1..=100).contains(&limit) {
            return Err(Error::InvalidLibraryPage(
                "Choose a page size between 1 and 100",
            ));
        }
        let after = after.map(normalize_id).transpose()?;
        let mut read = self.open_memories().await?;
        let (before_day, before_position) = match after {
            None => ("9999-12-31".to_owned(), i64::MAX),
            Some(after) => sqlx::query!(
                r#"SELECT day AS "day!: String", position AS "position!: i64"
                   FROM memories WHERE memory_id = ?"#,
                after,
            )
            .fetch_optional(&mut *read)
            .await?
            .map(|row| (row.day, row.position))
            .ok_or(Error::InvalidLibraryPage(
                "Continue with a memory that is still saved",
            ))?,
        };
        // Blind allows one deliberate reveal at a time, not a whole list of spoilers.
        let blind = blind_enabled(&mut read).await?;
        let reveal_spoilers = filter.reveal_spoilers && !blind;
        let game = filter.game_id.map(|id| i64::from(id.get()));
        let fetch = i64::from(limit) + 1;
        let rows = sqlx::query!(
            r#"SELECT memory_id AS "memory_id!: String", day AS "day!: String",
                      game_id, title AS "title!: String", favorite AS "favorite!: bool",
                      spoiler AS "spoiler!: bool", image_type IS NOT NULL AS "has_image!: bool",
                      updated_at AS "updated_at!: String"
               FROM memories
               WHERE (?1 IS NULL OR game_id = ?1)
                 AND (?2 = 0 OR favorite = 1)
                 AND (day < ?3 OR (day = ?3 AND position < ?4))
               ORDER BY day DESC, position DESC
               LIMIT ?5"#,
            game,
            filter.favorites_only,
            before_day,
            before_position,
            fetch,
        )
        .fetch_all(&mut *read)
        .await?;
        read.commit().await?;
        let mut memories = rows
            .into_iter()
            .map(|row| {
                Ok(MemorySummary {
                    game_id: stored_game(row.game_id)?,
                    title: (reveal_spoilers || !row.spoiler).then_some(row.title),
                    memory_id: row.memory_id,
                    day: row.day,
                    favorite: row.favorite,
                    spoiler: row.spoiler,
                    has_image: row.has_image,
                    updated_at: row.updated_at,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let next_after = if memories.len() > usize::from(limit) {
            memories.pop();
            memories.last().map(|memory| memory.memory_id.clone())
        } else {
            None
        };
        Ok(MemoryPage {
            memories,
            next_after,
            blind,
        })
    }

    /// Replace a memory's fields. `expected_updated_at` is the version the change started from.
    pub async fn edit_memory(
        &self,
        memory_id: &str,
        expected_updated_at: &str,
        fields: MemoryFields,
        image: MemoryImageChange,
    ) -> Result<Memory> {
        let memory_id = normalize_id(memory_id)?;
        let fields = normalize(fields)?;
        let image = match image {
            MemoryImageChange::Replace(path) => Some(Some(read_image_file(path).await?)),
            MemoryImageChange::Remove => Some(None),
            MemoryImageChange::Keep => None,
        };
        // A missing workspace has no memory to edit, so do not create one.
        self.open_memories().await?.commit().await?;
        let library = self.open().await?;
        let mut write = library.pool.begin_with("BEGIN IMMEDIATE").await?;
        require_version(&mut write, &memory_id, expected_updated_at).await?;
        let now = Timestamp::now().to_string();
        let game = fields.game_id.map(|id| i64::from(id.get()));
        let replace_image = image.is_some();
        let (image_type, image_bytes) = split_image(image.flatten());
        sqlx::query!(
            "UPDATE memories
             SET day = ?, game_id = ?, title = ?, note = ?, favorite = ?, spoiler = ?,
                 image_type = CASE WHEN ? THEN ? ELSE image_type END,
                 image = CASE WHEN ? THEN ? ELSE image END,
                 updated_at = ?
             WHERE memory_id = ?",
            fields.day,
            game,
            fields.title,
            fields.note,
            fields.favorite,
            fields.spoiler,
            replace_image,
            image_type,
            replace_image,
            image_bytes,
            now,
            memory_id,
        )
        .execute(&mut *write)
        .await?;
        let memory = read_memory(&mut write, &memory_id)
            .await?
            .ok_or(Error::MemoryChanged)?;
        write.commit().await?;
        Ok(memory)
    }

    /// Remove a memory and its image, if it has not changed since it was read.
    pub async fn remove_memory(&self, memory_id: &str, expected_updated_at: &str) -> Result<()> {
        let memory_id = normalize_id(memory_id)?;
        // A missing workspace has no memory to remove, so do not create one.
        self.open_memories().await?.commit().await?;
        let library = self.open().await?;
        let mut write = library.pool.begin_with("BEGIN IMMEDIATE").await?;
        require_version(&mut write, &memory_id, expected_updated_at).await?;
        sqlx::query!("DELETE FROM memories WHERE memory_id = ?", memory_id)
            .execute(&mut *write)
            .await?;
        write.commit().await?;
        Ok(())
    }

    /// Read a memory's image bytes.
    pub async fn memory_image(&self, memory_id: &str) -> Result<Option<MemoryImage>> {
        let memory_id = normalize_id(memory_id)?;
        let mut read = self.open_memories().await?;
        let row = sqlx::query!(
            r#"SELECT image_type, image FROM memories WHERE memory_id = ?"#,
            memory_id,
        )
        .fetch_optional(&mut *read)
        .await?;
        read.commit().await?;
        let Some(row) = row else {
            return Err(missing());
        };
        match (row.image_type, row.image) {
            (Some(kind), Some(bytes)) => {
                let image_type = image_type(&bytes)
                    .filter(|sniffed| kind == *sniffed)
                    .ok_or(Error::InvalidStoredValue("memory image".into()))?;
                Ok(Some(MemoryImage { image_type, bytes }))
            }
            _ => Ok(None),
        }
    }

    /// Write a copy of a memory's image to a new file. Exporting is not publishing.
    pub async fn export_memory_image(
        &self,
        memory_id: &str,
        destination: &Path,
    ) -> Result<MemoryImageExport> {
        let image = self
            .memory_image(memory_id)
            .await?
            .ok_or(Error::InvalidMemory("This memory has no image"))?;
        let destination = destination.to_owned();
        tokio::task::spawn_blocking(move || {
            let output = memory_export_destination(&destination)?;
            let parent = output.parent().unwrap_or(&output);
            let staged = StagedOutput::new(parent)?;
            staged
                .file()
                .write_all(&image.bytes)
                .map_err(|error| file_error(staged.path(), error))?;
            staged.publish(&output)?;
            Ok(MemoryImageExport {
                path: output,
                image_type: image.image_type.to_owned(),
                bytes: byte_count(image.bytes.len()),
            })
        })
        .await?
    }

    async fn open_memories(&self) -> Result<Transaction<'static, Sqlite>> {
        let path = route_database_path(self)?;
        let pool = schema::open_read_only(&path).await?;
        let mut read = pool.begin().await?;
        if !schema::inspect_workspace(&mut read, &path).await? {
            return Err(Error::InvalidWorkspaceSchema(
                "Open this workspace in RAbbitDen to update it before reading memories.",
            ));
        }
        Ok(read)
    }
}

fn memory_export_destination(requested: &Path) -> Result<PathBuf> {
    let output = available_destination(requested)?;
    if output.to_str().is_none() {
        return Err(Error::UnsupportedPath(output));
    }
    Ok(output)
}

async fn read_memory(connection: &mut SqliteConnection, memory_id: &str) -> Result<Option<Memory>> {
    let row = sqlx::query!(
        r#"SELECT memory_id AS "memory_id!: String", day AS "day!: String", game_id,
                  title AS "title!: String", note AS "note!: String",
                  favorite AS "favorite!: bool", spoiler AS "spoiler!: bool",
                  image_type, length(image) AS "image_bytes: i64",
                  created_at AS "created_at!: String", updated_at AS "updated_at!: String"
           FROM memories WHERE memory_id = ?"#,
        memory_id,
    )
    .fetch_optional(connection)
    .await?;
    row.map(|row| {
        Ok(Memory {
            game_id: stored_game(row.game_id)?,
            image_bytes: row
                .image_bytes
                .map(|bytes| u32::try_from(bytes).map_err(|_| invalid_stored()))
                .transpose()?,
            memory_id: row.memory_id,
            day: row.day,
            title: row.title,
            note: row.note,
            favorite: row.favorite,
            spoiler: row.spoiler,
            image_type: row.image_type,
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
    })
    .transpose()
}

async fn require_version(
    connection: &mut SqliteConnection,
    memory_id: &str,
    expected: &str,
) -> Result<()> {
    let current = sqlx::query_scalar!(
        "SELECT updated_at FROM memories WHERE memory_id = ?",
        memory_id
    )
    .fetch_optional(connection)
    .await?;
    match current {
        None => Err(missing()),
        Some(current) if current == expected => Ok(()),
        Some(_) => Err(Error::MemoryChanged),
    }
}

fn missing() -> Error {
    Error::InvalidMemory("No saved memory has this ID")
}

fn invalid_stored() -> Error {
    Error::InvalidStoredValue("memory".into())
}

fn stored_game(game_id: Option<i64>) -> Result<Option<NonZeroU32>> {
    game_id
        .map(|id| {
            u32::try_from(id)
                .ok()
                .and_then(NonZeroU32::new)
                .ok_or_else(invalid_stored)
        })
        .transpose()
}

fn byte_count(len: usize) -> u32 {
    // Images are at most 8 MiB, so the count always fits.
    u32::try_from(len).unwrap_or(u32::MAX)
}

fn normalize_day(day: &str) -> Result<String> {
    let day = day.trim();
    // jiff also reads a date with a time part; a memory's day is only the date.
    let parsed: Date = Some(day)
        .filter(|day| day.len() == 10)
        .and_then(|day| day.parse().ok())
        .ok_or(Error::InvalidMemory("Enter the day as YYYY-MM-DD"))?;
    let day = parsed.to_string();
    if day.len() != 10 || parsed.year() < 1 {
        return Err(Error::InvalidMemory(
            "Choose a day from the years 0001 to 9999",
        ));
    }
    Ok(day)
}

fn normalize_title<'a>(title: &'a str, missing: &'static str) -> Result<&'a str> {
    let title = title.trim();
    if title.is_empty() {
        return Err(Error::InvalidMemory(missing));
    }
    if title.chars().count() > MAX_TITLE_CHARS {
        return Err(Error::InvalidMemory("Keep the title within 120 characters"));
    }
    if title.chars().any(is_hidden_character) {
        return Err(Error::InvalidMemory(
            "Use only visible characters and spaces in the title",
        ));
    }
    Ok(title)
}

fn normalize(fields: MemoryFields) -> Result<MemoryFields> {
    let day = normalize_day(&fields.day)?;
    let title = normalize_title(&fields.title, "Give the memory a title")?;
    if fields.note.len() > MAX_NOTES_BYTES {
        return Err(Error::InvalidMemory("Keep the note within 64 KiB"));
    }
    Ok(MemoryFields {
        day,
        title: title.to_owned(),
        ..fields
    })
}

fn normalize_id(memory_id: &str) -> Result<String> {
    if memory_id.len() != 32 || !memory_id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(Error::InvalidMemory(
            "Choose a memory ID with 32 hexadecimal characters",
        ));
    }
    Ok(memory_id.to_ascii_lowercase())
}

fn split_image(image: Option<MemoryImage>) -> (Option<&'static str>, Option<Vec<u8>>) {
    match image {
        Some(image) => (Some(image.image_type), Some(image.bytes)),
        None => (None, None),
    }
}

async fn read_optional_image(path: Option<PathBuf>) -> Result<Option<MemoryImage>> {
    match path {
        Some(path) => Ok(Some(read_image_file(path).await?)),
        None => Ok(None),
    }
}

/// Copy an image's bytes from a regular file, identified by its signature, within the size limit.
async fn read_image_file(path: PathBuf) -> Result<MemoryImage> {
    tokio::task::spawn_blocking(move || {
        let selected = std::fs::canonicalize(&path).map_err(|error| file_error(&path, error))?;
        let file = open_no_follow(&selected).map_err(|error| file_error(&path, error))?;
        if !file
            .metadata()
            .map_err(|error| file_error(&path, error))?
            .is_file()
        {
            return Err(Error::InvalidMemory("Choose an image file"));
        }
        let mut bytes = Vec::new();
        file.take(MAX_MEMORY_IMAGE_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| file_error(&path, error))?;
        if bytes.len() > MAX_MEMORY_IMAGE_BYTES {
            return Err(Error::InvalidMemory("Choose an image of 8 MiB or less"));
        }
        let image_type = image_type(&bytes).ok_or(Error::InvalidMemory(
            "Choose a PNG, JPEG, WebP or GIF image",
        ))?;
        Ok(MemoryImage { image_type, bytes })
    })
    .await?
}

fn image_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP".as_slice()) {
        Some("image/webp")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn refused_edits_and_day_or_title_forms_create_no_workspace() {
        let temp = tempfile::tempdir().unwrap();
        let database = temp.path().join("library.sqlite3");
        let location = LibraryLocation::Explicit(database.clone());
        let fields = |day: &str, title: &str| MemoryFields {
            day: day.into(),
            game_id: None,
            title: title.into(),
            note: String::new(),
            favorite: false,
            spoiler: false,
        };
        let id = "0123456789abcdef0123456789abcdef";
        assert!(
            location
                .edit_memory(id, "x", fields("2026-12-01", "A"), MemoryImageChange::Keep)
                .await
                .is_err()
        );
        // A time part, year zero and title-only format characters are refused.
        for (day, title) in [
            ("2026-12-01T10:00", "A"),
            ("0000-01-01", "A"),
            ("2026-12-01", "\u{200b}"),
            ("2026-12-01", "A\u{202e}B"),
        ] {
            assert!(matches!(
                location.add_memory(fields(day, title), None).await,
                Err(Error::InvalidMemory(_))
            ));
        }
        assert!(!database.exists());
    }
}

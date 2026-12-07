use super::{
    private_notes::{MAX_NOTES_BYTES, read_notes_file},
    ra_public_set_routes::route_database_path,
    ra_subset_preferences::saved_account,
};
use crate::{Error, LibraryLocation, Result, schema};
use jiff::Timestamp;
use serde::Serialize;
use sqlx::{Sqlite, SqliteConnection, Transaction};
use std::{num::NonZeroU32, path::PathBuf};

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaGameWrapUpSummary {
    pub entry_id: String,
    pub saved_at: String,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaGameWrapUp {
    pub entry_id: String,
    pub saved_at: String,
    pub left_off: String,
    pub next_step: String,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaGameWrapUpPage {
    pub account_ulid: String,
    pub game_id: NonZeroU32,
    pub entries: Vec<RaGameWrapUpSummary>,
    pub next_after_entry_id: Option<String>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaGameWrapUpReceipt {
    pub entry_id: String,
    pub saved_at: String,
    pub added: bool,
}

impl LibraryLocation {
    /// Read the private record for one exact saved profile and game.
    pub async fn ra_game_wrap_up(
        &self,
        account: Option<&str>,
        game_id: NonZeroU32,
        entry_id: &str,
    ) -> Result<Option<RaGameWrapUp>> {
        self.read_game_wrap_up(account, None, game_id, entry_id)
            .await
    }

    /// Read one private wrap-up only while the expected profile remains selected.
    pub async fn ra_selected_game_wrap_up(
        &self,
        expected_account: &str,
        game_id: NonZeroU32,
        entry_id: &str,
    ) -> Result<Option<RaGameWrapUp>> {
        self.read_game_wrap_up(None, Some(expected_account), game_id, entry_id)
            .await
    }

    async fn read_game_wrap_up(
        &self,
        account: Option<&str>,
        expected_account: Option<&str>,
        game_id: NonZeroU32,
        entry_id: &str,
    ) -> Result<Option<RaGameWrapUp>> {
        let entry_id = normalize_entry_id(entry_id)?;
        let mut read = self.open_game_wrap_ups().await?;
        let account = wrap_up_account(&mut read, account, expected_account).await?;
        let game = i64::from(game_id.get());
        let entry = read_wrap_up(&mut read, &account, game, &entry_id).await?;
        read.commit().await?;
        Ok(entry)
    }

    /// Browse saved wrap-up dates without reading the private text.
    pub async fn ra_game_wrap_ups(
        &self,
        account: Option<&str>,
        game_id: NonZeroU32,
        limit: u16,
        after: Option<&str>,
    ) -> Result<RaGameWrapUpPage> {
        self.read_game_wrap_up_page(account, None, game_id, limit, after)
            .await
    }

    /// Read wrap-up dates only while the expected profile remains selected.
    pub async fn ra_selected_game_wrap_ups(
        &self,
        expected_account: &str,
        game_id: NonZeroU32,
        limit: u16,
        after: Option<&str>,
    ) -> Result<RaGameWrapUpPage> {
        self.read_game_wrap_up_page(None, Some(expected_account), game_id, limit, after)
            .await
    }

    async fn read_game_wrap_up_page(
        &self,
        account: Option<&str>,
        expected_account: Option<&str>,
        game_id: NonZeroU32,
        limit: u16,
        after: Option<&str>,
    ) -> Result<RaGameWrapUpPage> {
        if !(1..=100).contains(&limit) {
            return Err(Error::InvalidLibraryPage(
                "Choose a page size between 1 and 100",
            ));
        }
        let after = after.map(normalize_entry_id).transpose()?;
        let mut read = self.open_game_wrap_ups().await?;
        let account_ulid = wrap_up_account(&mut read, account, expected_account).await?;
        let game = i64::from(game_id.get());
        let before = match after {
            None => i64::MAX,
            Some(after) => {
                let position = sqlx::query_scalar!(
                    "SELECT position FROM ra_game_wrap_ups
                     WHERE account_ulid = ? AND game_id = ? AND entry_id = ?",
                    account_ulid,
                    game,
                    after,
                )
                .fetch_optional(&mut *read)
                .await?
                .ok_or(Error::InvalidLibraryPage(
                    "Continue with a wrap-up entry from this profile and game",
                ))?;
                position - 1
            }
        };
        let fetch_limit = i64::from(limit) + 1;
        let mut entries = sqlx::query_as!(
            RaGameWrapUpSummary,
            "SELECT entry_id, saved_at FROM ra_game_wrap_ups
             WHERE account_ulid = ? AND game_id = ? AND position <= ?
             ORDER BY position DESC LIMIT ?",
            account_ulid,
            game,
            before,
            fetch_limit,
        )
        .fetch_all(&mut *read)
        .await?;
        let next_after_entry_id = if entries.len() > usize::from(limit) {
            entries.pop();
            entries.last().map(|entry| entry.entry_id.clone())
        } else {
            None
        };
        read.commit().await?;
        Ok(RaGameWrapUpPage {
            account_ulid,
            game_id,
            entries,
            next_after_entry_id,
        })
    }

    /// Save a wrap-up from explicitly selected local text files.
    pub async fn save_ra_game_wrap_up_from_files(
        &self,
        account: Option<&str>,
        game_id: NonZeroU32,
        entry_id: Option<&str>,
        left_off: Option<PathBuf>,
        next_step: Option<PathBuf>,
    ) -> Result<RaGameWrapUpReceipt> {
        let (left_off, next_step) = tokio::task::spawn_blocking(move || {
            Ok::<_, Error>((read_wrap_up_file(left_off)?, read_wrap_up_file(next_step)?))
        })
        .await??;
        self.save_ra_game_wrap_up(account, game_id, entry_id, &left_off, &next_step)
            .await
    }

    async fn open_game_wrap_ups(&self) -> Result<Transaction<'static, Sqlite>> {
        let path = route_database_path(self)?;
        let pool = schema::open_read_only(&path).await?;
        let mut read = pool.begin().await?;
        if !schema::inspect_workspace(&mut read, &path).await? {
            return Err(Error::InvalidWorkspaceSchema(
                "Open this workspace in RAbbitDen to update it before reading saved wrap-ups.",
            ));
        }
        Ok(read)
    }

    /// Save authored text once. Reusing the same entry ID and text returns its original receipt.
    pub async fn save_ra_game_wrap_up(
        &self,
        account: Option<&str>,
        game_id: NonZeroU32,
        entry_id: Option<&str>,
        left_off: &str,
        next_step: &str,
    ) -> Result<RaGameWrapUpReceipt> {
        self.save_game_wrap_up(account, None, game_id, entry_id, left_off, next_step)
            .await
    }

    /// Save a draft only while its expected profile remains selected.
    pub async fn save_selected_ra_game_wrap_up(
        &self,
        expected_account: &str,
        game_id: NonZeroU32,
        entry_id: &str,
        left_off: &str,
        next_step: &str,
    ) -> Result<RaGameWrapUpReceipt> {
        self.save_game_wrap_up(
            None,
            Some(expected_account),
            game_id,
            Some(entry_id),
            left_off,
            next_step,
        )
        .await
    }

    async fn save_game_wrap_up(
        &self,
        account: Option<&str>,
        expected_account: Option<&str>,
        game_id: NonZeroU32,
        entry_id: Option<&str>,
        left_off: &str,
        next_step: &str,
    ) -> Result<RaGameWrapUpReceipt> {
        if left_off.trim().is_empty() && next_step.trim().is_empty() {
            return Err(Error::InvalidRaGameWrapUp(
                "Write where you left off or what you plan to do next",
            ));
        }
        if left_off.len() > MAX_NOTES_BYTES || next_step.len() > MAX_NOTES_BYTES {
            return Err(Error::InvalidRaGameWrapUp(
                "Keep each wrap-up field within 64 KiB",
            ));
        }
        let entry_id = entry_id.map(normalize_entry_id).transpose()?;
        let library = self.open().await?;
        let mut write = library.pool.begin_with("BEGIN IMMEDIATE").await?;
        let account = wrap_up_account(&mut write, account, expected_account).await?;
        let game = i64::from(game_id.get());
        let saved_at = Timestamp::now().to_string();

        if let Some(id) = &entry_id {
            let existing = read_wrap_up(&mut write, &account, game, id).await?;
            if let Some(existing) = existing {
                if existing.left_off == left_off && existing.next_step == next_step {
                    return Ok(RaGameWrapUpReceipt {
                        entry_id: existing.entry_id,
                        saved_at: existing.saved_at,
                        added: false,
                    });
                }
                return Err(entry_id_used());
            }
        }
        let entry_id = sqlx::query_scalar!(
            r#"INSERT INTO ra_game_wrap_ups (account_ulid, game_id, entry_id, saved_at, left_off, next_step)
               VALUES (?, ?, coalesce(?, lower(hex(randomblob(16)))), ?, ?, ?)
               ON CONFLICT(entry_id) DO NOTHING
               RETURNING entry_id AS "entry_id!: String""#,
            account,
            game,
            entry_id,
            saved_at,
            left_off,
            next_step,
        )
        .fetch_optional(&mut *write)
        .await?
        .ok_or_else(entry_id_used)?;
        write.commit().await?;
        Ok(RaGameWrapUpReceipt {
            entry_id,
            saved_at,
            added: true,
        })
    }
}

async fn wrap_up_account(
    connection: &mut SqliteConnection,
    account: Option<&str>,
    expected: Option<&str>,
) -> Result<String> {
    let account = saved_account(connection, account).await?;
    if expected.is_some_and(|expected| expected != account) {
        return Err(Error::InvalidRaAccountIdentifier(
            "The selected RetroAchievements profile changed. Switch back to retry this wrap-up.",
        ));
    }
    Ok(account)
}

async fn read_wrap_up(
    connection: &mut SqliteConnection,
    account: &str,
    game: i64,
    entry_id: &str,
) -> Result<Option<RaGameWrapUp>> {
    Ok(sqlx::query_as!(
        RaGameWrapUp,
        "SELECT entry_id, saved_at, left_off, next_step FROM ra_game_wrap_ups
         WHERE account_ulid = ? AND game_id = ? AND entry_id = ?",
        account,
        game,
        entry_id,
    )
    .fetch_optional(connection)
    .await?)
}

fn read_wrap_up_file(path: Option<PathBuf>) -> Result<String> {
    match path {
        Some(path) => read_notes_file(
            &path,
            "Keep each wrap-up field within 64 KiB",
            Error::InvalidRaGameWrapUp,
        ),
        None => Ok(String::new()),
    }
}

fn normalize_entry_id(entry_id: &str) -> Result<String> {
    if entry_id.len() != 32 || !entry_id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(Error::InvalidRaGameWrapUp(
            "Choose a wrap-up entry ID with 32 hexadecimal characters",
        ));
    }
    Ok(entry_id.to_ascii_lowercase())
}

fn entry_id_used() -> Error {
    Error::InvalidRaGameWrapUp("This entry ID is already in use. Choose a new entry ID.")
}

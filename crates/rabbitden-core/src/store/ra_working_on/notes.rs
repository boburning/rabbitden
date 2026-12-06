use super::{route_database_path, saved_account, working_on_account};
use crate::{
    Error, Library, LibraryLocation, Result,
    backup::file_error,
    schema,
    store::private_notes::{MAX_NOTES_BYTES, read_notes_file},
};
use serde::Serialize;
use sqlx::SqliteConnection;
use std::{io, num::NonZeroU32, path::Path};

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RaWorkingOnNoteSave {
    Saved,
    ObjectiveUnavailable,
    InvalidNoteLength,
    NoteChanged,
}

struct ExpectedNote<'a> {
    account_ulid: &'a str,
    notes: Option<&'a str>,
}

impl LibraryLocation {
    /// Read one exact private note without opening the workspace for updates.
    pub async fn ra_working_on_note(
        &self,
        account: Option<&str>,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
        achievement_id: NonZeroU32,
    ) -> Result<Option<String>> {
        self.read_working_on_note(account, None, game_id, set_id, achievement_id)
            .await
    }

    /// Read one note only while the requested profile remains selected.
    pub async fn ra_selected_working_on_note(
        &self,
        expected_account: &str,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
        achievement_id: NonZeroU32,
    ) -> Result<Option<String>> {
        self.read_working_on_note(
            None,
            Some(expected_account),
            game_id,
            set_id,
            achievement_id,
        )
        .await
    }

    async fn read_working_on_note(
        &self,
        account: Option<&str>,
        expected_account: Option<&str>,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
        achievement_id: NonZeroU32,
    ) -> Result<Option<String>> {
        let path = route_database_path(self)?;
        let pool = schema::open_read_only(&path).await?;
        let mut read = pool.begin().await?;
        if !schema::inspect_workspace(&mut read, &path).await? {
            return Err(Error::InvalidWorkspaceSchema(
                "Open this workspace in RAbbitDen to update it before reading Working on notes.",
            ));
        }
        let account = working_on_account(&mut read, account, expected_account).await?;
        let notes = read_note_text(&mut read, &account, game_id, set_id, achievement_id).await?;
        read.commit().await?;
        pool.close().await;
        Ok(notes)
    }
}

impl Library {
    /// Save exact text for a current objective or a note retained after its removal.
    pub async fn save_ra_working_on_note(
        &self,
        account: Option<&str>,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
        achievement_id: NonZeroU32,
        notes: &str,
    ) -> Result<RaWorkingOnNoteSave> {
        self.save_working_on_note(account, None, game_id, set_id, achievement_id, notes)
            .await
    }

    /// Save or clear only while the selected profile and previously read note still match.
    /// Empty text clears the exact note.
    pub async fn save_selected_ra_working_on_note(
        &self,
        expected_account: &str,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
        achievement_id: NonZeroU32,
        expected_notes: Option<&str>,
        notes: &str,
    ) -> Result<RaWorkingOnNoteSave> {
        self.save_working_on_note(
            None,
            Some(ExpectedNote {
                account_ulid: expected_account,
                notes: expected_notes,
            }),
            game_id,
            set_id,
            achievement_id,
            notes,
        )
        .await
    }

    async fn save_working_on_note(
        &self,
        account: Option<&str>,
        expected: Option<ExpectedNote<'_>>,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
        achievement_id: NonZeroU32,
        notes: &str,
    ) -> Result<RaWorkingOnNoteSave> {
        if notes.len() > MAX_NOTES_BYTES || (notes.is_empty() && expected.is_none()) {
            return Ok(RaWorkingOnNoteSave::InvalidNoteLength);
        }
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let expected_account = expected.as_ref().map(|snapshot| snapshot.account_ulid);
        let account = working_on_account(&mut write, account, expected_account).await?;
        if let Some(expected) = expected
            && read_note_text(&mut write, &account, game_id, set_id, achievement_id)
                .await?
                .as_deref()
                != expected.notes
        {
            return Ok(RaWorkingOnNoteSave::NoteChanged);
        }
        if notes.is_empty() {
            delete_note(&mut write, &account, game_id, set_id, achievement_id).await?;
            write.commit().await?;
            return Ok(RaWorkingOnNoteSave::Saved);
        }
        let game = i64::from(game_id.get());
        let set = i64::from(set_id.get());
        let achievement = i64::from(achievement_id.get());
        let change = sqlx::query!(
            "WITH target(account_ulid, game_id, set_id, achievement_id, notes) AS (VALUES (?, ?, ?, ?, ?))
             INSERT INTO ra_working_on_notes (account_ulid, game_id, set_id, achievement_id, notes)
             SELECT account_ulid, game_id, set_id, achievement_id, notes FROM target
             WHERE EXISTS (
                 SELECT 1 FROM ra_working_on AS objective
                 WHERE (objective.account_ulid, objective.game_id, objective.set_id, objective.achievement_id)
                     = (target.account_ulid, target.game_id, target.set_id, target.achievement_id)
             ) OR EXISTS (
                 SELECT 1 FROM ra_working_on_notes AS retained
                 WHERE (retained.account_ulid, retained.game_id, retained.set_id, retained.achievement_id)
                     = (target.account_ulid, target.game_id, target.set_id, target.achievement_id)
             )
             ON CONFLICT(account_ulid, game_id, set_id, achievement_id) DO UPDATE SET notes = excluded.notes",
            account,
            game,
            set,
            achievement,
            notes,
        )
        .execute(&mut *write)
        .await?;
        write.commit().await?;
        if change.rows_affected() == 0 {
            Ok(RaWorkingOnNoteSave::ObjectiveUnavailable)
        } else {
            Ok(RaWorkingOnNoteSave::Saved)
        }
    }

    /// Save a note from a bounded local text file. Failures leave any earlier note intact.
    pub async fn save_ra_working_on_note_from_file(
        &self,
        account: Option<&str>,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
        achievement_id: NonZeroU32,
        path: impl AsRef<Path>,
    ) -> Result<RaWorkingOnNoteSave> {
        let path = path.as_ref().to_owned();
        let notes = tokio::task::spawn_blocking(move || {
            read_notes_file(&path, "Working on notes can be at most 64 KiB", |reason| {
                file_error(&path, io::Error::new(io::ErrorKind::InvalidData, reason))
            })
        })
        .await??;
        self.save_ra_working_on_note(account, game_id, set_id, achievement_id, &notes)
            .await
    }

    /// Clear a note even when its objective is absent.
    pub async fn clear_ra_working_on_note(
        &self,
        account: Option<&str>,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
        achievement_id: NonZeroU32,
    ) -> Result<bool> {
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let account = saved_account(&mut write, account).await?;
        let removed = delete_note(&mut write, &account, game_id, set_id, achievement_id).await?;
        write.commit().await?;
        Ok(removed)
    }
}

async fn delete_note(
    write: &mut SqliteConnection,
    account: &str,
    game_id: NonZeroU32,
    set_id: NonZeroU32,
    achievement_id: NonZeroU32,
) -> Result<bool> {
    let game = i64::from(game_id.get());
    let set = i64::from(set_id.get());
    let achievement = i64::from(achievement_id.get());
    let change = sqlx::query!(
        "DELETE FROM ra_working_on_notes
             WHERE account_ulid = ? AND game_id = ? AND set_id = ? AND achievement_id = ?",
        account,
        game,
        set,
        achievement,
    )
    .execute(write)
    .await?;
    Ok(change.rows_affected() != 0)
}

async fn read_note_text(
    read: &mut SqliteConnection,
    account: &str,
    game_id: NonZeroU32,
    set_id: NonZeroU32,
    achievement_id: NonZeroU32,
) -> Result<Option<String>> {
    let game = i64::from(game_id.get());
    let set = i64::from(set_id.get());
    let achievement = i64::from(achievement_id.get());
    Ok(sqlx::query_scalar!(
        "SELECT notes FROM ra_working_on_notes
             WHERE account_ulid = ? AND game_id = ? AND set_id = ? AND achievement_id = ?",
        account,
        game,
        set,
        achievement,
    )
    .fetch_optional(read)
    .await?)
}

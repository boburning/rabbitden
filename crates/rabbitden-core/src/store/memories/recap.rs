use super::{
    MAX_NOTES_BYTES, is_hidden_character, missing, normalize_day, normalize_id, normalize_title,
    route_database_path,
};
use crate::{
    Error, LibraryLocation, Result,
    backup::{StagedOutput, available_destination, file_error},
    paths::workspace_files,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    io::Write,
    path::{Path, PathBuf},
};

const MAX_RECAP_MEMORIES: usize = 25;

/// The user's ordered selection and date range for a personal text recap.
pub struct MemoryRecapSelection<'a> {
    pub title: &'a str,
    pub from: &'a str,
    pub through: &'a str,
    pub note: Option<&'a str>,
    pub memory_ids: &'a [String],
    pub include_spoilers: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryRecap {
    pub text: String,
    pub sha256: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryRecapExport {
    pub path: PathBuf,
    pub sha256: String,
    pub directory_sync_error: Option<String>,
}

impl LibraryLocation {
    /// Preview a text recap from one consistent read of the selected local memories.
    pub async fn preview_memory_recap(
        &self,
        selection: &MemoryRecapSelection<'_>,
    ) -> Result<MemoryRecap> {
        let title = normalize_title(selection.title, "Give the recap a title")?;
        let from = normalize_day(selection.from)?;
        let through = normalize_day(selection.through)?;
        if from > through {
            return Err(Error::InvalidMemory(
                "The recap must start on or before its last day",
            ));
        }
        if !(1..=MAX_RECAP_MEMORIES).contains(&selection.memory_ids.len()) {
            return Err(Error::InvalidMemory(
                "Choose between 1 and 25 saved memories",
            ));
        }
        let note = selection.note.unwrap_or_default();
        if note.len() > MAX_NOTES_BYTES
            || note
                .chars()
                .any(|ch| !matches!(ch, '\n' | '\r' | '\t') && is_hidden_character(ch))
        {
            return Err(Error::InvalidMemory(
                "Use visible text of at most 64 KiB for the recap note",
            ));
        }
        let ids = selection
            .memory_ids
            .iter()
            .map(|id| normalize_id(id))
            .collect::<Result<Vec<_>>>()?;
        if ids.iter().collect::<HashSet<_>>().len() != ids.len() {
            return Err(Error::InvalidMemory("Choose each memory only once"));
        }

        let mut text = format!("{title}\nLocal memory recap · {from} to {through}\n");
        if !note.trim().is_empty() {
            text.push('\n');
            text.push_str(&note.replace("\r\n", "\n").replace('\r', "\n"));
            text.push('\n');
        }
        text.push_str("\nSelected memories\n");
        let mut read = self.open_memories().await?;
        for id in ids {
            let row = sqlx::query!(
                r#"SELECT day AS "day!: String", title AS "title!: String", spoiler AS "spoiler!: bool"
                   FROM memories WHERE memory_id = ?"#,
                id,
            )
            .fetch_optional(&mut *read)
            .await?
            .ok_or_else(missing)?;
            if row.spoiler && !selection.include_spoilers {
                return Err(Error::InvalidMemory(
                    "A selected memory contains spoilers. Choose it with --include-spoilers or remove it",
                ));
            }
            let day = normalize_day(&row.day).map_err(|_| super::invalid_stored())?;
            if day < from || day > through {
                return Err(Error::InvalidMemory(
                    "A selected memory is outside the recap dates",
                ));
            }
            let memory_title = normalize_title(&row.title, "Memory title is empty")
                .map_err(|_| super::invalid_stored())?;
            let marker = if row.spoiler { " [spoiler]" } else { "" };
            text.push_str(&format!("- {day} · {memory_title}{marker}\n"));
        }
        read.commit().await?;
        let sha256 = hex::encode(Sha256::digest(text.as_bytes()));
        Ok(MemoryRecap { text, sha256 })
    }

    /// Write the exact reviewed text to an unused file without modifying the memories.
    pub async fn export_memory_recap(
        &self,
        selection: &MemoryRecapSelection<'_>,
        reviewed_sha256: &str,
        destination: &Path,
    ) -> Result<MemoryRecapExport> {
        if reviewed_sha256.len() != 64 || !reviewed_sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::InvalidMemory(
                "Use the SHA-256 from the recap preview",
            ));
        }
        if !destination
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("txt"))
        {
            return Err(Error::InvalidMemory(
                "Choose a new recap filename ending in .txt",
            ));
        }
        let recap = self.preview_memory_recap(selection).await?;
        if !recap.sha256.eq_ignore_ascii_case(reviewed_sha256) {
            return Err(Error::InvalidMemory(
                "The recap changed. Preview it again before exporting",
            ));
        }
        let destination = destination.to_owned();
        let reserved = workspace_files(&route_database_path(self)?);
        tokio::task::spawn_blocking(move || {
            let output = available_destination(&destination)?;
            if output.to_str().is_none() {
                return Err(Error::UnsupportedPath(output));
            }
            if reserved.contains(&output) {
                return Err(Error::BackupDestinationInUse(output));
            }
            let parent = output.parent().ok_or(Error::InvalidMemory(
                "Choose a filename inside an existing folder",
            ))?;
            let staged = StagedOutput::new(parent)?;
            staged
                .file()
                .write_all(recap.text.as_bytes())
                .map_err(|error| file_error(staged.path(), error))?;
            let directory_sync_error = staged
                .publish_with_directory_sync(&output)?
                .map(|error| error.to_string());
            Ok(MemoryRecapExport {
                path: output,
                sha256: recap.sha256,
                directory_sync_error,
            })
        })
        .await?
    }
}

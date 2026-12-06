use super::{
    CHECKLIST_ADOPTION_SCHEMA_VERSION, CHECKLIST_REVISION_SCHEMA_VERSION, StoredAdoption,
    existing_workspace_database_path, normalize_shelf_id, read_checklist_pin, read_shelf,
};
use crate::{
    Error, LibraryLocation, RaChecklistReference, Result,
    backup::{StagedOutput, available_destination, file_error},
    paths::workspace_files,
    schema,
    store::ra_library_shelves::read_shelf_notes,
};
use serde::Serialize;
use std::{
    io::{self, BufWriter, Write},
    num::NonZeroU32,
    path::{Path, PathBuf},
};

const SHELF_NOTES_SCHEMA_VERSION: i64 = 56;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaChecklistReadingReference {
    pub output: String,
    pub revision: NonZeroU32,
    pub reference_count: usize,
    pub includes_private_note: bool,
    pub directory_sync_error: Option<String>,
}

impl LibraryLocation {
    /// Export one pinned public definition as a draft offline reference.
    pub async fn export_ra_checklist_reading_reference(
        &self,
        shelf_id: &str,
        revision: Option<NonZeroU32>,
        requested_output: impl AsRef<Path>,
        include_private_note: bool,
    ) -> Result<RaChecklistReadingReference> {
        let shelf_id = normalize_shelf_id(shelf_id)?;
        let path = existing_workspace_database_path(self)?;
        let pool = schema::open_read_only(&path).await?;
        let mut read = pool.begin().await?;
        let (version, _) = schema::inspect_workspace_version(&mut read, &path).await?;
        if version < CHECKLIST_ADOPTION_SCHEMA_VERSION {
            return Err(Error::InvalidWorkspaceSchema(
                "Open this workspace in RAbbitDen to update it before exporting a saved checklist.",
            ));
        }
        read_shelf(&mut read, &shelf_id).await?;
        let (source, revision) = read_checklist_pin(
            &mut read,
            &shelf_id,
            revision,
            version >= CHECKLIST_REVISION_SCHEMA_VERSION,
        )
        .await?
        .ok_or(Error::InvalidRaLibraryShelf(
            "Choose a saved checklist revision on this shelf",
        ))?;
        let note = if include_private_note && version >= SHELF_NOTES_SCHEMA_VERSION {
            let note = read_shelf_notes(&mut read, &shelf_id).await?;
            (!note.is_empty()).then_some(note)
        } else {
            None
        };
        read.commit().await?;
        pool.close().await;

        let requested = requested_output.as_ref().to_owned();
        tokio::task::spawn_blocking(move || {
            write_reference(&path, requested, revision, source, note)
        })
        .await?
    }
}

fn write_reference(
    database: &Path,
    requested: PathBuf,
    revision: NonZeroU32,
    source: StoredAdoption,
    note: Option<String>,
) -> Result<RaChecklistReadingReference> {
    let output = available_destination(&requested)?;
    if workspace_files(database).contains(&output) {
        return Err(Error::BackupDestinationInUse(output));
    }
    let receipt_path = output
        .to_str()
        .ok_or_else(|| Error::UnsupportedPath(output.clone()))?
        .to_owned();
    let parent = output.parent().ok_or_else(|| {
        file_error(
            &output,
            io::Error::other("Choose an output in an existing directory"),
        )
    })?;
    let contents = source.contents()?;
    let staged = StagedOutput::new(parent)?;
    {
        let mut writer = BufWriter::new(staged.file());
        render_reference(&mut writer, revision, &contents, note.as_deref())
            .and_then(|()| writer.flush())
            .map_err(|error| file_error(staged.path(), error))?;
    }
    let directory_sync_error = staged
        .publish_with_directory_sync(&output)?
        .map(|error| error.to_string());
    Ok(RaChecklistReadingReference {
        output: receipt_path,
        revision,
        reference_count: contents
            .groups
            .iter()
            .map(|group| group.entries.len())
            .sum(),
        includes_private_note: note.is_some(),
        directory_sync_error,
    })
}

fn render_reference(
    writer: &mut impl Write,
    revision: NonZeroU32,
    contents: &super::RaAdoptedChecklistContents,
    note: Option<&str>,
) -> io::Result<()> {
    write!(
        writer,
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Saved checklist revision {revision}</title>
<style>
body {{ max-width: 44rem; margin: 2rem auto; padding: 0 1rem; font: 1rem/1.6 system-ui, sans-serif; }}
main, pre {{ overflow-wrap: anywhere; }}
pre {{ white-space: pre-wrap; }}
</style>
</head>
<body>
<main>
<p>Draft offline reference</p>
<h1>Saved checklist revision {revision}</h1>
<p>RetroAchievements game checklist for <bdi>"#
    )?;
    write_html_text(writer, &contents.target_account)?;
    writeln!(writer, "</bdi>.</p>")?;
    for (index, group) in contents.groups.iter().enumerate() {
        writeln!(writer, "<h2>Group {}</h2><ol>", index + 1)?;
        for entry in &group.entries {
            match entry.reference {
                RaChecklistReference::Game { game_id } => {
                    writeln!(writer, "<li>Game {game_id}</li>")?;
                }
                RaChecklistReference::GameSet { game_id, set_id } => {
                    writeln!(writer, "<li>Game {game_id} · Set {set_id}</li>")?;
                }
                RaChecklistReference::Achievement { achievement_id } => {
                    writeln!(writer, "<li>Achievement {achievement_id}</li>")?;
                }
            }
        }
        writeln!(writer, "</ol>")?;
    }
    if let Some(note) = note {
        writeln!(writer, "<h2>Private shelf note</h2>")?;
        write!(writer, "<pre>")?;
        write_html_text(writer, note)?;
        writeln!(writer, "</pre>")?;
    }
    writeln!(writer, "</main>\n</body>\n</html>")
}

fn write_html_text(writer: &mut impl Write, value: &str) -> io::Result<()> {
    let mut start = 0;
    for (index, character) in value.char_indices() {
        let escaped = match character {
            '&' => "&amp;",
            '<' => "&lt;",
            '>' => "&gt;",
            _ => continue,
        };
        writer.write_all(&value.as_bytes()[start..index])?;
        writer.write_all(escaped.as_bytes())?;
        start = index + character.len_utf8();
    }
    writer.write_all(&value.as_bytes()[start..])
}

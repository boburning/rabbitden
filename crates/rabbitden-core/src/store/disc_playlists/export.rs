use super::{
    MAX_MANIFEST_BYTES, MAX_MEMBERS, ProbeSource, disc_format, has_extension, invalid,
    probe_source, relative_target, verify_copy_fingerprint,
};
use crate::{
    Error, Library, Result,
    backup::{StagedOutput, available_destination, file_error},
    paths::open_no_follow,
};
use same_file::Handle;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    io::{self, Write},
    path::{Path, PathBuf},
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscPlaylistExport {
    pub output: String,
    pub sha256: String,
    pub members: Vec<DiscPlaylistExportMember>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub directory_sync_error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscPlaylistExportMember {
    pub copy_id: String,
    pub relative_path: String,
    pub sha256: String,
}

impl Library {
    /// Write a new M3U for the selected current desktop disc copies in the supplied order.
    pub async fn export_disc_playlist(
        &self,
        copy_ids: Vec<String>,
        destination: PathBuf,
    ) -> Result<DiscPlaylistExport> {
        if copy_ids.is_empty() || copy_ids.len() > MAX_MEMBERS {
            return Err(invalid("Select from 1 to 64 disc files"));
        }
        if !has_extension(&destination, "m3u") {
            return Err(invalid("Choose a new file name ending in .m3u"));
        }
        let mut read = self.pool.begin().await?;
        let mut selected = Vec::with_capacity(copy_ids.len());
        for id in copy_ids {
            let source = probe_source(&mut read, &id)
                .await?
                .filter(|source| {
                    source.availability == "present" && disc_format(&source.relative_path)
                })
                .ok_or_else(|| {
                    invalid("Choose present CUE, GDI, TOC, or CHD copies from the desktop library")
                })?;
            selected.push((id, source));
        }
        read.commit().await?;

        let (selected, staged) = tokio::task::spawn_blocking(move || {
            let staged = stage_playlist(&selected, &destination)?;
            Ok::<_, Error>((selected, staged))
        })
        .await??;
        // Keep an inventory refresh or rebind from changing these identities at publication.
        let mut guard = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        for (id, source) in &selected {
            if probe_source(&mut guard, id).await?.as_ref() != Some(source) {
                return Err(invalid(
                    "A selected disc changed in the library. Rescan and select it again",
                ));
            }
        }
        let published = tokio::task::spawn_blocking(move || {
            let result = staged.publish();
            drop(guard);
            result
        })
        .await??;
        Ok(published)
    }
}

struct StagedPlaylist {
    file: StagedOutput,
    parent_identity: Handle,
    destination: PathBuf,
    receipt: DiscPlaylistExport,
}

impl StagedPlaylist {
    fn publish(mut self) -> Result<DiscPlaylistExport> {
        let parent = destination_parent(&self.destination)?;
        if directory_handle(parent)? != self.parent_identity {
            return Err(invalid("The destination folder changed before publication"));
        }
        self.receipt.directory_sync_error = self
            .file
            .publish_with_directory_sync(&self.destination)?
            .map(|error| error.to_string());
        Ok(self.receipt)
    }
}

fn stage_playlist(
    selected: &[(String, ProbeSource)],
    destination: &Path,
) -> Result<StagedPlaylist> {
    let (_, first) = selected
        .first()
        .ok_or_else(|| invalid("Select a disc file"))?;
    let root = Path::new(&first.locator);
    let destination = available_destination(destination)?;
    let parent = destination_parent(&destination)?;
    let playlist_parent = parent
        .strip_prefix(root)
        .map_err(|_| invalid("Save the playlist in the selected discs' registered folder"))?;
    let output = destination
        .to_str()
        .ok_or_else(|| Error::UnsupportedPath(destination.clone()))?
        .to_owned();
    let parent_identity = directory_handle(parent)?;
    let mut text = String::from("#EXTM3U\n");
    let mut verified = HashSet::new();
    let mut members = Vec::with_capacity(selected.len());
    for (id, source) in selected {
        if source.root_id != first.root_id || source.locator != first.locator {
            return Err(invalid("Choose discs from the same registered folder"));
        }
        let path = Path::new(&source.relative_path);
        let relative = path
            .strip_prefix(playlist_parent)
            .map_err(|_| invalid("Save the playlist in a folder containing every selected disc"))?;
        let link = relative
            .to_str()
            .ok_or_else(|| invalid("A selected disc name cannot be represented as an M3U path"))?
            .replace(std::path::MAIN_SEPARATOR, "/");
        let link = format!("./{link}");
        if relative_target(playlist_parent, &link).as_deref() != Some(&source.relative_path) {
            return Err(invalid(
                "A selected disc name cannot be represented as an M3U path",
            ));
        }
        if text.len() + link.len() + 1 > MAX_MANIFEST_BYTES {
            return Err(invalid("The playlist exceeds 64 KiB"));
        }
        if verified.insert(id) {
            let size = u64::try_from(source.size_bytes)
                .map_err(|_| Error::InvalidStoredValue("Negative disc size".into()))?;
            if !verify_copy_fingerprint(root, path, size, &source.sha256)? {
                return Err(file_error(
                    &root.join(path),
                    io::Error::other(
                        "The selected disc changed. Rescan its folder and choose it again",
                    ),
                ));
            }
        }
        text.push_str(&link);
        text.push('\n');
        members.push(DiscPlaylistExportMember {
            copy_id: id.to_owned(),
            relative_path: link,
            sha256: source.sha256.clone(),
        });
    }
    let file = StagedOutput::new(parent)?;
    file.file()
        .write_all(text.as_bytes())
        .map_err(|error| file_error(file.path(), error))?;
    Ok(StagedPlaylist {
        file,
        parent_identity,
        destination,
        receipt: DiscPlaylistExport {
            output,
            sha256: hex::encode(Sha256::digest(text.as_bytes())),
            members,
            directory_sync_error: None,
        },
    })
}

fn destination_parent(path: &Path) -> Result<&Path> {
    path.parent()
        .ok_or_else(|| invalid("Choose an existing destination folder"))
}

fn directory_handle(path: &Path) -> Result<Handle> {
    open_no_follow(path)
        .and_then(Handle::from_file)
        .map_err(|error| file_error(path, error))
}

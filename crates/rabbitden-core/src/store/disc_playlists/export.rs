use super::{
    DiscFileCheck, DiscManifestKind, DiscReference, MAX_MANIFEST_BYTES, MAX_MEMBERS, ProbeSource,
    disc_format, has_extension, invalid, probe_source, relative_target,
};
#[cfg(windows)]
use crate::scanner::observe_launch_copy as observe_input_copy;
#[cfg(not(windows))]
use crate::scanner::observe_verified_copy as observe_input_copy;
use crate::{
    Error, Library, Result,
    backup::{StagedOutput, available_destination, file_error},
    paths::{open_no_follow, try_claim_scan},
    scanner::CopyObservation,
};
use same_file::Handle;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    io::{self, Write},
    path::{Path, PathBuf},
};

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscPlaylistExport {
    pub output: String,
    pub sha256: String,
    pub members: Vec<DiscPlaylistExportMember>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub directory_sync_error: Option<String>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscPlaylistExportMember {
    pub copy_id: String,
    pub relative_path: String,
    pub sha256: String,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub struct DiscPlaylistCopy {
    pub copy_id: String,
    pub sha256: String,
}

impl Library {
    /// Write a new M3U for the selected current desktop disc copies in the supplied order.
    pub async fn export_disc_playlist(
        &self,
        copy_ids: Vec<String>,
        destination: PathBuf,
    ) -> Result<DiscPlaylistExport> {
        validate_export(copy_ids.len(), &destination)?;
        let mut read = self.pool.begin().await?;
        let mut selected = Vec::with_capacity(copy_ids.len());
        for id in copy_ids {
            let source = probe_source(&mut read, &id)
                .await?
                .filter(|source| {
                    source.availability == "present" && disc_format(&source.relative_path)
                })
                .ok_or_else(|| {
                    invalid(
                        "Choose present CCD, CUE, GDI, MDS, TOC or CHD copies from the desktop library",
                    )
                })?;
            selected.push((id, source));
        }
        read.commit().await?;

        self.publish_disc_playlist(selected, None, destination)
            .await
    }

    /// Write a new M3U from a reviewed playlist, preserving its exact disc-copy multiset.
    pub async fn export_reviewed_disc_playlist(
        &self,
        copy_id: String,
        sha256: &str,
        copies: Vec<DiscPlaylistCopy>,
        destination: PathBuf,
    ) -> Result<DiscPlaylistExport> {
        validate_export(copies.len(), &destination)?;
        let kind = DiscManifestKind::Playlist;
        let (manifest, bytes) = self
            .read_selected_disc_manifest(&copy_id, kind, Some(sha256))
            .await?;
        let review = self
            .review_playlist_contents(&copy_id, &manifest, &bytes, DiscFileCheck::Inventory)
            .await?;
        let mut expected = Vec::with_capacity(review.members.len());
        let mut paths = HashMap::new();
        for member in review.members {
            let (DiscReference::RecordedPresent { copy_id, sha256 }, Some(path)) =
                (member.reference, member.relative_path)
            else {
                return Err(invalid(
                    "Every playlist entry must resolve to a present disc copy",
                ));
            };
            paths.insert(copy_id.clone(), path);
            expected.push(DiscPlaylistCopy { copy_id, sha256 });
        }
        let mut requested: Vec<_> = copies.iter().collect();
        requested.sort_unstable();
        expected.sort_unstable();
        if !requested.into_iter().eq(&expected) {
            return Err(invalid(
                "The reviewed disc copies changed. Review the playlist again",
            ));
        }

        let mut read = self.pool.begin().await?;
        let mut selected = Vec::with_capacity(copies.len());
        for copy in copies {
            let source = probe_source(&mut read, &copy.copy_id)
                .await?
                .filter(|source| {
                    source.availability == "present"
                        && source.sha256 == copy.sha256
                        && paths.get(&copy.copy_id) == Some(&source.relative_path)
                        && source.root_id == manifest.source.root_id
                        && source.locator == manifest.source.locator
                        && source.windows_ntfs_identity == manifest.source.windows_ntfs_identity
                })
                .ok_or_else(|| {
                    invalid("The reviewed disc copies changed. Review the playlist again")
                })?;
            selected.push((copy.copy_id, source));
        }
        read.commit().await?;
        self.publish_disc_playlist(selected, Some((copy_id, manifest.source)), destination)
            .await
    }

    async fn publish_disc_playlist(
        &self,
        selected: Vec<(String, ProbeSource)>,
        reviewed_playlist: Option<(String, ProbeSource)>,
        destination: PathBuf,
    ) -> Result<DiscPlaylistExport> {
        let (selected, reviewed_playlist, prepared) = tokio::task::spawn_blocking(move || {
            let mut prepared = prepare_playlist(&selected, &destination)?;
            if let Some((_, source)) = &reviewed_playlist {
                let observation = observe_playlist_file(source)?
                    .ok_or_else(|| DiscManifestKind::Playlist.changed())?;
                prepared.observations.push(observation);
            }
            Ok::<_, Error>((selected, reviewed_playlist, prepared))
        })
        .await??;
        // Scanning the destination root must not see private publication files.
        let database = self.database_path.clone();
        let scan_lock = tokio::task::spawn_blocking(move || try_claim_scan(&database))
            .await??
            .ok_or(Error::ScanInProgress)?;
        // Keep an inventory refresh or rebind from changing these identities at publication.
        let mut guard = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        for (id, source) in &selected {
            if probe_source(&mut guard, id).await?.as_ref() != Some(source) {
                return Err(invalid(
                    "A selected disc changed in the library. Rescan and select it again",
                ));
            }
        }
        if let Some((id, source)) = &reviewed_playlist
            && probe_source(&mut guard, id).await?.as_ref() != Some(source)
        {
            return Err(DiscManifestKind::Playlist.changed());
        }
        let published = tokio::task::spawn_blocking(move || {
            let result = prepared.publish();
            drop(guard);
            drop(scan_lock);
            result
        })
        .await??;
        Ok(published)
    }
}

struct PreparedPlaylist {
    text: String,
    observations: Vec<CopyObservation>,
    parent_identity: Handle,
    destination: PathBuf,
    receipt: DiscPlaylistExport,
}

impl PreparedPlaylist {
    fn publish(mut self) -> Result<DiscPlaylistExport> {
        let parent = destination_parent(&self.destination)?;
        if directory_handle(parent)? != self.parent_identity {
            return Err(invalid("The destination folder changed before publication"));
        }
        let file = StagedOutput::new(parent)?;
        file.file()
            .write_all(self.text.as_bytes())
            .map_err(|error| file_error(file.path(), error))?;
        self.receipt.directory_sync_error = file
            .publish_with_check(&self.destination, || {
                for observation in &self.observations {
                    observation.recheck_before_handoff()?;
                }
                if directory_handle(parent)? != self.parent_identity {
                    return Err(invalid("The destination folder changed before publication"));
                }
                Ok(())
            })?
            .map(|error| error.to_string());
        Ok(self.receipt)
    }
}

fn prepare_playlist(
    selected: &[(String, ProbeSource)],
    destination: &Path,
) -> Result<PreparedPlaylist> {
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
    let mut observations = Vec::new();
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
            let observation = observe_playlist_file(source)?.ok_or_else(|| {
                file_error(
                    &root.join(path),
                    io::Error::other(
                        "The selected disc changed. Rescan its folder and choose it again",
                    ),
                )
            })?;
            observations.push(observation);
        }
        text.push_str(&link);
        text.push('\n');
        members.push(DiscPlaylistExportMember {
            copy_id: id.to_owned(),
            relative_path: link,
            sha256: source.sha256.clone(),
        });
    }
    let sha256 = hex::encode(Sha256::digest(text.as_bytes()));
    Ok(PreparedPlaylist {
        text,
        observations,
        parent_identity,
        destination,
        receipt: DiscPlaylistExport {
            output,
            sha256,
            members,
            directory_sync_error: None,
        },
    })
}

fn validate_export(member_count: usize, destination: &Path) -> Result<()> {
    if !(1..=MAX_MEMBERS).contains(&member_count) {
        return Err(invalid("Select from 1 to 64 disc files"));
    }
    if !has_extension(destination, "m3u") {
        return Err(invalid("Choose a new file name ending in .m3u"));
    }
    Ok(())
}

fn observe_playlist_file(source: &ProbeSource) -> Result<Option<CopyObservation>> {
    let size = u64::try_from(source.size_bytes)
        .map_err(|_| Error::InvalidStoredValue("Negative playlist input size".into()))?;
    observe_input_copy(
        Path::new(&source.locator),
        Path::new(&source.relative_path),
        size,
        &source.sha256,
        source.windows_ntfs_identity.as_deref(),
    )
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[cfg(unix)]
    #[test]
    fn publication_refuses_a_disc_changed_with_its_timestamp_preserved() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let disc = root.join("Disc.chd");
        let output = root.join("Disc.m3u");
        fs::write(&disc, b"first version").unwrap();
        let evidence = ProbeSource {
            root_id: "root".into(),
            locator: root.to_str().unwrap().into(),
            windows_ntfs_identity: None,
            relative_path: "Disc.chd".into(),
            size_bytes: 13,
            sha256: hex::encode(Sha256::digest(b"first version")),
            availability: "present".into(),
        };
        let prepared = prepare_playlist(&[("disc".into(), evidence)], &output).unwrap();
        let modified = fs::metadata(&disc).unwrap().modified().unwrap();
        fs::write(&disc, b"other version").unwrap();
        fs::File::open(&disc)
            .unwrap()
            .set_times(fs::FileTimes::new().set_modified(modified))
            .unwrap();
        assert!(matches!(prepared.publish(), Err(Error::LibraryChanged)));
        assert!(!output.exists());
        assert_eq!(fs::read(&disc).unwrap(), b"other version");
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
    }

    #[tokio::test]
    async fn reviewed_export_preserves_repeated_copies_and_rejects_stale_evidence() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("games");
        fs::create_dir(&root).unwrap();
        let first = root.join("First.chd");
        let second = root.join("Second.chd");
        let original = root.join("Original.m3u");
        let exported = root.join("Reviewed.m3u");
        let rejected = root.join("Rejected.m3u");
        let original_text = b"First.chd\nSecond.chd\nFirst.chd\n";
        fs::write(&first, b"aaa").unwrap();
        fs::write(&second, b"bbb").unwrap();
        fs::write(&original, original_text).unwrap();
        let library = Library::open(temp.path().join("library.sqlite3"))
            .await
            .unwrap();
        library.scan(&root).await.unwrap();
        let snapshot = library.snapshot().await.unwrap();
        let entry = |name| {
            snapshot
                .entries
                .iter()
                .find(|file| file.file_name == name)
                .unwrap()
        };
        let reviewed = entry("Original.m3u");
        let disc = |name| {
            let file = entry(name);
            DiscPlaylistCopy {
                copy_id: file.id.clone(),
                sha256: file.sha256.clone(),
            }
        };
        let reordered = || vec![disc("Second.chd"), disc("First.chd"), disc("First.chd")];
        let receipt = library
            .export_reviewed_disc_playlist(
                reviewed.id.clone(),
                &reviewed.sha256,
                reordered(),
                exported.clone(),
            )
            .await
            .unwrap();
        assert_eq!(
            fs::read(&exported).unwrap(),
            b"#EXTM3U\n./Second.chd\n./First.chd\n./First.chd\n"
        );
        assert_eq!(receipt.members.len(), 3);
        assert_eq!(fs::read(&original).unwrap(), original_text);
        assert_eq!(fs::read(&first).unwrap(), b"aaa");
        assert_eq!(fs::read(&second).unwrap(), b"bbb");

        for invalid_order in [
            vec![disc("First.chd"), disc("Second.chd")],
            vec![disc("Second.chd"), disc("Second.chd"), disc("First.chd")],
        ] {
            let error = library
                .export_reviewed_disc_playlist(
                    reviewed.id.clone(),
                    &reviewed.sha256,
                    invalid_order,
                    rejected.clone(),
                )
                .await
                .unwrap_err();
            assert!(matches!(error, Error::InvalidDiscPlaylist(_)));
            assert!(!rejected.exists());
        }

        fs::write(&second, b"ccc").unwrap();
        library.scan(&root).await.unwrap();
        let error = library
            .export_reviewed_disc_playlist(
                reviewed.id.clone(),
                &reviewed.sha256,
                reordered(),
                rejected.clone(),
            )
            .await
            .unwrap_err();
        assert!(matches!(error, Error::InvalidDiscPlaylist(_)));
        assert!(!rejected.exists());
        assert_eq!(fs::read(&original).unwrap(), original_text);
        assert_eq!(fs::read(&second).unwrap(), b"ccc");
    }

    #[tokio::test]
    async fn an_active_scan_prevents_staging_a_playlist_in_the_registered_root() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("games");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("Disc.chd"), b"disc bytes").unwrap();
        let library = Library::open(temp.path().join("library.sqlite3"))
            .await
            .unwrap();
        library.scan(&root).await.unwrap();
        let disc_id = library.snapshot().await.unwrap().entries.remove(0).id;
        let scan = try_claim_scan(&library.database_path).unwrap().unwrap();
        let error = library
            .export_disc_playlist(vec![disc_id], root.join("Disc.m3u"))
            .await
            .unwrap_err();
        assert!(matches!(error, Error::ScanInProgress));
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
        drop(scan);
    }
}

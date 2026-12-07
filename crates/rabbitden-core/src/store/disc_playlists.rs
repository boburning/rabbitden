use super::ra_identity::{ProbeSource, probe_source};
use crate::{
    Error, ErrorCode, Library, LibraryLocation, Result,
    scanner::{observe_verified_copy, read_verified_prefix},
    schema::{inspect_workspace, open_read_only},
};
use serde::Serialize;
use sqlx::SqlitePool;
use std::{
    collections::{BTreeMap, HashMap, btree_map::Entry},
    path::{Component, Path, PathBuf},
};

mod ccd;
mod chd;
mod cue;
mod export;
mod gdi;
mod mds;
mod ps1_pbp;
mod toc;
mod usb_extreme;
mod wbfs;
pub use ccd::{DiscCcdFile, DiscCcdReview, DiscCcdSidecar};
pub use chd::{DiscChdHeader, DiscChdParentMatch, DiscChdParentReview, DiscChdReview};
pub use cue::{DiscCueFile, DiscCueIndex, DiscCueReview, DiscCueTrack, DiscCueTrackIssue};
pub use export::{DiscPlaylistCopy, DiscPlaylistExport, DiscPlaylistExportMember};
pub use gdi::{DiscGdiInventoryTrack, DiscGdiReview, DiscGdiTrack, DiscGdiTrackExtent};
pub use mds::{DiscMdsFile, DiscMdsReview};
pub use ps1_pbp::DiscPbpReview;
pub use toc::{DiscTocFile, DiscTocReview, DiscTocSourceIssue, DiscTocTrack};
pub use usb_extreme::{
    DiscUsbExtremeEntry, DiscUsbExtremeEntryStatus, DiscUsbExtremeMedia, DiscUsbExtremePart,
    DiscUsbExtremeReview, DiscUsbExtremeSelection,
};
pub use wbfs::{DiscWbfsExtent, DiscWbfsPart, DiscWbfsReview};

const MAX_MANIFEST_BYTES: usize = 64 * 1024;
const MAX_MEMBERS: usize = 64;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscPlaylistReview {
    pub copy_id: String,
    pub sha256: String,
    pub members: Vec<DiscPlaylistMember>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_reviews: Option<BTreeMap<String, DiscPlaylistTrackReview>>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscPlaylistInventory {
    pub copy_id: String,
    pub sha256: String,
    pub members: Vec<DiscPlaylistMember>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum DiscPlaylistTrackReview {
    Ccd { review: DiscCcdReview },
    Cue { review: DiscCueReview },
    Gdi { review: DiscGdiReview },
    Mds { review: DiscMdsReview },
    Toc { review: DiscTocReview },
    Chd { review: DiscChdReview },
    DescriptorChanged,
    Failed { code: ErrorCode, message: String },
}

impl DiscPlaylistTrackReview {
    fn failed(error: Error) -> Self {
        Self::Failed {
            code: error.code(),
            message: error.to_string(),
        }
    }
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscPlaylistMember {
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub disc_number: usize,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub line_number: usize,
    pub relative_path: Option<String>,
    pub reference: DiscReference,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verification: Option<DiscMemberVerification>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscMemberVerification {
    Verified,
    Changed,
    Unavailable,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum DiscReference {
    UnusablePath,
    UnsupportedFormat,
    Unindexed,
    RecordedMissing { copy_id: String, sha256: String },
    RecordedPresent { copy_id: String, sha256: String },
}

struct Reference {
    line: usize,
    target: Option<String>,
}

#[derive(PartialEq, Eq)]
struct IndexedMember {
    relative_path: String,
    id: String,
    sha256: String,
    availability: String,
    size_bytes: i64,
}

impl IndexedMember {
    fn reference(&self) -> DiscReference {
        let copy_id = self.id.clone();
        let sha256 = self.sha256.clone();
        if self.availability == "present" {
            DiscReference::RecordedPresent { copy_id, sha256 }
        } else {
            DiscReference::RecordedMissing { copy_id, sha256 }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DiscFileCheck {
    Inventory,
    Members,
    Tracks,
}

impl From<bool> for DiscFileCheck {
    fn from(verify_files: bool) -> Self {
        if verify_files {
            Self::Members
        } else {
            Self::Inventory
        }
    }
}

#[derive(Clone, Copy)]
enum DiscManifestKind {
    Playlist,
    Ccd,
    Cue,
    Gdi,
    Mds,
    Toc,
}

impl DiscManifestKind {
    fn track_descriptor(path: &Path) -> Option<Self> {
        [Self::Ccd, Self::Cue, Self::Gdi, Self::Mds, Self::Toc]
            .into_iter()
            .find(|kind| has_extension(path, kind.expected_file().0))
    }

    fn error(self, message: &'static str) -> Error {
        match self {
            Self::Playlist => Error::InvalidDiscPlaylist(message),
            Self::Ccd | Self::Cue | Self::Gdi | Self::Mds | Self::Toc => {
                Error::InvalidEmulatorContent(message)
            }
        }
    }

    fn changed(self) -> Error {
        self.error(match self {
            Self::Playlist => {
                "The playlist changed. Rescan its folder and review the playlist again"
            }
            Self::Ccd => "The CCD file changed. Rescan its folder and review the file again",
            Self::Cue => "The CUE sheet changed. Rescan its folder and review the sheet again",
            Self::Gdi => "The GDI file changed. Rescan its folder and review the file again",
            Self::Mds => "The MDS file changed. Rescan its folder and review the file again",
            Self::Toc => "The TOC file changed. Rescan its folder and review the file again",
        })
    }

    fn expected_file(self) -> (&'static str, &'static str) {
        match self {
            Self::Playlist => (
                "m3u",
                "Choose a present M3U playlist from the desktop library",
            ),
            Self::Ccd => ("ccd", "Choose a present CCD file from the desktop library"),
            Self::Cue => ("cue", "Choose a present CUE sheet from the desktop library"),
            Self::Gdi => ("gdi", "Choose a present GDI file from the desktop library"),
            Self::Mds => ("mds", "Choose a present MDS file from the desktop library"),
            Self::Toc => ("toc", "Choose a present TOC file from the desktop library"),
        }
    }
}

#[derive(Clone)]
struct DiscManifest {
    source: ProbeSource,
    size: u64,
    kind: DiscManifestKind,
}

struct DiscFileIndex {
    entries: HashMap<String, IndexedMember>,
    verification: HashMap<String, DiscMemberVerification>,
    chd_reviews: BTreeMap<String, DiscPlaylistTrackReview>,
}

impl DiscFileIndex {
    fn reference(&self, target: Option<&str>, supported: bool) -> DiscReference {
        let Some(target) = target else {
            return DiscReference::UnusablePath;
        };
        if !supported {
            return DiscReference::UnsupportedFormat;
        }
        self.entries
            .get(target)
            .map_or(DiscReference::Unindexed, IndexedMember::reference)
    }

    fn verification(
        &self,
        target: Option<&str>,
        supported: bool,
    ) -> Option<DiscMemberVerification> {
        if supported {
            return self.verification.get(target?).copied();
        }
        None
    }

    fn verified_size(&self, target: Option<&str>, supported: bool) -> Option<u64> {
        if !matches!(
            self.verification(target, supported),
            Some(DiscMemberVerification::Verified)
        ) {
            return None;
        }
        u64::try_from(self.entries.get(target?)?.size_bytes).ok()
    }
}

impl Library {
    /// Read a scanned M3U and look up its local disc references in the same folder's inventory.
    pub async fn inspect_disc_playlist(&self, copy_id: &str) -> Result<DiscPlaylistReview> {
        self.review_disc_playlist(copy_id, DiscFileCheck::Inventory, None)
            .await
    }

    /// Inspect the selected playlist and optionally verify its indexed disc files.
    pub async fn inspect_selected_disc_playlist(
        &self,
        copy_id: &str,
        sha256: &str,
        verify_files: bool,
    ) -> Result<DiscPlaylistInventory> {
        let review = self
            .review_disc_playlist(copy_id, verify_files.into(), Some(sha256))
            .await?;
        Ok(DiscPlaylistInventory {
            copy_id: review.copy_id,
            sha256: review.sha256,
            members: review.members,
        })
    }

    /// Also verify the current bytes of each indexed playlist reference.
    pub async fn verify_disc_playlist_members(&self, copy_id: &str) -> Result<DiscPlaylistReview> {
        self.review_disc_playlist(copy_id, DiscFileCheck::Members, None)
            .await
    }

    /// Verify playlist members, their track and sidecar files, and CHD headers.
    pub async fn verify_disc_playlist_tracks(&self, copy_id: &str) -> Result<DiscPlaylistReview> {
        self.review_disc_playlist(copy_id, DiscFileCheck::Tracks, None)
            .await
    }

    /// Verify the selected playlist and its referenced tracks, sidecars and CHD headers.
    pub async fn verify_selected_disc_playlist_tracks(
        &self,
        copy_id: &str,
        sha256: &str,
    ) -> Result<DiscPlaylistReview> {
        self.review_disc_playlist(copy_id, DiscFileCheck::Tracks, Some(sha256))
            .await
    }

    async fn review_disc_playlist(
        &self,
        copy_id: &str,
        check: DiscFileCheck,
        selected_sha256: Option<&str>,
    ) -> Result<DiscPlaylistReview> {
        let (manifest, bytes) = self
            .read_selected_disc_manifest(copy_id, DiscManifestKind::Playlist, selected_sha256)
            .await?;
        self.review_playlist_contents(copy_id, &manifest, &bytes, check)
            .await
    }

    async fn review_playlist_contents(
        &self,
        copy_id: &str,
        manifest: &DiscManifest,
        bytes: &[u8],
        check: DiscFileCheck,
    ) -> Result<DiscPlaylistReview> {
        let references = parse_members(bytes, Path::new(&manifest.source.relative_path))?;
        let paths = references
            .iter()
            .filter_map(|entry| entry.target.as_deref())
            .filter(|target| disc_format(target))
            .collect::<Vec<_>>();
        let index = self
            .disc_file_index(copy_id, manifest, &paths, check)
            .await?;
        let members: Vec<_> = references
            .into_iter()
            .enumerate()
            .map(|(number, entry)| {
                let target = entry.target.as_deref();
                let supported = target.is_some_and(disc_format);
                DiscPlaylistMember {
                    disc_number: number + 1,
                    line_number: entry.line,
                    reference: index.reference(target, supported),
                    verification: index.verification(target, supported),
                    relative_path: entry.target,
                }
            })
            .collect();
        let track_reviews = if check == DiscFileCheck::Tracks {
            let mut reviews = index.chd_reviews;
            self.review_playlist_descriptors(&manifest.source, &members, &mut reviews)
                .await?;
            if !reviews.is_empty() {
                let (current, _) = self
                    .read_disc_manifest(copy_id, DiscManifestKind::Playlist)
                    .await?;
                if current.source != manifest.source {
                    return Err(manifest.kind.changed());
                }
            }
            Some(reviews)
        } else {
            None
        };
        Ok(DiscPlaylistReview {
            copy_id: copy_id.into(),
            sha256: manifest.source.sha256.clone(),
            members,
            track_reviews,
        })
    }

    async fn review_playlist_descriptors(
        &self,
        playlist: &ProbeSource,
        members: &[DiscPlaylistMember],
        reviews: &mut BTreeMap<String, DiscPlaylistTrackReview>,
    ) -> Result<()> {
        for member in members {
            let DiscReference::RecordedPresent { copy_id, sha256 } = &member.reference else {
                continue;
            };
            if !matches!(member.verification, Some(DiscMemberVerification::Verified)) {
                continue;
            }
            let Some(path) = member.relative_path.as_deref().map(Path::new) else {
                continue;
            };
            let Some(kind) = DiscManifestKind::track_descriptor(path) else {
                continue;
            };
            let Entry::Vacant(entry) = reviews.entry(copy_id.clone()) else {
                continue;
            };
            let result = self
                .review_playlist_descriptor(playlist, path, copy_id, sha256, kind)
                .await;
            if matches!(result, Err(Error::RootBindingChanged)) {
                return Err(Error::RootBindingChanged);
            }
            entry.insert(result.unwrap_or_else(DiscPlaylistTrackReview::failed));
        }
        Ok(())
    }

    async fn review_playlist_descriptor(
        &self,
        playlist: &ProbeSource,
        path: &Path,
        copy_id: &str,
        expected_sha256: &str,
        kind: DiscManifestKind,
    ) -> Result<DiscPlaylistTrackReview> {
        let source = self.disc_manifest_source(copy_id, kind).await?;
        if source.sha256 != expected_sha256
            || Path::new(&source.relative_path) != path
            || source.root_id != playlist.root_id
            || source.locator != playlist.locator
            || source.windows_ntfs_identity != playlist.windows_ntfs_identity
        {
            return Ok(DiscPlaylistTrackReview::DescriptorChanged);
        }
        let (manifest, bytes) = Self::read_disc_manifest_bytes(source, kind).await?;
        match kind {
            DiscManifestKind::Ccd => {
                let review = self
                    .review_disc_ccd(copy_id, &manifest, &bytes, true)
                    .await?;
                Ok(DiscPlaylistTrackReview::Ccd { review })
            }
            DiscManifestKind::Cue => {
                let review = self
                    .review_disc_cue(copy_id, &manifest, &bytes, true)
                    .await?;
                Ok(DiscPlaylistTrackReview::Cue { review })
            }
            DiscManifestKind::Gdi => {
                let review = self
                    .review_disc_gdi(copy_id, &manifest, &bytes, true)
                    .await?;
                Ok(DiscPlaylistTrackReview::Gdi { review })
            }
            DiscManifestKind::Mds => {
                let review = self
                    .review_mds_data(copy_id, &manifest, &bytes, true)
                    .await?;
                Ok(DiscPlaylistTrackReview::Mds { review })
            }
            DiscManifestKind::Toc => {
                let review = self
                    .review_disc_toc(copy_id, &manifest, &bytes, true)
                    .await?;
                Ok(DiscPlaylistTrackReview::Toc { review })
            }
            DiscManifestKind::Playlist => {
                unreachable!("only supported playlist track descriptors are selected")
            }
        }
    }

    async fn read_disc_manifest(
        &self,
        copy_id: &str,
        kind: DiscManifestKind,
    ) -> Result<(DiscManifest, Vec<u8>)> {
        self.read_selected_disc_manifest(copy_id, kind, None).await
    }

    async fn read_selected_disc_manifest(
        &self,
        copy_id: &str,
        kind: DiscManifestKind,
        selected_sha256: Option<&str>,
    ) -> Result<(DiscManifest, Vec<u8>)> {
        let source = self.disc_manifest_source(copy_id, kind).await?;
        if selected_sha256.is_some_and(|expected| expected != source.sha256) {
            return Err(kind.changed());
        }
        Self::read_disc_manifest_bytes(source, kind).await
    }

    async fn disc_manifest_source(
        &self,
        copy_id: &str,
        kind: DiscManifestKind,
    ) -> Result<ProbeSource> {
        let (_, expected) = kind.expected_file();
        let mut read = self.pool.acquire().await?;
        probe_source(&mut read, copy_id)
            .await?
            .filter(|source| source.availability == "present")
            .ok_or_else(|| kind.error(expected))
    }

    async fn read_disc_manifest_bytes(
        source: ProbeSource,
        kind: DiscManifestKind,
    ) -> Result<(DiscManifest, Vec<u8>)> {
        let (extension, _) = kind.expected_file();
        let path = Path::new(&source.relative_path);
        if !has_extension(path, extension) {
            return Err(kind.error(match kind {
                DiscManifestKind::Playlist => "Choose an M3U playlist",
                DiscManifestKind::Ccd => "Choose a CCD file",
                DiscManifestKind::Cue => "Choose a CUE sheet",
                DiscManifestKind::Gdi => "Choose a GDI file",
                DiscManifestKind::Mds => "Choose an MDS file",
                DiscManifestKind::Toc => "Choose a TOC file",
            }));
        }
        let size = u64::try_from(source.size_bytes)
            .map_err(|_| Error::InvalidStoredValue("Negative disc manifest size".into()))?;
        if size > MAX_MANIFEST_BYTES as u64 {
            return Err(kind.error(match kind {
                DiscManifestKind::Playlist => "Choose an M3U playlist of 64 KiB or less",
                DiscManifestKind::Ccd => "Choose a CCD file of 64 KiB or less",
                DiscManifestKind::Cue => "Choose a CUE sheet of 64 KiB or less",
                DiscManifestKind::Gdi => "Choose a GDI file of 64 KiB or less",
                DiscManifestKind::Mds => "Choose an MDS file of 64 KiB or less",
                DiscManifestKind::Toc => "Choose a TOC file of 64 KiB or less",
            }));
        }

        tokio::task::spawn_blocking(move || {
            let bytes = read_verified_prefix::<MAX_MANIFEST_BYTES>(
                Path::new(&source.locator),
                Path::new(&source.relative_path),
                size,
                &source.sha256,
                source.windows_ntfs_identity.as_deref(),
            )?
            .ok_or_else(|| kind.changed())?;
            Ok((DiscManifest { source, size, kind }, bytes))
        })
        .await?
    }

    async fn disc_file_index(
        &self,
        copy_id: &str,
        manifest: &DiscManifest,
        paths: &[&str],
        check: DiscFileCheck,
    ) -> Result<DiscFileIndex> {
        let paths_json = serde_json::to_string(paths)?;
        let indexed = indexed_disc_files(
            &self.pool,
            copy_id,
            &manifest.source,
            &paths_json,
            manifest.kind.changed(),
        )
        .await?;
        let (indexed, verification, chd_reviews) = if check != DiscFileCheck::Inventory {
            let checked_manifest = manifest.clone();
            let (indexed, verification, chd_reviews) = tokio::task::spawn_blocking(move || {
                let source = &checked_manifest.source;
                let root = Path::new(&source.locator);
                let ntfs_key = source.windows_ntfs_identity.as_deref();
                let mut verification = HashMap::new();
                let mut chd_reviews = BTreeMap::new();
                for member in &indexed {
                    let size = u64::try_from(member.size_bytes)
                        .map_err(|_| Error::InvalidStoredValue("Negative disc size".into()))?;
                    let path = Path::new(&member.relative_path);
                    let verified = if check == DiscFileCheck::Tracks
                        && member.availability == "present"
                        && has_extension(path, "chd")
                    {
                        read_verified_prefix::<{ chd::HEADER_BYTES }>(
                            root,
                            path,
                            size,
                            &member.sha256,
                            ntfs_key,
                        )
                        .map(|bytes| {
                            let Some(bytes) = bytes else {
                                return false;
                            };
                            let review = DiscChdReview::from_verified_bytes(
                                member.id.clone(),
                                member.sha256.clone(),
                                size,
                                &bytes,
                            )
                            .map(|review| DiscPlaylistTrackReview::Chd { review })
                            .unwrap_or_else(DiscPlaylistTrackReview::failed);
                            chd_reviews.insert(member.id.clone(), review);
                            true
                        })
                    } else {
                        read_verified_prefix::<0>(root, path, size, &member.sha256, ntfs_key)
                            .map(|prefix| prefix.is_some())
                    };
                    let status = match verified {
                        Ok(true) => DiscMemberVerification::Verified,
                        Ok(false) => DiscMemberVerification::Changed,
                        Err(Error::RootBindingChanged) => return Err(Error::RootBindingChanged),
                        Err(_) => DiscMemberVerification::Unavailable,
                    };
                    verification.insert(member.relative_path.clone(), status);
                }
                if read_verified_prefix::<0>(
                    root,
                    Path::new(&source.relative_path),
                    checked_manifest.size,
                    &source.sha256,
                    ntfs_key,
                )?
                .is_none()
                {
                    return Err(checked_manifest.kind.changed());
                }
                Ok((indexed, verification, chd_reviews))
            })
            .await??;
            if indexed_disc_files(
                &self.pool,
                copy_id,
                &manifest.source,
                &paths_json,
                manifest.kind.changed(),
            )
            .await?
                != indexed
            {
                return Err(manifest.kind.error(match manifest.kind {
                    DiscManifestKind::Playlist => {
                        "The disc inventory changed. Review the playlist again"
                    }
                    DiscManifestKind::Ccd => {
                        "The disc inventory changed. Review the CCD file again"
                    }
                    DiscManifestKind::Cue => {
                        "The disc inventory changed. Review the CUE sheet again"
                    }
                    DiscManifestKind::Gdi => {
                        "The disc inventory changed. Review the GDI file again"
                    }
                    DiscManifestKind::Mds => {
                        "The disc inventory changed. Review the MDS file again"
                    }
                    DiscManifestKind::Toc => {
                        "The disc inventory changed. Review the TOC file again"
                    }
                }));
            }
            (indexed, verification, chd_reviews)
        } else {
            (indexed, HashMap::new(), BTreeMap::new())
        };
        let entries = indexed
            .into_iter()
            .map(|entry| (entry.relative_path.clone(), entry))
            .collect();
        Ok(DiscFileIndex {
            entries,
            verification,
            chd_reviews,
        })
    }
}

async fn indexed_disc_files(
    pool: &SqlitePool,
    copy_id: &str,
    source: &ProbeSource,
    paths_json: &str,
    changed: Error,
) -> Result<Vec<IndexedMember>> {
    let mut read = pool.begin().await?;
    if probe_source(&mut read, copy_id).await?.as_ref() != Some(source) {
        return Err(changed);
    }
    let rows = sqlx::query_as!(
        IndexedMember,
        "SELECT relative_path, id, sha256, availability, size_bytes FROM library_entries
             WHERE root_id = ? AND relative_path IN (SELECT value FROM json_each(?))
             ORDER BY relative_path",
        source.root_id,
        paths_json
    )
    .fetch_all(&mut *read)
    .await?;
    read.commit().await?;
    Ok(rows)
}

async fn open_disc_review_workspace(
    location: &LibraryLocation,
    update_message: &'static str,
) -> Result<SqlitePool> {
    let path = match location {
        LibraryLocation::Channel(channel) => channel.checked_database_path()?,
        LibraryLocation::Explicit(path) => {
            std::fs::canonicalize(path).map_err(|source| Error::Io {
                path: path.clone(),
                source,
            })?
        }
    };
    let pool = open_read_only(&path).await?;
    let mut read = pool.begin().await?;
    if !inspect_workspace(&mut read, &path).await? {
        return Err(Error::InvalidWorkspaceSchema(update_message));
    }
    read.commit().await?;
    Ok(pool)
}

fn verify_indexed_disc_files(
    source: &ProbeSource,
    indexed: &[IndexedMember],
) -> Result<HashMap<String, DiscMemberVerification>> {
    let root = Path::new(&source.locator);
    let mut verification = HashMap::new();
    let mut observations = Vec::new();
    for member in indexed {
        let size = u64::try_from(member.size_bytes)
            .map_err(|_| Error::InvalidStoredValue("Negative disc file size".into()))?;
        let path = &member.relative_path;
        let status = match observe_verified_copy(
            root,
            Path::new(path),
            size,
            &member.sha256,
            source.windows_ntfs_identity.as_deref(),
        ) {
            Ok(Some(observation)) => {
                observations.push((path, observation));
                DiscMemberVerification::Verified
            }
            Ok(None) => DiscMemberVerification::Changed,
            Err(Error::RootBindingChanged) => return Err(Error::RootBindingChanged),
            Err(_) => DiscMemberVerification::Unavailable,
        };
        verification.insert(path.clone(), status);
    }
    for (path, observation) in observations {
        if observation.recheck().is_err() {
            verification.insert(path.clone(), DiscMemberVerification::Unavailable);
        }
    }
    Ok(verification)
}

fn parse_members(bytes: &[u8], path: &Path) -> Result<Vec<Reference>> {
    let text =
        std::str::from_utf8(bytes).map_err(|_| invalid("Save the playlist as UTF-8 text"))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let parent = path
        .parent()
        .ok_or_else(|| DiscManifestKind::Playlist.changed())?;
    let members = text
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty() && !line.starts_with('#'))
        .take(MAX_MEMBERS + 1)
        .map(|(index, line)| Reference {
            line: index + 1,
            target: relative_target(parent, line),
        })
        .collect::<Vec<_>>();
    if members.is_empty() || members.len() > MAX_MEMBERS {
        return Err(invalid("List from 1 to 64 disc files in the playlist"));
    }
    Ok(members)
}

fn relative_target(parent: &Path, member: &str) -> Option<String> {
    let member = member.replace('\\', "/");
    if member.starts_with('/')
        || member.ends_with('/')
        || member.contains(':')
        || member.chars().any(char::is_control)
        || member.rsplit('/').next() == Some(".")
    {
        return None;
    }
    let mut relative = PathBuf::from(parent);
    for part in Path::new(&member).components() {
        match part {
            Component::CurDir => (),
            Component::Normal(name) => relative.push(name),
            _ => return None,
        }
    }
    relative
        .to_str()
        .filter(|path| !path.is_empty())
        .map(str::to_owned)
}

fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension()
        .is_some_and(|value| value.eq_ignore_ascii_case(extension))
}

fn disc_format(target: &str) -> bool {
    let path = Path::new(target);
    DiscManifestKind::track_descriptor(path).is_some() || has_extension(path, "chd")
}

fn invalid(message: &'static str) -> Error {
    Error::InvalidDiscPlaylist(message)
}

#[cfg(test)]
mod tests {
    use super::{
        DiscManifestKind, DiscMemberVerification, DiscPlaylistTrackReview, DiscReference, Error,
        Library,
    };
    use std::{collections::BTreeMap, fs};

    #[tokio::test]
    async fn playlist_checks_later_clonecd_sidecars_after_an_invalid_descriptor() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        fs::create_dir_all(games.join("Late")).unwrap();
        let contents = "first.cue\ninvalid.ccd\nChanged.ccd\nLate/last.CCD\nLate/last.CCD\n";
        let playlist = games.join("Order.m3u");
        fs::write(&playlist, contents).unwrap();
        fs::write(
            games.join("first.cue"),
            "FILE \"first.bin\" BINARY\nTRACK 01 MODE1/2352\nINDEX 01 00:00:00\n",
        )
        .unwrap();
        fs::write(games.join("first.bin"), [0; 2352]).unwrap();
        let control = "[CloneCD]\nVersion=3\n[Disc]\nTocEntries=4\n";
        fs::write(games.join("invalid.ccd"), b"invalid CCD").unwrap();
        let changed = games.join("Changed.ccd");
        fs::write(&changed, control).unwrap();
        fs::write(games.join("Late/last.CCD"), control).unwrap();
        let data = games.join("Late/last.IMG");
        let subchannel = games.join("Late/last.SUB");
        fs::write(&data, [0; 2352]).unwrap();
        fs::write(&subchannel, [0; 96]).unwrap();
        let library = Library::open(temp.path().join("workspace.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let snapshot = library.snapshot().await.unwrap();
        let find = |name| {
            snapshot
                .entries
                .iter()
                .find(|item| item.file_name == name)
                .unwrap()
        };
        fs::write(&changed, control.replace("Version=3", "Version=2")).unwrap();
        fs::write(&data, [1; 2352]).unwrap();
        fs::remove_file(&subchannel).unwrap();

        let selected = find("Order.m3u");
        let direct = library
            .verify_disc_playlist_members(&selected.id)
            .await
            .unwrap();
        assert!(direct.track_reviews.is_none());
        assert!(matches!(
            direct.members[2].verification,
            Some(DiscMemberVerification::Changed)
        ));
        assert!(matches!(
            direct.members[3].verification,
            Some(DiscMemberVerification::Verified)
        ));
        let review = library
            .verify_disc_playlist_tracks(&selected.id)
            .await
            .unwrap();
        assert_eq!(
            review
                .members
                .iter()
                .filter_map(|member| member.relative_path.as_deref())
                .collect::<Vec<_>>(),
            contents
                .lines()
                .map(|line| {
                    if line.starts_with("Late/") {
                        find("last.CCD").relative_path.as_str()
                    } else {
                        line
                    }
                })
                .collect::<Vec<_>>()
        );
        let tracks = review.track_reviews.unwrap();
        assert_eq!(tracks.len(), 3);
        assert!(matches!(
            &tracks[&find("invalid.ccd").id],
            DiscPlaylistTrackReview::Failed { .. }
        ));
        assert!(!tracks.contains_key(&find("Changed.ccd").id));
        let DiscPlaylistTrackReview::Ccd { review } = &tracks[&find("last.CCD").id] else {
            panic!("Expected a review of the later CloneCD disc");
        };
        assert!(matches!(
            review.data.files[0].verification,
            Some(DiscMemberVerification::Changed)
        ));
        assert!(matches!(
            review.subchannel.files[0].verification,
            Some(DiscMemberVerification::Unavailable)
        ));
        assert_eq!(fs::read_to_string(playlist).unwrap(), contents);
        assert_eq!(fs::read(data).unwrap(), vec![1; 2352]);
        assert!(!subchannel.exists());
    }

    #[tokio::test]
    async fn selected_playlist_review_refuses_changed_manifest_and_keeps_inventory_order() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        fs::create_dir(&games).unwrap();
        let playlist = games.join("discs.m3u");
        fs::write(
            &playlist,
            "#EXTM3U\nfirst.cue\nmissing.cue\nnotes.txt\n../outside.cue\n",
        )
        .unwrap();
        fs::write(games.join("first.cue"), b"synthetic descriptor").unwrap();

        let library = Library::open(temp.path().join("workspace.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let snapshot = library.snapshot().await.unwrap();
        let selected = snapshot
            .entries
            .iter()
            .find(|entry| entry.file_name == "discs.m3u")
            .unwrap();
        let review = library
            .inspect_selected_disc_playlist(&selected.id, &selected.sha256, false)
            .await
            .unwrap();
        assert_eq!(review.sha256, selected.sha256);
        assert_eq!(review.copy_id, selected.id);
        assert_eq!(
            review
                .members
                .iter()
                .map(|member| member.line_number)
                .collect::<Vec<_>>(),
            [2, 3, 4, 5]
        );
        assert!(matches!(
            review.members[0].reference,
            DiscReference::RecordedPresent { .. }
        ));
        assert!(matches!(
            review.members[1].reference,
            DiscReference::Unindexed
        ));
        assert!(matches!(
            review.members[2].reference,
            DiscReference::UnsupportedFormat
        ));
        assert!(matches!(
            review.members[3].reference,
            DiscReference::UnusablePath
        ));
        assert!(
            review
                .members
                .iter()
                .all(|member| member.verification.is_none())
        );

        fs::write(
            &playlist,
            "#EXTM3U\nother.cue\nmissing.cue\nnotes.txt\n../outside.cue\n",
        )
        .unwrap();
        let changed = library
            .inspect_selected_disc_playlist(&selected.id, &selected.sha256, false)
            .await;
        assert!(
            matches!(changed, Err(Error::InvalidDiscPlaylist(message)) if message.starts_with("The playlist changed"))
        );
        assert!(matches!(
            library.verify_selected_disc_playlist_tracks(&selected.id, &selected.sha256).await,
            Err(Error::InvalidDiscPlaylist(message)) if message.starts_with("The playlist changed")
        ));
        library.scan(&games).await.unwrap();
        assert!(matches!(
            library.verify_selected_disc_playlist_tracks(&selected.id, &selected.sha256).await,
            Err(Error::InvalidDiscPlaylist(message)) if message.starts_with("The playlist changed")
        ));
        let stale = library
            .inspect_selected_disc_playlist(&selected.id, &selected.sha256, false)
            .await;
        assert!(
            matches!(stale, Err(Error::InvalidDiscPlaylist(message)) if message.starts_with("The playlist changed"))
        );
    }

    #[tokio::test]
    async fn selected_playlist_verification_keeps_direct_file_states_in_order() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        fs::create_dir(&games).unwrap();
        let playlist = games.join("discs.m3u");
        let contents = "first.cue\nchanged.gdi\nremoved.toc\nfirst.cue\nnew.cue\n";
        fs::write(&playlist, contents).unwrap();
        for name in ["first.cue", "changed.gdi", "removed.toc"] {
            fs::write(games.join(name), b"abcd").unwrap();
        }
        let library = Library::open(temp.path().join("workspace.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let snapshot = library.snapshot().await.unwrap();
        let entry = snapshot
            .entries
            .iter()
            .find(|item| item.file_name == "discs.m3u")
            .unwrap();
        fs::write(games.join("changed.gdi"), b"EFGH").unwrap();
        fs::remove_file(games.join("removed.toc")).unwrap();

        let review = library
            .inspect_selected_disc_playlist(&entry.id, &entry.sha256, true)
            .await
            .unwrap();
        assert_eq!(review.copy_id, entry.id);
        assert_eq!(review.sha256, entry.sha256);
        assert_eq!(
            review
                .members
                .iter()
                .filter_map(|member| member.relative_path.as_deref())
                .collect::<Vec<_>>(),
            [
                "first.cue",
                "changed.gdi",
                "removed.toc",
                "first.cue",
                "new.cue"
            ]
        );
        assert!(matches!(
            review
                .members
                .iter()
                .map(|member| member.verification)
                .collect::<Vec<_>>()
                .as_slice(),
            [
                Some(DiscMemberVerification::Verified),
                Some(DiscMemberVerification::Changed),
                Some(DiscMemberVerification::Unavailable),
                Some(DiscMemberVerification::Verified),
                None,
            ]
        ));
        assert!(
            review.members[..4]
                .iter()
                .all(|member| matches!(member.reference, DiscReference::RecordedPresent { .. }))
        );
        assert!(matches!(
            review.members[4].reference,
            DiscReference::Unindexed
        ));
        assert_eq!(fs::read_to_string(&playlist).unwrap(), contents);

        fs::write(&playlist, contents.replace("first.cue", "other.cue")).unwrap();
        assert!(matches!(
            library.inspect_selected_disc_playlist(&entry.id, &entry.sha256, true).await,
            Err(Error::InvalidDiscPlaylist(message)) if message.starts_with("The playlist changed")
        ));
    }

    #[tokio::test]
    async fn playlist_track_review_refuses_a_descriptor_replaced_during_a_rescan() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        fs::create_dir(&games).unwrap();
        fs::write(games.join("discs.m3u"), "first.cue\nsecond.cue\n").unwrap();
        let first = games.join("first.cue");
        let valid_cue = "FILE track.bin BINARY\n";
        fs::write(&first, valid_cue).unwrap();
        fs::write(games.join("second.cue"), valid_cue).unwrap();
        fs::write(games.join("track.bin"), b"synthetic track").unwrap();

        let library = Library::open(temp.path().join("workspace/library.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let snapshot = library.snapshot().await.unwrap();
        let id = |name: &str| {
            snapshot
                .entries
                .iter()
                .find(|file| file.file_name == name)
                .unwrap()
                .id
                .as_str()
        };
        let playlist = library
            .verify_disc_playlist_members(id("discs.m3u"))
            .await
            .unwrap();
        let source = library
            .disc_manifest_source(id("discs.m3u"), DiscManifestKind::Playlist)
            .await
            .unwrap();
        fs::write(&first, "FILE malformed\n").unwrap();
        library.scan(&games).await.unwrap();

        let mut tracks = BTreeMap::new();
        library
            .review_playlist_descriptors(&source, &playlist.members, &mut tracks)
            .await
            .unwrap();
        assert!(matches!(
            tracks[id("first.cue")],
            DiscPlaylistTrackReview::DescriptorChanged
        ));
        let DiscPlaylistTrackReview::Cue { review } = &tracks[id("second.cue")] else {
            panic!("Expected track results for the second descriptor");
        };
        assert_eq!(review.files.len(), 1);
        assert!(matches!(
            review.files[0].verification,
            Some(super::DiscMemberVerification::Verified)
        ));
    }
}

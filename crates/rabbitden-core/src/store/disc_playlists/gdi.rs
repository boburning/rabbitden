use super::{
    DiscManifest, DiscManifestKind, DiscMemberVerification, DiscReference, relative_target,
};
use crate::{Library, Result};
use serde::Serialize;
use std::path::Path;

const MAX_TRACKS: usize = 99;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscGdiReview {
    pub copy_id: String,
    pub sha256: String,
    pub tracks: Vec<DiscGdiTrack>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscGdiInventory {
    pub copy_id: String,
    pub sha256: String,
    pub tracks: Vec<DiscGdiInventoryTrack>,
}

impl From<DiscGdiReview> for DiscGdiInventory {
    fn from(review: DiscGdiReview) -> Self {
        Self {
            copy_id: review.copy_id,
            sha256: review.sha256,
            tracks: review
                .tracks
                .into_iter()
                .map(|track| track.inventory)
                .collect(),
        }
    }
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscGdiInventoryTrack {
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub track_number: usize,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub line_number: usize,
    pub start_sector: u32,
    pub track_type: u32,
    pub sector_size: u32,
    pub file_offset: u32,
    pub relative_path: Option<String>,
    pub reference: DiscReference,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verification: Option<DiscMemberVerification>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscGdiTrack {
    #[serde(flatten)]
    pub inventory: DiscGdiInventoryTrack,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_extent: Option<DiscGdiTrackExtent>,
}

#[derive(Debug, Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum DiscGdiTrackExtent {
    OffsetBeyondEnd {
        file_bytes: u64,
    },
    NoCompleteSector {
        remaining_bytes: u64,
    },
    Sectors {
        complete_sectors: u64,
        trailing_bytes: u64,
    },
}

struct GdiTrack {
    track_number: usize,
    line_number: usize,
    start_sector: u32,
    track_type: u32,
    sector_size: u32,
    file_offset: u32,
    relative_path: Option<String>,
}

impl GdiTrack {
    fn file_extent(&self, file_bytes: u64) -> DiscGdiTrackExtent {
        let Some(remaining_bytes) = file_bytes.checked_sub(u64::from(self.file_offset)) else {
            return DiscGdiTrackExtent::OffsetBeyondEnd { file_bytes };
        };
        let sector_size = u64::from(self.sector_size);
        if remaining_bytes < sector_size {
            return DiscGdiTrackExtent::NoCompleteSector { remaining_bytes };
        }
        DiscGdiTrackExtent::Sectors {
            complete_sectors: remaining_bytes / sector_size,
            trailing_bytes: remaining_bytes % sector_size,
        }
    }

    fn supported(&self) -> bool {
        matches!(
            (self.track_type, self.sector_size),
            (0, 2352) | (4, 2048 | 2352)
        )
    }
}

impl Library {
    /// Inspect the ordered track relationships in a scanned Dreamcast GDI file.
    pub async fn inspect_disc_gdi(
        &self,
        copy_id: &str,
        verify_files: bool,
    ) -> Result<DiscGdiReview> {
        let (manifest, bytes) = self
            .read_disc_manifest(copy_id, DiscManifestKind::Gdi)
            .await?;
        self.review_disc_gdi(copy_id, &manifest, &bytes, verify_files)
            .await
    }

    /// Inspect the selected GDI descriptor and optionally verify its indexed track files.
    pub async fn inspect_selected_disc_gdi(
        &self,
        copy_id: &str,
        source_sha256: &str,
        verify_files: bool,
    ) -> Result<DiscGdiInventory> {
        let (manifest, bytes) = self
            .read_selected_disc_manifest(copy_id, DiscManifestKind::Gdi, Some(source_sha256))
            .await?;
        let review = self
            .review_disc_gdi(copy_id, &manifest, &bytes, verify_files)
            .await?;
        Ok(review.into())
    }

    pub(super) async fn review_disc_gdi(
        &self,
        copy_id: &str,
        manifest: &DiscManifest,
        bytes: &[u8],
        verify_files: bool,
    ) -> Result<DiscGdiReview> {
        let tracks = parse_tracks(bytes, Path::new(&manifest.source.relative_path))?;
        let paths = tracks
            .iter()
            .filter(|track| track.supported())
            .filter_map(|track| track.relative_path.as_deref())
            .collect::<Vec<_>>();
        let index = self
            .disc_file_index(copy_id, manifest, &paths, verify_files.into())
            .await?;
        let tracks = tracks
            .into_iter()
            .map(|track| {
                let target = track.relative_path.as_deref();
                let supported = track.supported();
                let verification = index.verification(target, supported);
                let file_extent = index
                    .verified_size(target, supported)
                    .map(|size| track.file_extent(size));
                DiscGdiTrack {
                    inventory: DiscGdiInventoryTrack {
                        track_number: track.track_number,
                        line_number: track.line_number,
                        start_sector: track.start_sector,
                        track_type: track.track_type,
                        sector_size: track.sector_size,
                        file_offset: track.file_offset,
                        reference: index.reference(target, supported),
                        relative_path: track.relative_path,
                        verification,
                    },
                    file_extent,
                }
            })
            .collect();
        Ok(DiscGdiReview {
            copy_id: copy_id.into(),
            sha256: manifest.source.sha256.clone(),
            tracks,
        })
    }
}

fn parse_tracks(bytes: &[u8], path: &Path) -> Result<Vec<GdiTrack>> {
    let kind = DiscManifestKind::Gdi;
    let text =
        std::str::from_utf8(bytes).map_err(|_| kind.error("Save the GDI file as UTF-8 text"))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let parent = path.parent().ok_or_else(|| kind.changed())?;
    let mut lines = text.lines().enumerate();
    let count = lines
        .next()
        .and_then(|(_, line)| line.trim().parse::<usize>().ok())
        .filter(|count| (1..=MAX_TRACKS).contains(count))
        .ok_or_else(|| kind.error("Start the GDI file with a track count from 1 to 99"))?;
    let mut tracks = Vec::with_capacity(count);
    for (index, line) in lines {
        if line.trim().is_empty() {
            continue;
        }
        let track = parse_track(line.trim(), index + 1, parent)
            .ok_or_else(|| kind.error("Correct the six fields in each GDI track row"))?;
        if track.track_number != tracks.len() + 1 || tracks.len() == count {
            return Err(kind.error("List the declared GDI tracks once in track number order"));
        }
        tracks.push(track);
    }
    if tracks.len() != count {
        return Err(kind.error("The GDI track count does not match its track rows"));
    }
    Ok(tracks)
}

fn parse_track(line: &str, line_number: usize, parent: &Path) -> Option<GdiTrack> {
    let (track_number, rest) = take_field(line)?;
    let (start_sector, rest) = take_field(rest)?;
    let (track_type, rest) = take_field(rest)?;
    let (sector_size, rest) = take_field(rest)?;
    let quote = rest
        .chars()
        .next()
        .filter(|character| matches!(character, '"' | '\''));
    let (name, offset) = if let Some(quote) = quote {
        let (name, offset) = rest.strip_prefix(quote)?.split_once(quote)?;
        offset
            .starts_with(char::is_whitespace)
            .then_some((name, offset.trim()))?
    } else {
        let (name, offset) = take_field(rest)?;
        (!name.contains('"')).then_some((name, offset))?
    };
    if name.is_empty() {
        return None;
    }
    Some(GdiTrack {
        track_number: track_number.parse().ok()?,
        line_number,
        start_sector: start_sector.parse().ok()?,
        track_type: track_type.parse().ok()?,
        sector_size: sector_size.parse().ok()?,
        file_offset: offset.parse().ok()?,
        relative_path: relative_target(parent, name),
    })
}

fn take_field(line: &str) -> Option<(&str, &str)> {
    let (field, rest) = line.split_at(line.find(char::is_whitespace)?);
    Some((field, rest.trim_start()))
}

#[cfg(test)]
mod tests {
    use super::{DiscMemberVerification, DiscReference, Library};
    use crate::Error;
    use std::fs;

    #[tokio::test]
    async fn selected_gdi_review_checks_the_descriptor_and_uses_saved_track_states() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        fs::create_dir(&games).unwrap();
        let gdi = games.join("dream.gdi");
        let audio = games.join("music.raw");
        let updated_audio = games.join("updated.raw");
        let contents = concat!(
            "4\n",
            "1 0 4 2048 data.bin 16\n",
            "2 450 0 2352 music.raw 0\n",
            "3 900 0 2352 updated.raw 0\n",
            "4 1350 8 2048 unknown.bin 0\n",
        );
        fs::write(&gdi, contents).unwrap();
        fs::write(games.join("data.bin"), b"synthetic data track").unwrap();
        fs::write(&audio, b"synthetic audio track").unwrap();
        fs::write(&updated_audio, b"synthetic audio track").unwrap();
        let library = Library::open(temp.path().join("workspace.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        fs::remove_file(&audio).unwrap();
        fs::write(&updated_audio, b"Synthetic audio track").unwrap();
        let snapshot = library.snapshot().await.unwrap();
        let entry = snapshot
            .entries
            .iter()
            .find(|entry| entry.file_name == "dream.gdi")
            .unwrap();
        let review = library
            .inspect_selected_disc_gdi(&entry.id, &entry.sha256, false)
            .await
            .unwrap();
        assert_eq!(review.copy_id, entry.id);
        assert_eq!(review.sha256, entry.sha256);
        assert_eq!(review.tracks.len(), 4);
        assert!(
            review
                .tracks
                .iter()
                .all(|track| track.verification.is_none())
        );
        let data = &review.tracks[0];
        assert_eq!(
            (data.track_number, data.line_number, data.track_type),
            (1, 2, 4)
        );
        assert_eq!(
            (data.start_sector, data.sector_size, data.file_offset),
            (0, 2048, 16)
        );
        assert_eq!(data.relative_path.as_deref(), Some("data.bin"));
        assert!(matches!(
            data.reference,
            DiscReference::RecordedPresent { .. }
        ));
        let music = &review.tracks[1];
        assert_eq!(
            (music.track_number, music.start_sector, music.sector_size),
            (2, 450, 2352)
        );
        assert!(matches!(
            music.reference,
            DiscReference::RecordedPresent { .. }
        ));
        assert!(matches!(
            review.tracks[3].reference,
            DiscReference::UnsupportedFormat
        ));

        let verified = library
            .inspect_selected_disc_gdi(&entry.id, &entry.sha256, true)
            .await
            .unwrap();
        assert_eq!(verified.sha256, entry.sha256);
        assert!(matches!(
            verified.tracks[0].verification,
            Some(DiscMemberVerification::Verified)
        ));
        assert!(matches!(
            verified.tracks[1].verification,
            Some(DiscMemberVerification::Unavailable)
        ));
        assert!(matches!(
            verified.tracks[2].verification,
            Some(DiscMemberVerification::Changed)
        ));
        assert!(verified.tracks[3].verification.is_none());
        assert!(
            verified.tracks[..3]
                .iter()
                .all(|track| matches!(track.reference, DiscReference::RecordedPresent { .. }))
        );
        let cli_review = library.inspect_disc_gdi(&entry.id, true).await.unwrap();
        let track = &serde_json::to_value(cli_review).unwrap()["tracks"][0];
        assert_eq!(track["verification"], "verified");
        assert_eq!(track["fileExtent"]["state"], "no_complete_sector");
        assert_eq!(fs::read(&gdi).unwrap(), contents.as_bytes());
        assert_eq!(fs::read(&updated_audio).unwrap(), b"Synthetic audio track");
        assert!(!audio.exists());

        fs::write(&gdi, contents.replace("data.bin", "next.bin")).unwrap();
        let changed = library
            .inspect_selected_disc_gdi(&entry.id, &entry.sha256, true)
            .await;
        assert!(
            matches!(changed, Err(Error::InvalidEmulatorContent(message)) if message.starts_with("The GDI file changed"))
        );

        let malformed = games.join("malformed.gdi");
        fs::write(&malformed, "2\n1 0 4 2048 data.bin 0\n").unwrap();
        library.scan(&games).await.unwrap();
        let snapshot = library.snapshot().await.unwrap();
        let changed = snapshot
            .entries
            .iter()
            .find(|copy| copy.id == entry.id)
            .unwrap();
        let refreshed = library
            .inspect_selected_disc_gdi(&changed.id, &changed.sha256, false)
            .await
            .unwrap();
        assert_eq!(
            refreshed.tracks[0].relative_path.as_deref(),
            Some("next.bin")
        );
        assert!(matches!(
            refreshed.tracks[0].reference,
            DiscReference::Unindexed
        ));
        assert!(matches!(
            refreshed.tracks[1].reference,
            DiscReference::RecordedMissing { .. }
        ));
        let invalid = snapshot
            .entries
            .iter()
            .find(|copy| copy.file_name == "malformed.gdi")
            .unwrap();
        let result = library
            .inspect_selected_disc_gdi(&invalid.id, &invalid.sha256, false)
            .await;
        assert!(
            matches!(result, Err(Error::InvalidEmulatorContent(message)) if message.contains("track count does not match"))
        );
    }
}

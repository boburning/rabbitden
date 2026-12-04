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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscGdiTrack {
    pub track_number: usize,
    pub line_number: usize,
    pub start_sector: u32,
    pub track_type: u32,
    pub sector_size: u32,
    pub file_offset: u32,
    pub relative_path: Option<String>,
    pub reference: DiscReference,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verification: Option<DiscMemberVerification>,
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
                DiscGdiTrack {
                    track_number: track.track_number,
                    line_number: track.line_number,
                    start_sector: track.start_sector,
                    track_type: track.track_type,
                    sector_size: track.sector_size,
                    file_offset: track.file_offset,
                    reference: index.reference(target, supported),
                    verification: index.verification(target, supported),
                    file_extent: index
                        .verified_size(target, supported)
                        .map(|size| track.file_extent(size)),
                    relative_path: track.relative_path,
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

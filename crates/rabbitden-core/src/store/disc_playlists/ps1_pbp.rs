use super::{has_extension, probe_source};
use crate::{
    Error, Library, Result,
    backup::file_error,
    scanner::snapshot_verified_copy,
    store::{
        pbp::{PBP_HEADER_BYTES, pbp_section_offsets},
        ra_identity::ProbeSource,
    },
};
use serde::Serialize;
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    mem::size_of,
    path::Path,
};

const DISC_HEADER: &[u8; 12] = b"PSISOIMG0000";
const TITLE_HEADER: &[u8; 16] = b"PSTITLEIMG000000";
const DISC_TABLE_OFFSET: u64 = 0x200;
const DISC_TABLE_BYTES: usize = 5 * size_of::<u32>();
const TOC_OFFSET: u64 = 0x800;
const TOC_ENTRY_BYTES: usize = 10;
const TOC_LEAD_IN_BYTES: usize = 3 * TOC_ENTRY_BYTES;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscPbpReview {
    pub copy_id: String,
    pub sha256: String,
    pub stored_bytes: u64,
    pub data_psar_offset: u64,
    pub disc_header_offsets: Vec<u64>,
}

impl Library {
    /// Review the declared disc headers in an exact scanned PlayStation PBP.
    pub async fn inspect_disc_pbp(&self, copy_id: &str) -> Result<DiscPbpReview> {
        self.review_disc_pbp(copy_id, None).await
    }

    /// Review the selected PBP only while its scan fingerprint is current.
    pub async fn inspect_selected_disc_pbp(
        &self,
        copy_id: &str,
        source_sha256: &str,
    ) -> Result<DiscPbpReview> {
        self.review_disc_pbp(copy_id, Some(source_sha256)).await
    }

    async fn review_disc_pbp(
        &self,
        copy_id: &str,
        source_sha256: Option<&str>,
    ) -> Result<DiscPbpReview> {
        let mut read = self.pool.acquire().await?;
        let source = probe_source(&mut read, copy_id)
            .await?
            .filter(|source| source.availability == "present")
            .filter(|source| has_extension(Path::new(&source.relative_path), "pbp"))
            .ok_or(Error::InvalidEmulatorContent(
                "Choose a present PlayStation PBP from the desktop library",
            ))?;
        if source_sha256.is_some_and(|selected| selected != source.sha256) {
            return Err(Error::LibraryChanged);
        }
        drop(read);
        let id = copy_id.to_owned();
        let (source, review) = tokio::task::spawn_blocking(move || {
            let review = review_copy(id, &source)?;
            Ok::<_, Error>((source, review))
        })
        .await??;
        let mut read = self.pool.acquire().await?;
        if probe_source(&mut read, copy_id).await?.as_ref() != Some(&source) {
            return Err(Error::LibraryChanged);
        }
        Ok(review)
    }
}

fn review_copy(copy_id: String, source: &ProbeSource) -> Result<DiscPbpReview> {
    let root = Path::new(&source.locator);
    let relative = Path::new(&source.relative_path);
    let stored_bytes = u64::try_from(source.size_bytes)
        .map_err(|_| Error::InvalidStoredValue("Negative PBP file size".into()))?;
    let mut snapshot = snapshot_verified_copy(
        root,
        relative,
        stored_bytes,
        &source.sha256,
        source.windows_ntfs_identity.as_deref(),
    )?
    .ok_or(Error::LibraryChanged)?;
    let path = root.join(relative);
    let header = read_at::<PBP_HEADER_BYTES>(&mut snapshot, &path, 0, stored_bytes)?;
    let sections = pbp_section_offsets(&header, stored_bytes).ok_or_else(invalid)?;
    let data_psar_offset = sections[7];
    let signature = read_at::<16>(&mut snapshot, &path, data_psar_offset, stored_bytes)?;
    let offsets = if signature.starts_with(DISC_HEADER) {
        vec![data_psar_offset]
    } else if &signature == TITLE_HEADER {
        disc_table(&mut snapshot, &path, data_psar_offset, stored_bytes)?
    } else {
        return Err(invalid());
    };

    let ends = offsets.iter().copied().skip(1).chain([stored_bytes]);
    for (disc, end) in offsets.iter().copied().zip(ends) {
        verify_disc_header(&mut snapshot, &path, disc, end)?;
    }
    Ok(DiscPbpReview {
        copy_id,
        sha256: source.sha256.clone(),
        stored_bytes,
        data_psar_offset,
        disc_header_offsets: offsets,
    })
}

fn verify_disc_header(file: &mut File, path: &Path, offset: u64, end: u64) -> Result<()> {
    let signature = read_at::<12>(file, path, offset, end)?;
    if &signature != DISC_HEADER {
        return Err(invalid());
    }
    let toc = offset + TOC_OFFSET;
    let lead_in = read_at::<TOC_LEAD_IN_BYTES>(file, path, toc, end)?;
    let (lead_in, _) = lead_in.as_chunks::<TOC_ENTRY_BYTES>();
    let [first, last, lead_out] = lead_in else {
        return Err(invalid());
    };
    if [first[2], last[2], lead_out[2]] != [0xa0, 0xa1, 0xa2] {
        return Err(invalid());
    }
    let first_track = track_number(first[7]).ok_or_else(invalid)?;
    let last_track = track_number(last[7])
        .filter(|number| *number >= first_track)
        .ok_or_else(invalid)?;
    for (index, expected) in (first_track..=last_track).enumerate() {
        let position = toc + (TOC_LEAD_IN_BYTES + index * TOC_ENTRY_BYTES) as u64;
        let track = read_at::<TOC_ENTRY_BYTES>(file, path, position, end)?;
        if track_number(track[2]) != Some(expected) {
            return Err(invalid());
        }
    }
    Ok(())
}

fn track_number(encoded: u8) -> Option<u8> {
    let tens = encoded >> 4;
    let ones = encoded & 0x0f;
    (tens <= 9 && ones <= 9 && encoded != 0).then_some(tens * 10 + ones)
}

fn disc_table(file: &mut File, path: &Path, psar: u64, file_bytes: u64) -> Result<Vec<u64>> {
    let start = psar + DISC_TABLE_OFFSET;
    let table = read_at::<DISC_TABLE_BYTES>(file, path, start, file_bytes)?;
    let first_allowed = start + DISC_TABLE_BYTES as u64;
    let mut offsets = Vec::new();
    let mut unused = false;
    for field in table.as_chunks::<4>().0 {
        let relative = u32::from_le_bytes(*field);
        if relative == 0 {
            unused = true;
            continue;
        }
        let absolute = psar + u64::from(relative);
        if unused
            || absolute < first_allowed
            || absolute >= file_bytes
            || offsets.last().is_some_and(|previous| absolute <= *previous)
        {
            return Err(invalid());
        }
        offsets.push(absolute);
    }
    if offsets.is_empty() {
        return Err(invalid());
    }
    Ok(offsets)
}

fn read_at<const N: usize>(file: &mut File, path: &Path, offset: u64, end: u64) -> Result<[u8; N]> {
    if offset.checked_add(N as u64).is_none_or(|after| after > end) {
        return Err(invalid());
    }
    let mut bytes = [0; N];
    file.seek(SeekFrom::Start(offset))
        .and_then(|_| file.read_exact(&mut bytes))
        .map_err(|error| file_error(path, error))?;
    Ok(bytes)
}

fn invalid() -> Error {
    Error::InvalidEmulatorContent("Choose a PlayStation PBP with complete and ordered disc headers")
}

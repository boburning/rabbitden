use super::{has_extension, probe_source};
use crate::{Error, Library, Result, scanner::read_verified_prefix};
use serde::Serialize;
use std::path::Path;

pub(super) const HEADER_BYTES: usize = 124;
const COMPRESSED_MAP_HEADER_BYTES: u64 = 16;
const UNCOMPRESSED_MAP_ENTRY_BYTES: u64 = 4;
const METADATA_HEADER_BYTES: u64 = 16;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscChdReview {
    pub copy_id: String,
    pub sha256: String,
    pub stored_bytes: u64,
    pub header: DiscChdHeader,
}

impl DiscChdReview {
    pub(super) fn from_verified_bytes(
        copy_id: String,
        sha256: String,
        stored_bytes: u64,
        bytes: &[u8],
    ) -> Result<Self> {
        Ok(Self {
            copy_id,
            sha256,
            stored_bytes,
            header: inspect_header(bytes, stored_bytes)?,
        })
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscChdHeader {
    pub version: u32,
    pub logical_bytes: u64,
    pub hunk_bytes: u32,
    pub unit_bytes: u32,
    pub compression: Vec<String>,
    pub sha1: Option<String>,
    pub data_sha1: Option<String>,
    pub parent_sha1: Option<String>,
}

impl Library {
    /// Read declared CHD v5 facts from the exact file recorded by the desktop scanner.
    pub async fn inspect_disc_chd(&self, copy_id: &str) -> Result<DiscChdReview> {
        let mut read = self.pool.acquire().await?;
        let source = probe_source(&mut read, copy_id)
            .await?
            .filter(|source| {
                source.availability == "present"
                    && has_extension(Path::new(&source.relative_path), "chd")
            })
            .ok_or_else(|| invalid("Choose a present CHD file from the desktop library"))?;
        drop(read);
        let stored_bytes = u64::try_from(source.size_bytes)
            .map_err(|_| Error::InvalidStoredValue("Negative CHD file size".into()))?;
        let (source, bytes) = tokio::task::spawn_blocking(move || {
            let bytes = read_verified_prefix::<HEADER_BYTES>(
                Path::new(&source.locator),
                Path::new(&source.relative_path),
                stored_bytes,
                &source.sha256,
            )?
            .ok_or_else(changed)?;
            Ok::<_, Error>((source, bytes))
        })
        .await??;
        let mut read = self.pool.acquire().await?;
        if probe_source(&mut read, copy_id).await?.as_ref() != Some(&source) {
            return Err(changed());
        }
        DiscChdReview::from_verified_bytes(copy_id.to_owned(), source.sha256, stored_bytes, &bytes)
    }
}

fn inspect_header(bytes: &[u8], stored_bytes: u64) -> Result<DiscChdHeader> {
    if !bytes.starts_with(b"MComprHD") {
        return Err(invalid("The file does not have a CHD header"));
    }
    let version = read_u32(bytes, 12)?;
    if version != 5 {
        return Err(invalid("CHD header review requires version 5"));
    }
    let header: &[u8; HEADER_BYTES] = bytes
        .try_into()
        .map_err(|_| invalid("The CHD v5 header is incomplete"))?;
    if read_u32(header, 8)? != HEADER_BYTES as u32 {
        return Err(invalid("The CHD v5 header has an invalid length"));
    }
    let logical_bytes = read_u64(header, 32)?;
    let map_offset = read_u64(header, 40)?;
    let meta_offset = read_u64(header, 48)?;
    let hunk_bytes = read_u32(header, 56)?;
    let unit_bytes = read_u32(header, 60)?;
    if logical_bytes == 0
        || hunk_bytes == 0
        || unit_bytes == 0
        || !hunk_bytes.is_multiple_of(unit_bytes)
    {
        return Err(invalid("The CHD header has invalid hunk or unit sizes"));
    }
    let (codec_slots, _) = header[16..32].as_chunks::<4>();
    let used = codec_slots.iter().take_while(|&tag| tag != &[0; 4]).count();
    if codec_slots[used..].iter().any(|tag| tag != &[0; 4]) {
        return Err(invalid("The CHD header has noncontiguous compression tags"));
    }
    let map_bytes = if used == 0 {
        logical_bytes
            .div_ceil(u64::from(hunk_bytes))
            .checked_mul(UNCOMPRESSED_MAP_ENTRY_BYTES)
            .ok_or_else(|| invalid("The CHD hunk table exceeds the stored file"))?
    } else {
        COMPRESSED_MAP_HEADER_BYTES
    };
    if !inside_file(map_offset, map_bytes, stored_bytes) {
        return Err(invalid("The CHD hunk map is outside the stored file"));
    }
    if meta_offset != 0 && !inside_file(meta_offset, METADATA_HEADER_BYTES, stored_bytes) {
        return Err(invalid(
            "The CHD metadata header is outside the stored file",
        ));
    }
    let compression = codec_slots[..used]
        .iter()
        .map(|tag| {
            if tag.iter().all(u8::is_ascii_graphic) {
                String::from_utf8_lossy(tag).into_owned()
            } else {
                format!("0x{}", hex::encode(tag))
            }
        })
        .collect();
    Ok(DiscChdHeader {
        version,
        logical_bytes,
        hunk_bytes,
        unit_bytes,
        compression,
        data_sha1: optional_sha1(&header[64..84]),
        sha1: optional_sha1(&header[84..104]),
        parent_sha1: optional_sha1(&header[104..124]),
    })
}

fn inside_file(offset: u64, length: u64, stored_bytes: u64) -> bool {
    offset >= HEADER_BYTES as u64
        && offset
            .checked_add(length)
            .is_some_and(|end| end <= stored_bytes)
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32> {
    read_be(bytes, offset).map(u32::from_be_bytes)
}

fn read_u64(bytes: &[u8], offset: usize) -> Result<u64> {
    read_be(bytes, offset).map(u64::from_be_bytes)
}

fn read_be<const N: usize>(bytes: &[u8], offset: usize) -> Result<[u8; N]> {
    bytes
        .get(offset..offset + N)
        .and_then(|field| field.try_into().ok())
        .ok_or_else(|| invalid("The CHD header is incomplete"))
}

fn optional_sha1(bytes: &[u8]) -> Option<String> {
    bytes
        .iter()
        .any(|&byte| byte != 0)
        .then(|| hex::encode(bytes))
}

fn changed() -> Error {
    invalid("The CHD changed. Rescan its folder and review the file again")
}

fn invalid(message: &'static str) -> Error {
    Error::InvalidEmulatorContent(message)
}

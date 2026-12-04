mod seven_zip;
mod zip;

#[cfg(test)]
mod gzip_tests;
#[cfg(test)]
mod tests;

use super::CartridgeSystem;
use flate2::bufread::GzDecoder;
use std::{
    borrow::Cow,
    io::{self, Read},
    path::Path,
};

macro_rules! shared_reader_revision {
    () => {
        "2"
    };
}
pub const READER_REVISION: &str = shared_reader_revision!();
pub(super) const NINTENDO64_READER_REVISION: &str = concat!(shared_reader_revision!(), "-n64-2");

/// A read budget, not a claim that larger archives are invalid.
/// Callers may supply a larger budget through the same reader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArchiveReadLimits {
    pub source_bytes: u64,
    pub decoded_bytes: u64,
    pub metadata_bytes: u64,
    pub entries: u32,
    /// Includes the decoder's dictionary and models, not just its dictionary.
    pub dictionary_memory_bytes: u64,
    /// Work needed to finish the selected solid block, including other members.
    pub expanded_block_bytes: u64,
}

impl Default for ArchiveReadLimits {
    fn default() -> Self {
        Self {
            source_bytes: 256 * 1024 * 1024,
            decoded_bytes: 64 * 1024 * 1024 + 512 + 16,
            metadata_bytes: 256 * 1024,
            entries: 4096,
            dictionary_memory_bytes: 64 * 1024 * 1024,
            expanded_block_bytes: 256 * 1024 * 1024,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum ArchiveResource {
    SourceBytes,
    DecodedBytes,
    MetadataBytes,
    Entries,
    DictionaryMemory,
    ExpandedBlockBytes,
}

impl std::fmt::Display for ArchiveResource {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::SourceBytes => "source bytes",
            Self::DecodedBytes => "decoded bytes",
            Self::MetadataBytes => "archive metadata bytes",
            Self::Entries => "archive entry count",
            Self::DictionaryMemory => "7z decoder memory in bytes",
            Self::ExpandedBlockBytes => "expanded 7z block bytes",
        })
    }
}

/// Expected archive failures remain distinct from cartridge validation failures.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, thiserror::Error)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ArchiveReadError {
    #[error("The archive contains no matching member")]
    NoMatchingMember,
    #[error("The archive contains more than one matching member")]
    AmbiguousMembers,
    #[error("The archive or selected member is encrypted")]
    Encrypted,
    #[error("The archive uses an unavailable compression method")]
    UnsupportedCodec,
    #[error("The archive is damaged or incomplete")]
    Corrupt,
    #[error("The archive layout is not supported by this reader")]
    UnsupportedLayout,
    #[error("The selected member is not a safe regular file")]
    UnsafeMember,
    #[error("The selected member is another archive")]
    NestedArchive,
    #[error("The file exceeds the {resource} read budget ({limit})")]
    ResourceLimit {
        resource: ArchiveResource,
        #[serde(with = "decimal_limit")]
        #[cfg_attr(feature = "bindings", specta(type = String))]
        limit: u64,
    },
}

// A configurable u64 budget can exceed JavaScript's exact integer range.
// Keep the native integer but expose its canonical decimal spelling on the wire.
mod decimal_limit {
    use serde::{Deserialize, Deserializer, Serializer};

    pub(super) fn serialize<S: Serializer>(value: &u64, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&value.to_string())
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u64, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
pub(super) fn image(
    cartridge: CartridgeSystem,
    bytes: &[u8],
) -> Result<Cow<'_, [u8]>, ArchiveReadError> {
    image_with_limits(cartridge, bytes, ArchiveReadLimits::default())
}

pub(super) fn image_with_limits(
    cartridge: CartridgeSystem,
    bytes: &[u8],
    limits: ArchiveReadLimits,
) -> Result<Cow<'_, [u8]>, ArchiveReadError> {
    member_with_limits(bytes, cartridge.extensions(), usize::MAX, limits)
}

#[cfg(any(test, feature = "ra-web-api"))]
pub(super) fn member<'a>(
    bytes: &'a [u8],
    extensions: &[&str],
    max_bytes: usize,
) -> Result<Cow<'a, [u8]>, ArchiveReadError> {
    member_with_limits(bytes, extensions, max_bytes, ArchiveReadLimits::default())
}

pub(super) fn member_with_limits<'a>(
    bytes: &'a [u8],
    extensions: &[&str],
    max_bytes: usize,
    limits: ArchiveReadLimits,
) -> Result<Cow<'a, [u8]>, ArchiveReadError> {
    check_limit(
        bytes.len() as u64,
        limits.source_bytes,
        ArchiveResource::SourceBytes,
    )?;
    let max_bytes = max_bytes.min(usize::try_from(limits.decoded_bytes).unwrap_or(usize::MAX));
    let selection = MemberSelection {
        extensions,
        max_bytes,
    };
    let unpacked = if zip_signature(bytes) {
        zip::member(bytes, selection, limits)?
    } else if seven_zip_signature(bytes) {
        seven_zip::member(bytes, selection, limits)?
    } else if gzip_signature(bytes) {
        gzip_image(bytes, max_bytes, limits)?
    } else {
        check_limit(
            bytes.len() as u64,
            max_bytes as u64,
            ArchiveResource::DecodedBytes,
        )?;
        return Ok(Cow::Borrowed(bytes));
    };
    if zip_signature(&unpacked) || seven_zip_signature(&unpacked) || gzip_signature(&unpacked) {
        return Err(ArchiveReadError::NestedArchive);
    }
    Ok(Cow::Owned(unpacked))
}

fn zip_signature(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04")
        || bytes.starts_with(b"PK\x05\x06")
        || bytes.starts_with(b"PK\x06\x06")
}

fn seven_zip_signature(bytes: &[u8]) -> bool {
    bytes.starts_with(b"7z\xbc\xaf\x27\x1c")
}

fn gzip_signature(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x1f, 0x8b])
}

#[cfg(feature = "ra-web-api")]
pub(in crate::store) fn contains_bps_archive(bytes: &[u8], extension: &str) -> bool {
    matches_archive_format(bytes, extension)
        && member(bytes, &["bps"], super::MAX_BPS_PATCH_BYTES)
            .is_ok_and(|patch| patch.starts_with(b"BPS1"))
}

#[cfg(feature = "ra-web-api")]
pub(super) fn matches_archive_format(bytes: &[u8], extension: &str) -> bool {
    match extension {
        "zip" => zip_signature(bytes),
        "7z" => seven_zip_signature(bytes),
        _ => false,
    }
}

fn gzip_image(
    mut bytes: &[u8],
    max_bytes: usize,
    limits: ArchiveReadLimits,
) -> Result<Vec<u8>, ArchiveReadError> {
    let mut image = Vec::new();
    let mut members = 0;
    let mut metadata_left = limits.metadata_bytes;
    while !bytes.is_empty() {
        members += 1;
        check_limit(members, u64::from(limits.entries), ArchiveResource::Entries)?;
        let header_bytes = gzip_header_bytes(bytes, metadata_left, limits.metadata_bytes)?;
        metadata_left -= header_bytes as u64 + 8;

        // A member decoder preserves unread input. Read through EOF to validate
        // its CRC and length, including empty members after a full output buffer.
        let mut decoder = GzDecoder::new(bytes);
        decoder
            .by_ref()
            .take(((max_bytes - image.len()) as u64).saturating_add(1))
            .read_to_end(&mut image)
            .map_err(read_error)?;
        check_limit(
            image.len() as u64,
            max_bytes as u64,
            ArchiveResource::DecodedBytes,
        )?;
        bytes = decoder.into_inner();
    }
    Ok(image)
}

/// Bound optional-header scanning and allocation before GzDecoder::new parses
/// the unchanged member. flate2 still owns decompression and all CRC checks.
fn gzip_header_bytes(
    bytes: &[u8],
    metadata_left: u64,
    metadata_limit: u64,
) -> Result<usize, ArchiveReadError> {
    let fixed = bytes.get(..10).ok_or(ArchiveReadError::Corrupt)?;
    if !gzip_signature(fixed) || fixed[3] & 0xe0 != 0 {
        return Err(ArchiveReadError::Corrupt);
    }
    if fixed[2] != 8 {
        return Err(ArchiveReadError::UnsupportedCodec);
    }
    let exhausted = || ArchiveReadError::ResourceLimit {
        resource: ArchiveResource::MetadataBytes,
        limit: metadata_limit,
    };
    // Each member also has an eight-byte trailer, even when it emits no data.
    let header_limit = metadata_left.checked_sub(8).ok_or_else(exhausted)?;
    let bounded_len = bytes
        .len()
        .min(usize::try_from(header_limit).unwrap_or(usize::MAX));
    let incomplete = || {
        if bounded_len < bytes.len() {
            exhausted()
        } else {
            ArchiveReadError::Corrupt
        }
    };
    let mut remaining = bytes[..bounded_len].get(10..).ok_or_else(incomplete)?;
    let flags = fixed[3];
    if flags & 0x04 != 0 {
        let length = remaining.get(..2).ok_or_else(incomplete)?;
        let length = usize::from(u16::from_le_bytes([length[0], length[1]]));
        remaining = remaining.get(2 + length..).ok_or_else(incomplete)?;
    }
    for flag in [0x08, 0x10] {
        if flags & flag != 0 {
            let nul = remaining
                .iter()
                .position(|byte| *byte == 0)
                .ok_or_else(incomplete)?;
            remaining = &remaining[nul + 1..];
        }
    }
    if flags & 0x02 != 0 {
        remaining = remaining.get(2..).ok_or_else(incomplete)?;
    }
    Ok(bounded_len - remaining.len())
}

#[derive(Clone, Copy)]
struct MemberSelection<'a> {
    extensions: &'a [&'a str],
    max_bytes: usize,
}

impl MemberSelection<'_> {
    fn accepts(self, name: &str) -> bool {
        Path::new(name)
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| {
                self.extensions
                    .iter()
                    .any(|candidate| ext.eq_ignore_ascii_case(candidate))
            })
    }
}

fn check_limit(actual: u64, limit: u64, resource: ArchiveResource) -> Result<(), ArchiveReadError> {
    if actual > limit {
        Err(ArchiveReadError::ResourceLimit { resource, limit })
    } else {
        Ok(())
    }
}

/// Grow only as data arrives and read one byte beyond the budget to distinguish
/// a complete bounded stream from a stream that merely filled the buffer.
fn read_bounded(reader: &mut impl Read, max_bytes: usize) -> Result<Vec<u8>, ArchiveReadError> {
    let mut image = Vec::new();
    reader
        .take((max_bytes as u64).saturating_add(1))
        .read_to_end(&mut image)
        .map_err(read_error)?;
    check_limit(
        image.len() as u64,
        max_bytes as u64,
        ArchiveResource::DecodedBytes,
    )?;
    Ok(image)
}

fn read_error(error: io::Error) -> ArchiveReadError {
    match error.kind() {
        io::ErrorKind::Unsupported => ArchiveReadError::UnsupportedCodec,
        _ => ArchiveReadError::Corrupt,
    }
}

fn safe_member_name(name: &str) -> bool {
    !name.is_empty()
        && !name.contains('\0')
        && !name.starts_with(['/', '\\'])
        && !name.contains(':')
        && !name.split(['/', '\\']).any(|part| part == "..")
}

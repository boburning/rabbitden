use super::{
    ArchiveReadError, ArchiveReadLimits, ArchiveResource, MemberSelection, check_limit,
    read_bounded, safe_member_name,
};
use ::zip::{
    CompressionMethod, ZipArchive,
    read::{ArchiveOffset, Config},
    result::ZipError,
    unstable::{
        format::{
            blocks::{
                Zip32CentralDirectoryEnd, Zip64CentralDirectoryEndLocator, ZipCentralEntryBlock,
                ZipLocalEntryBlock,
            },
            data_descriptor::{Zip64DataDescriptorBlock, ZipDataDescriptorBlock},
            flags::ZipFlags,
        },
        read::ZipIterable,
    },
};
use std::io::Cursor;

pub(super) fn member(
    bytes: &[u8],
    selection: MemberSelection<'_>,
    limits: ArchiveReadLimits,
) -> Result<Vec<u8>, ArchiveReadError> {
    let config = Config {
        archive_offset: ArchiveOffset::Known(0),
    };
    // Even the iterable reader eagerly allocates footer comments and ZIP64
    // extensions. Bound those first, then every central/local header before
    // allowing the indexed reader to retain the complete directory.
    let mut metadata_bytes = footer_metadata(bytes, limits.metadata_bytes)?;
    let mut inventory = ZipIterable::try_new(Cursor::new(bytes), config).map_err(zip_error)?;
    check_limit(
        inventory.len() as u64,
        u64::from(limits.entries),
        ArchiveResource::Entries,
    )?;
    let count = inventory.len();
    let mut matching = 0;
    let mut ranges = Vec::new();
    let files = inventory.files().map_err(zip_error)?;
    let mut central_offset = files.reader_mut().position();
    for _ in 0..count {
        // Read only the fixed header before the library allocates its variable
        // name, extra fields, and comment for this entry.
        let header = central_header(bytes, central_offset)?;
        let size = 46
            + u64::from(header.file_name_length)
            + u64::from(header.extra_field_length)
            + u64::from(header.file_comment_length);
        charge_metadata(&mut metadata_bytes, size, limits.metadata_bytes)?;
        central_offset = central_offset
            .checked_add(size)
            .ok_or(ArchiveReadError::Corrupt)?;
        let entry = files
            .next()
            .ok_or(ArchiveReadError::Corrupt)?
            .map_err(zip_error)?;
        let start = entry.header_start();
        let local = local_header(bytes, start)?;
        let local_size =
            30 + u64::from(local.file_name_length) + u64::from(local.extra_field_length);
        charge_metadata(&mut metadata_bytes, local_size, limits.metadata_bytes)?;
        let data_end = start
            .checked_add(local_size)
            .and_then(|data_start| data_start.checked_add(entry.compressed_size()))
            .ok_or(ArchiveReadError::Corrupt)?;
        let end = if entry.flags().is_using_data_descriptor() {
            let zip64 = header.compressed_size == u32::MAX
                || header.uncompressed_size == u32::MAX
                || local.compressed_size == u32::MAX
                || local.uncompressed_size == u32::MAX;
            let end = descriptor_end(
                bytes,
                data_end,
                zip64,
                entry.crc32(),
                entry.compressed_size(),
                entry.size(),
            )?;
            charge_metadata(&mut metadata_bytes, end - data_end, limits.metadata_bytes)?;
            end
        } else {
            data_end
        };
        ranges.push((start, end));
        if !entry.is_dir() && selection.accepts(&entry.name().map_err(zip_error)?) {
            matching += 1;
        }
    }
    // Count duplicate names too: ZipArchive indexes names and cannot preserve
    // duplicate entries in the way the iterable inventory does.
    if matching > 1 {
        return Err(ArchiveReadError::AmbiguousMembers);
    }

    let mut archive = ZipArchive::with_config(config, Cursor::new(bytes)).map_err(zip_error)?;
    if archive.has_duplicate_names() || archive.len() != count {
        return Err(ArchiveReadError::Corrupt);
    }
    archive.validate_header_consistency().map_err(zip_error)?;
    let directory_start = archive.central_directory_start();
    // Upstream checks headers/data overlap; descriptors are not in those ranges.
    ranges.sort_unstable();
    if ranges.iter().any(|(_, end)| *end > directory_start)
        || ranges.windows(2).any(|pair| pair[0].1 > pair[1].0)
    {
        return Err(ArchiveReadError::Corrupt);
    }
    let mut selected = None;
    for index in 0..archive.len() {
        let entry = archive.by_index_raw(index).map_err(zip_error)?;
        let selected_here = !entry.is_dir() && selection.accepts(&entry.name().map_err(zip_error)?);
        if selected_here {
            let name = entry.name().map_err(zip_error)?;
            let unix_type = entry.unix_mode().unwrap_or(0) & 0o170000;
            if !entry.is_file() || !matches!(unix_type, 0 | 0o100000) || !safe_member_name(&name) {
                return Err(ArchiveReadError::UnsafeMember);
            }
            if entry.encrypted()
                || entry.flags().matching(ZipFlags::StrongEncryption)
                || entry.flags().matching(ZipFlags::Masked)
            {
                return Err(ArchiveReadError::Encrypted);
            }
            if !matches!(
                entry.compression(),
                CompressionMethod::Stored | CompressionMethod::Deflated
            ) {
                return Err(ArchiveReadError::UnsupportedCodec);
            }
            let supported = u16::from(ZipFlags::CompressionSetting)
                | u16::from(ZipFlags::CompressionSetting2)
                | u16::from(ZipFlags::UsingDataDescriptor)
                | u16::from(ZipFlags::LanguageEncoding);
            if entry.flags().as_u16() & !supported != 0 {
                return Err(ArchiveReadError::UnsupportedLayout);
            }
            check_limit(
                entry.size(),
                selection.max_bytes as u64,
                ArchiveResource::DecodedBytes,
            )?;
            selected = Some(index);
        }
    }
    let mut entry = archive
        .by_index(selected.ok_or(ArchiveReadError::NoMatchingMember)?)
        .map_err(zip_error)?;
    let declared = entry.size();
    let image = read_bounded(&mut entry, selection.max_bytes)?;
    if image.len() as u64 != declared {
        return Err(ArchiveReadError::Corrupt);
    }
    Ok(image)
}

/// Bounds the footer allocations performed by zip 9.9 before it exposes any
/// metadata. Its EOCD64 fixed-header parser is private, so this resource guard
/// inspects only that record's signature and length; format validation remains
/// with zip. The public EOCD and locator parsers are reused after their sizes
/// have been bounded. No compressed data is interpreted here.
///
/// The budget counts physical central/local headers, names, extras, comments,
/// descriptors, and footer records. Because zip can allocate a candidate footer
/// before rejecting it, candidates visited before the selected footer must fit.
/// Stop at the iterable reader's selected directory or a terminal contiguous
/// directory error, before earlier signatures in payloads. The indexed reader
/// is only constructed after that directory's complete inventory has succeeded.
/// The largest visited candidate is charged once, not once per parser pass.
fn footer_metadata(bytes: &[u8], limit: u64) -> Result<u64, ArchiveReadError> {
    // Match the pinned reader's search window, including its in-memory EOCD
    // struct allowance rather than only the 22-byte on-disk fixed header.
    let search_start = bytes
        .len()
        .saturating_sub(size_of::<Zip32CentralDirectoryEnd>() + 4 + (1 << 16));
    let mut metadata = 0;
    for (relative, signature) in bytes[search_start..].windows(4).enumerate().rev() {
        if signature != b"PK\x05\x06" {
            continue;
        }
        let offset = search_start + relative;
        let input = &bytes[offset..];
        let Some(fixed) = input.get(..22) else {
            continue;
        };
        let comment = u16::from_le_bytes([fixed[20], fixed[21]]);
        let mut size = 22 + u64::from(comment);
        check_limit(size, limit, ArchiveResource::MetadataBytes)?;
        metadata = metadata.max(size);
        let Ok(footer) = Zip32CentralDirectoryEnd::parse(&mut &input[..]) else {
            continue;
        };
        let locator = footer
            .may_be_zip64()
            .then(|| offset.checked_sub(20))
            .flatten()
            .and_then(|start| {
                Zip64CentralDirectoryEndLocator::parse(&mut &bytes[start..])
                    .ok()
                    .map(|locator| (start, locator))
            });
        let Some((locator_offset, locator)) = locator else {
            if footer.disk_number == 0
                && footer.disk_with_central_directory == 0
                && footer.number_of_files_on_this_disk == footer.number_of_files
                && directory_is_selected(
                    bytes,
                    u64::from(footer.central_directory_offset),
                    u64::from(footer.central_directory_size),
                    offset as u64,
                    u64::from(footer.number_of_files),
                )
            {
                break;
            }
            continue;
        };
        if locator.number_of_disks > 1 {
            continue;
        }
        let Ok(record_offset) = usize::try_from(locator.end_of_central_directory_offset) else {
            continue;
        };
        let Some(record) = bytes.get(record_offset..locator_offset) else {
            continue;
        };
        let Some(fixed) = record.get(..56) else {
            continue;
        };
        if !fixed.starts_with(b"PK\x06\x06") {
            continue;
        }
        let declared = u64::from_le_bytes(
            fixed[4..12]
                .try_into()
                .map_err(|_| ArchiveReadError::Corrupt)?,
        );
        if declared.checked_add(12) != Some(record.len() as u64) {
            continue;
        }
        let field64 =
            |offset: usize| u64::from_le_bytes(std::array::from_fn(|index| fixed[offset + index]));
        let disk = u32::from_le_bytes([fixed[16], fixed[17], fixed[18], fixed[19]]);
        let directory_disk = u32::from_le_bytes([fixed[20], fixed[21], fixed[22], fixed[23]]);
        let count = field64(32);
        let directory_size = field64(40);
        let directory_offset = field64(48);
        if disk != 0
            || directory_disk != locator.disk_with_central_directory
            || field64(24) != count
            || count.saturating_mul(46).saturating_add(directory_offset) > record_offset as u64
        {
            continue;
        }
        // Known(0) makes this the only ZIP64 record the reader can consider
        // for this locator. Only an accepted fixed record allocates its sector.
        charge_metadata(&mut size, 20 + record.len() as u64, limit)?;
        metadata = metadata.max(size);
        if directory_is_selected(
            bytes,
            directory_offset,
            directory_size,
            record_offset as u64,
            count,
        ) {
            break;
        }
    }
    Ok(metadata)
}

fn directory_is_selected(bytes: &[u8], offset: u64, size: u64, footer: u64, count: u64) -> bool {
    let Some(available) = footer.checked_sub(offset) else {
        return false;
    };
    if count != 0
        && (available < 4
            || !usize::try_from(offset)
                .ok()
                .and_then(|offset| bytes.get(offset..))
                .is_some_and(|data| data.starts_with(b"PK\x01\x02")))
    {
        return false;
    }
    // Match ZipIterable's count/physical-size qualification. A contiguous
    // candidate is terminal even when that check fails; otherwise it selects
    // any fitting directory, including archives with padding before the footer.
    offset.checked_add(size) == Some(footer) || count <= size.min(available) / 46
}

fn charge_metadata(total: &mut u64, size: u64, limit: u64) -> Result<(), ArchiveReadError> {
    *total = total.checked_add(size).ok_or(ArchiveReadError::Corrupt)?;
    check_limit(*total, limit, ArchiveResource::MetadataBytes)
}

fn central_header(bytes: &[u8], offset: u64) -> Result<ZipCentralEntryBlock, ArchiveReadError> {
    let mut input = bytes
        .get(usize::try_from(offset).map_err(|_| ArchiveReadError::Corrupt)?..)
        .ok_or(ArchiveReadError::Corrupt)?;
    ZipCentralEntryBlock::parse(&mut input).map_err(zip_error)
}

fn local_header(bytes: &[u8], offset: u64) -> Result<ZipLocalEntryBlock, ArchiveReadError> {
    let mut input = bytes
        .get(usize::try_from(offset).map_err(|_| ArchiveReadError::Corrupt)?..)
        .ok_or(ArchiveReadError::Corrupt)?;
    ZipLocalEntryBlock::parse(&mut input).map_err(zip_error)
}

fn descriptor_end(
    bytes: &[u8],
    offset: u64,
    zip64: bool,
    crc: u32,
    compressed: u64,
    decoded: u64,
) -> Result<u64, ArchiveReadError> {
    let input = bytes
        .get(usize::try_from(offset).map_err(|_| ArchiveReadError::Corrupt)?..)
        .ok_or(ArchiveReadError::Corrupt)?;
    // zip 9.9's descriptor API requires a signature. APPNOTE also permits
    // unsigned descriptors: prepend only that fixed marker for the upstream
    // field parser, then compare every field with the central directory.
    for signed in [true, false] {
        if signed && !input.starts_with(b"PK\x07\x08") {
            continue;
        }
        let size = if zip64 {
            Zip64DataDescriptorBlock::SIZE
        } else {
            ZipDataDescriptorBlock::SIZE
        };
        let consumed = size - if signed { 0 } else { 4 };
        let Some(raw) = input.get(..consumed) else {
            continue;
        };
        let mut block = [0_u8; Zip64DataDescriptorBlock::SIZE];
        if signed {
            block[..size].copy_from_slice(raw);
        } else {
            block[..4].copy_from_slice(b"PK\x07\x08");
            block[4..size].copy_from_slice(raw);
        }
        let values = if zip64 {
            Zip64DataDescriptorBlock::parse(&block)
                .ok()
                .map(|d| (d.crc32, d.compressed_size, d.uncompressed_size))
        } else {
            let narrow: &[u8; ZipDataDescriptorBlock::SIZE] = block[..ZipDataDescriptorBlock::SIZE]
                .try_into()
                .map_err(|_| ArchiveReadError::Corrupt)?;
            ZipDataDescriptorBlock::parse(narrow).ok().map(|d| {
                (
                    d.crc32,
                    u64::from(d.compressed_size),
                    u64::from(d.uncompressed_size),
                )
            })
        };
        if values == Some((crc, compressed, decoded)) {
            return offset
                .checked_add(consumed as u64)
                .ok_or(ArchiveReadError::Corrupt);
        }
    }
    Err(ArchiveReadError::Corrupt)
}

fn zip_error(error: ZipError) -> ArchiveReadError {
    match error {
        ZipError::InvalidPassword => ArchiveReadError::Encrypted,
        ZipError::UnsupportedArchive(message)
            if message == ZipError::PASSWORD_REQUIRED
                || message.contains("AES")
                || message.contains("encryption") =>
        {
            ArchiveReadError::Encrypted
        }
        ZipError::CompressionMethodNotSupported(_) => ArchiveReadError::UnsupportedCodec,
        ZipError::UnsupportedArchive(_) => ArchiveReadError::UnsupportedLayout,
        ZipError::Io(error) => super::read_error(error),
        _ => ArchiveReadError::Corrupt,
    }
}

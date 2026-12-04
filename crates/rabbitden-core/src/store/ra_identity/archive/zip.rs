use super::{
    ArchiveReadError, ArchiveReadLimits, ArchiveResource, DecodedMember, MemberSelection,
    check_limit, copy_bounded, read_at, read_error, safe_member_name,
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
use std::io::{Read, Seek, SeekFrom, Write};

pub(super) fn member(
    source: impl Read + Seek,
    length: u64,
    selection: MemberSelection<'_>,
    limits: ArchiveReadLimits,
    output: &mut impl Write,
) -> Result<DecodedMember, ArchiveReadError> {
    let mut archive = checked_archive(source, length, Some(selection), limits)?;
    if selection.arduboy && has_arduboy_manifest(&archive) {
        let mut package = archive.into_inner();
        package.rewind().map_err(read_error)?;
        return copy_bounded(package, selection.max_bytes as u64, output)
            .map(DecodedMember::unnamed);
    }
    let mut selected = None;
    for index in 0..archive.len() {
        let entry = archive.by_index_raw(index).map_err(zip_error)?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().map_err(zip_error)?;
        selection.check_companion(&name)?;
        if let Some(extension) = selection.matching_extension(&name) {
            check_regular_member(&entry, &name)?;
            check_limit(
                entry.size(),
                selection.max_bytes as u64,
                ArchiveResource::DecodedBytes,
            )?;
            selected = Some((index, selection.requires_package(&name), extension));
        }
    }
    let (index, package_required, extension) =
        selected.ok_or(ArchiveReadError::NoMatchingMember)?;
    let entry = archive.by_index(index).map_err(zip_error)?;
    let declared = entry.size();
    let written = copy_bounded(entry, selection.max_bytes as u64, output)?;
    if written != declared {
        return Err(ArchiveReadError::Corrupt);
    }
    Ok(DecodedMember {
        length: written,
        package_required,
        matching_extension: Some(extension),
    })
}

pub(super) fn has_arduboy_manifest<R: Read + Seek>(archive: &ZipArchive<R>) -> bool {
    archive
        .file_names_raw()
        .any(|name| name.eq_ignore_ascii_case(b"info.json"))
}

/// Qualify a native package's directory against the pinned engine's footer
/// selection before reconstructing the verified records for hashing.
pub(super) fn check_arduboy_directory(
    bytes: &[u8],
    archive: &ZipArchive<impl Read + Seek>,
) -> Result<(), ArchiveReadError> {
    const FOOTER_SIGNATURE: &[u8; 4] = b"PK\x05\x06";
    let unsupported = ArchiveReadError::UnsupportedLayout;
    let offset = bytes
        .len()
        .checked_sub(22 + archive.comment().len())
        .ok_or(unsupported.clone())?;
    let tail = &bytes[offset..];
    // rcheevos uses the last signature, even when that candidate is incomplete.
    if !tail.starts_with(FOOTER_SIGNATURE)
        || tail[4..]
            .windows(4)
            .any(|window| window == FOOTER_SIGNATURE)
    {
        return Err(unsupported);
    }
    let declared_comment = u16::from_le_bytes([tail[20], tail[21]]);
    if usize::from(declared_comment) != archive.comment().len() {
        return Err(unsupported);
    }
    let footer = Zip32CentralDirectoryEnd::parse(&mut &tail[..]).map_err(zip_error)?;
    let start = u64::from(footer.central_directory_offset);
    let size = u64::from(footer.central_directory_size);
    if footer.may_be_zip64()
        || footer.disk_number != 0
        || footer.disk_with_central_directory != 0
        || footer.number_of_files_on_this_disk != footer.number_of_files
        || usize::from(footer.number_of_files) != archive.len()
        || footer.zip_file_comment.as_ref() != archive.comment()
        || start != archive.central_directory_start()
        || size >= 0x1000_0000
        || start + size != offset as u64
    {
        return Err(unsupported);
    }
    Ok(())
}

pub(super) fn check_arduboy_entry(
    bytes: &[u8],
    entry: &::zip::read::ZipFile<'_, impl Read>,
) -> Result<(), ArchiveReadError> {
    let mut entry_header = bytes
        .get(entry.central_header_start() as usize..)
        .ok_or(ArchiveReadError::Corrupt)?;
    let header = ZipCentralEntryBlock::parse(&mut entry_header).map_err(zip_error)?;
    if header.uncompressed_size == u32::MAX
        || header.compressed_size == u32::MAX
        || header.offset == u32::MAX
    {
        return Err(ArchiveReadError::UnsupportedLayout);
    }
    Ok(())
}

pub(super) fn checked_archive<R: Read + Seek>(
    mut source: R,
    length: u64,
    selection: Option<MemberSelection<'_>>,
    limits: ArchiveReadLimits,
) -> Result<ZipArchive<R>, ArchiveReadError> {
    let config = Config {
        archive_offset: ArchiveOffset::Known(0),
    };
    // Even the iterable reader eagerly allocates footer comments and ZIP64
    // extensions. Bound those first, then every central/local header before
    // allowing the indexed reader to retain the complete directory.
    let mut metadata_bytes = footer_metadata(&mut source, length, limits.metadata_bytes)?;
    let mut inventory = ZipIterable::try_new(&mut source, config).map_err(zip_error)?;
    check_limit(
        inventory.len() as u64,
        u64::from(limits.entries),
        ArchiveResource::Entries,
    )?;
    let count = inventory.len();
    let mut matching = 0;
    let mut package = false;
    let mut ranges = Vec::new();
    let files = inventory.files().map_err(zip_error)?;
    let mut central_offset = files.reader_mut().stream_position().map_err(read_error)?;
    for _ in 0..count {
        // Read only the fixed header before the library allocates its variable
        // name, extra fields, and comment for this entry.
        let reader = files.reader_mut();
        reader
            .seek(SeekFrom::Start(central_offset))
            .map_err(read_error)?;
        let header = ZipCentralEntryBlock::parse(reader).map_err(zip_error)?;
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
        let reader = files.reader_mut();
        reader.seek(SeekFrom::Start(start)).map_err(read_error)?;
        let local = ZipLocalEntryBlock::parse(reader).map_err(zip_error)?;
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
                reader,
                length,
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
        if let Some(selection) = selection
            && !entry.is_dir()
        {
            let name = entry.name().map_err(zip_error)?;
            package |= selection.arduboy && name.eq_ignore_ascii_case("info.json");
            matching += usize::from(selection.accepts(&name));
        }
    }
    // Count duplicate names too: ZipArchive indexes names and cannot preserve
    // duplicate entries in the way the iterable inventory does.
    if matching > 1 && !package {
        return Err(ArchiveReadError::AmbiguousMembers);
    }

    let mut archive = ZipArchive::with_config(config, source).map_err(zip_error)?;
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
    Ok(archive)
}

pub(super) fn check_regular_member<R: Read>(
    entry: &::zip::read::ZipFile<'_, R>,
    name: &str,
) -> Result<(), ArchiveReadError> {
    let unix_type = entry.unix_mode().unwrap_or(0) & 0o170000;
    if !entry.is_file() || !matches!(unix_type, 0 | 0o100000) || !safe_member_name(name) {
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
    Ok(())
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
fn footer_metadata(
    source: &mut (impl Read + Seek),
    length: u64,
    limit: u64,
) -> Result<u64, ArchiveReadError> {
    // Match the pinned reader's search window, including its in-memory EOCD
    // struct allowance rather than only the 22-byte on-disk fixed header.
    let search_bytes = length.min((size_of::<Zip32CentralDirectoryEnd>() + 4 + (1 << 16)) as u64);
    let search_start = length - search_bytes;
    source
        .seek(SeekFrom::Start(search_start))
        .map_err(read_error)?;
    let mut tail = vec![0; search_bytes as usize];
    source.read_exact(&mut tail).map_err(read_error)?;
    let mut metadata = 0;
    for (relative, signature) in tail.windows(4).enumerate().rev() {
        if signature != b"PK\x05\x06" {
            continue;
        }
        let offset = search_start + relative as u64;
        let input = &tail[relative..];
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
        let locator = if footer.may_be_zip64() && offset >= 20 {
            let start = offset - 20;
            let bytes = read_at::<20>(source, start)?;
            Zip64CentralDirectoryEndLocator::parse(&mut bytes.as_slice())
                .ok()
                .map(|locator| (start, locator))
        } else {
            None
        };
        let Some((locator_offset, locator)) = locator else {
            if footer.disk_number == 0
                && footer.disk_with_central_directory == 0
                && footer.number_of_files_on_this_disk == footer.number_of_files
                && directory_is_selected(
                    source,
                    u64::from(footer.central_directory_offset),
                    u64::from(footer.central_directory_size),
                    offset,
                    u64::from(footer.number_of_files),
                )?
            {
                break;
            }
            continue;
        };
        if locator.number_of_disks > 1 {
            continue;
        }
        let record_offset = locator.end_of_central_directory_offset;
        let Some(record_length) = locator_offset.checked_sub(record_offset) else {
            continue;
        };
        if record_length < 56 {
            continue;
        }
        let fixed = read_at::<56>(source, record_offset)?;
        if !fixed.starts_with(b"PK\x06\x06") {
            continue;
        }
        let declared = u64::from_le_bytes(
            fixed[4..12]
                .try_into()
                .map_err(|_| ArchiveReadError::Corrupt)?,
        );
        if declared.checked_add(12) != Some(record_length) {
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
            || count.saturating_mul(46).saturating_add(directory_offset) > record_offset
        {
            continue;
        }
        // Known(0) makes this the only ZIP64 record the reader can consider
        // for this locator. Only an accepted fixed record allocates its sector.
        charge_metadata(&mut size, 20 + record_length, limit)?;
        metadata = metadata.max(size);
        if directory_is_selected(
            source,
            directory_offset,
            directory_size,
            record_offset,
            count,
        )? {
            break;
        }
    }
    Ok(metadata)
}

fn directory_is_selected(
    source: &mut (impl Read + Seek),
    offset: u64,
    size: u64,
    footer: u64,
    count: u64,
) -> Result<bool, ArchiveReadError> {
    let Some(available) = footer.checked_sub(offset) else {
        return Ok(false);
    };
    if count != 0 && (available < 4 || &read_at::<4>(source, offset)? != b"PK\x01\x02") {
        return Ok(false);
    }
    // Match ZipIterable's count/physical-size qualification. A contiguous
    // candidate is terminal even when that check fails; otherwise it selects
    // any fitting directory, including archives with padding before the footer.
    Ok(offset.checked_add(size) == Some(footer) || count <= size.min(available) / 46)
}

fn charge_metadata(total: &mut u64, size: u64, limit: u64) -> Result<(), ArchiveReadError> {
    *total = total.checked_add(size).ok_or(ArchiveReadError::Corrupt)?;
    check_limit(*total, limit, ArchiveResource::MetadataBytes)
}

fn descriptor_end(
    source: &mut (impl Read + Seek),
    length: u64,
    offset: u64,
    zip64: bool,
    crc: u32,
    compressed: u64,
    decoded: u64,
) -> Result<u64, ArchiveReadError> {
    let mut input = [0; Zip64DataDescriptorBlock::SIZE];
    let available = length
        .checked_sub(offset)
        .ok_or(ArchiveReadError::Corrupt)?;
    let input = &mut input[..available.min(Zip64DataDescriptorBlock::SIZE as u64) as usize];
    source.seek(SeekFrom::Start(offset)).map_err(read_error)?;
    source.read_exact(input).map_err(read_error)?;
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

pub(super) fn zip_error(error: ZipError) -> ArchiveReadError {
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

use super::{
    ArchiveReadError, ArchiveReadLimits, ArchiveResource, DecodedMember, MemberSelection,
    check_limit, safe_member_name,
};
use sevenz_rust2::{Archive, BlockDecoder, EncoderMethod, Error, Password};
use std::io::{self, Read, Seek, SeekFrom, Write};

mod header;

pub(super) fn member(
    mut source: impl Read + Seek,
    length: u64,
    selection: MemberSelection<'_>,
    limits: ArchiveReadLimits,
    output: &mut impl Write,
) -> Result<DecodedMember, ArchiveReadError> {
    // sevenz 0.27 applies one limit to header buffers AND decoder dictionaries.
    // The vendored entry-limit API checks counts before allocating the file
    // table; upstream ExtractLimits only checks them after Archive construction.
    // Bound the header's declared output first; CRC/parsing/decoding stay upstream.
    header::check(&mut source, length, limits.metadata_bytes)?;
    let dictionary_kib =
        usize::try_from(limits.dictionary_memory_bytes / 1024).unwrap_or(usize::MAX);
    source.seek(SeekFrom::Start(0)).map_err(super::read_error)?;
    let password = Password::empty();
    let archive = Archive::read_with_memory_and_entry_limit(
        &mut source,
        &password,
        dictionary_kib,
        limits.entries as usize,
    )
    .map_err(seven_zip_error)?;

    let mut selected = None;
    for (index, entry) in archive.files.iter().enumerate() {
        if entry.is_directory {
            continue;
        }
        selection.check_companion(&entry.name)?;
        let Some(extension) = selection.matching_extension(&entry.name) else {
            continue;
        };
        if selected.is_some() {
            return Err(ArchiveReadError::AmbiguousMembers);
        }
        selected = Some((index, extension));
    }
    let (index, extension) = selected.ok_or(ArchiveReadError::NoMatchingMember)?;
    let member = &archive.files[index];
    let package_required = selection.requires_package(&member.name);
    let attributes = member.windows_attributes;
    let unix_type = (attributes >> 16) & 0o170000;
    if member.is_anti_item
        || (attributes & 0x410 != 0)
        || !matches!(unix_type, 0 | 0o100000)
        || !safe_member_name(&member.name)
    {
        return Err(ArchiveReadError::UnsafeMember);
    }
    if archive.is_file_encrypted(index) {
        return Err(ArchiveReadError::Encrypted);
    }
    check_limit(
        member.size,
        selection.max_bytes as u64,
        ArchiveResource::DecodedBytes,
    )?;
    if !member.has_stream {
        return if member.size == 0 {
            Ok(DecodedMember {
                length: 0,
                package_required,
                matching_extension: Some(extension),
            })
        } else {
            Err(ArchiveReadError::Corrupt)
        };
    }
    let block_index = archive
        .stream_map
        .file_block_index
        .get(index)
        .and_then(|i| *i)
        .ok_or(ArchiveReadError::Corrupt)?;
    let block = archive
        .blocks
        .get(block_index)
        .ok_or(ArchiveReadError::Corrupt)?;
    check_limit(
        block.get_unpack_size(),
        limits.expanded_block_bytes,
        ArchiveResource::ExpandedBlockBytes,
    )?;

    // A normal Copy/LZMA/LZMA2 stream may have BCJ/Delta filters. Do not reject
    // that ordinary graph just because it has more than one coder. Repeated
    // compression stages need aggregate-memory qualification before enabling.
    let compression_stages = block
        .coders
        .iter()
        .filter(|coder| {
            matches!(
                coder.encoder_method_id(),
                EncoderMethod::ID_LZMA | EncoderMethod::ID_LZMA2
            )
        })
        .count();
    if compression_stages > 1 {
        return Err(ArchiveReadError::UnsupportedLayout);
    }

    let decoder = BlockDecoder::new_with_memory_limit(
        1,
        dictionary_kib,
        block_index,
        &archive,
        &password,
        &mut source,
    );
    let mut written = 0;
    decoder
        .for_each_entries(&mut |entry, reader| {
            if std::ptr::eq(entry, member) {
                // The declared entry size has already been bounded. Reading through
                // EOF observes deferred LZMA/CRC errors; upstream also drains every
                // unselected entry before completing this selected solid block.
                written = io::copy(&mut reader.take(member.size.saturating_add(1)), output)?;
            }
            Ok(true)
        })
        .map_err(seven_zip_error)?;
    if written != member.size {
        return Err(ArchiveReadError::Corrupt);
    }
    Ok(DecodedMember {
        length: written,
        package_required,
        matching_extension: Some(extension),
    })
}

fn seven_zip_error(error: Error) -> ArchiveReadError {
    match error {
        Error::PasswordRequired | Error::MaybeBadPassword(_) => ArchiveReadError::Encrypted,
        Error::UnsupportedCompressionMethod(method) if method.contains("AES") => {
            ArchiveReadError::Encrypted
        }
        Error::UnsupportedCompressionMethod(_) => ArchiveReadError::UnsupportedCodec,
        Error::UnsupportedVersion { .. } | Error::ExternalUnsupported | Error::Unsupported(_) => {
            ArchiveReadError::UnsupportedLayout
        }
        Error::MaxMemLimited { max_kb, .. } => ArchiveReadError::ResourceLimit {
            resource: ArchiveResource::DictionaryMemory,
            limit: (max_kb as u64).saturating_mul(1024),
        },
        Error::EntryLimitExceeded { max, .. } => ArchiveReadError::ResourceLimit {
            resource: ArchiveResource::Entries,
            limit: max as u64,
        },
        Error::TotalSizeLimitExceeded { max, .. } => ArchiveReadError::ResourceLimit {
            resource: ArchiveResource::ExpandedBlockBytes,
            limit: max,
        },
        Error::Io(error, _) => super::read_error(error),
        _ => ArchiveReadError::Corrupt,
    }
}

pub(super) mod arduboy;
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
    fs::File,
    io::{self, BufRead, BufReader, Cursor, Read, Seek, SeekFrom, Write},
    path::Path,
};

macro_rules! shared_reader_revision {
    () => {
        "2"
    };
}
pub const READER_REVISION: &str = shared_reader_revision!();
pub(super) const APPLE2_READER_REVISION: &str = concat!(shared_reader_revision!(), "-apple2-2");
pub(super) const MSX_READER_REVISION: &str = concat!(shared_reader_revision!(), "-msx-3");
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

impl ArchiveReadLimits {
    /// Defaults for desktop operations that can spool a cartridge to disk.
    pub(super) fn for_seekable_desktop(system_id: u32) -> Self {
        if CartridgeSystem::for_system(system_id)
            .and_then(CartridgeSystem::nintendo_ds_mode)
            .is_none()
        {
            return Self::default();
        }
        // Include a 512 MiB cartridge and its optional 512-byte SuperCard prefix.
        // Leave additional source space for archive framing and compression overhead.
        let decoded_bytes = 512 * 1024 * 1024 + 512;
        Self {
            source_bytes: decoded_bytes + 1024 * 1024,
            decoded_bytes,
            expanded_block_bytes: decoded_bytes,
            ..Default::default()
        }
    }
}

/// Explicit choices applied on top of the selected operation's defaults.
#[derive(Clone, Copy, Debug, Default)]
pub struct ArchiveReadLimitOverrides {
    pub source_bytes: Option<u64>,
    pub decoded_bytes: Option<u64>,
    pub metadata_bytes: Option<u64>,
    pub entries: Option<u32>,
    pub dictionary_memory_bytes: Option<u64>,
    pub expanded_block_bytes: Option<u64>,
}

impl ArchiveReadLimitOverrides {
    pub(in crate::store) fn resolve(self, defaults: ArchiveReadLimits) -> ArchiveReadLimits {
        ArchiveReadLimits {
            source_bytes: self.source_bytes.unwrap_or(defaults.source_bytes),
            decoded_bytes: self.decoded_bytes.unwrap_or(defaults.decoded_bytes),
            metadata_bytes: self.metadata_bytes.unwrap_or(defaults.metadata_bytes),
            entries: self.entries.unwrap_or(defaults.entries),
            dictionary_memory_bytes: self
                .dictionary_memory_bytes
                .unwrap_or(defaults.dictionary_memory_bytes),
            expanded_block_bytes: self
                .expanded_block_bytes
                .unwrap_or(defaults.expanded_block_bytes),
        }
    }
}

impl From<ArchiveReadLimits> for ArchiveReadLimitOverrides {
    fn from(limits: ArchiveReadLimits) -> Self {
        Self {
            source_bytes: Some(limits.source_bytes),
            decoded_bytes: Some(limits.decoded_bytes),
            metadata_bytes: Some(limits.metadata_bytes),
            entries: Some(limits.entries),
            dictionary_memory_bytes: Some(limits.dictionary_memory_bytes),
            expanded_block_bytes: Some(limits.expanded_block_bytes),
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
    member_with_selection(bytes, MemberSelection::cartridge(cartridge, limits), limits)
}

#[cfg(test)]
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
    let selection = MemberSelection {
        extensions,
        max_bytes: max_bytes.min(usize::try_from(limits.decoded_bytes).unwrap_or(usize::MAX)),
        arduboy: false,
        wrapped_disk_names: false,
    };
    member_with_selection(bytes, selection, limits)
}

fn member_with_selection<'a>(
    bytes: &'a [u8],
    selection: MemberSelection<'_>,
    limits: ArchiveReadLimits,
) -> Result<Cow<'a, [u8]>, ArchiveReadError> {
    if !archive_signature(bytes) {
        check_limit(
            bytes.len() as u64,
            limits.source_bytes,
            ArchiveResource::SourceBytes,
        )?;
        check_limit(
            bytes.len() as u64,
            selection.max_bytes as u64,
            ArchiveResource::DecodedBytes,
        )?;
        return Ok(Cow::Borrowed(bytes));
    }
    read_image(Cursor::new(bytes), selection, limits).map(Cow::Owned)
}

pub(super) fn read_cartridge_image(
    source: impl Read + Seek,
    cartridge: CartridgeSystem,
    limits: ArchiveReadLimits,
) -> Result<Vec<u8>, ArchiveReadError> {
    read_image(
        source,
        MemberSelection::cartridge(cartridge, limits),
        limits,
    )
}

fn read_image(
    source: impl Read + Seek,
    selection: MemberSelection<'_>,
    limits: ArchiveReadLimits,
) -> Result<Vec<u8>, ArchiveReadError> {
    read_member_image(source, selection, limits).map(|(bytes, _)| bytes)
}

/// Decode one matching regular member of a verified ZIP snapshot.
pub(in crate::store) fn read_zip_member(
    source: File,
    extensions: &[&str],
    limits: ArchiveReadLimits,
) -> crate::Result<Result<Vec<u8>, ArchiveReadError>> {
    let access_error = |source| crate::Error::Io {
        path: std::env::temp_dir(),
        source,
    };
    let length = source.metadata().map_err(access_error)?.len();
    let mut source = ScratchFile::new(source, length);
    let selection = MemberSelection {
        extensions,
        max_bytes: usize::try_from(limits.decoded_bytes).unwrap_or(usize::MAX),
        arduboy: false,
        wrapped_disk_names: false,
    };
    let result = inspect_input(&mut source, limits).and_then(|input| {
        if input.kind != ImageKind::Zip {
            return Err(ArchiveReadError::UnsupportedLayout);
        }
        read_inspected_member(&mut source, input, selection, limits).map(|(bytes, _)| bytes)
    });
    if let Some(error) = source.error {
        return Err(access_error(error));
    }
    Ok(result)
}

fn read_member_image(
    mut source: impl Read + Seek,
    selection: MemberSelection<'_>,
    limits: ArchiveReadLimits,
) -> Result<(Vec<u8>, Option<usize>), ArchiveReadError> {
    let input = inspect_input(&mut source, limits)?;
    read_inspected_member(source, input, selection, limits)
}

fn read_inspected_member(
    source: impl Read + Seek,
    input: InspectedInput,
    selection: MemberSelection<'_>,
    limits: ArchiveReadLimits,
) -> Result<(Vec<u8>, Option<usize>), ArchiveReadError> {
    let mut output = Cursor::new(Vec::new());
    let decoded = decode_into(source, input, selection, limits, &mut output)?;
    let matching_extension = decoded.matching_extension;
    if input.kind != ImageKind::Raw {
        reject_nested_archive(&mut output, decoded, selection.arduboy, limits)?;
    }
    Ok((output.into_inner(), matching_extension))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ImageKind {
    Raw,
    Zip,
    SevenZip,
    Gzip,
}

#[derive(Clone, Copy)]
struct InspectedInput {
    length: u64,
    kind: ImageKind,
}

fn inspect_input(
    mut source: impl Read + Seek,
    limits: ArchiveReadLimits,
) -> Result<InspectedInput, ArchiveReadError> {
    let length = source.seek(SeekFrom::End(0)).map_err(read_error)?;
    check_limit(length, limits.source_bytes, ArchiveResource::SourceBytes)?;
    let mut signature = [0; 6];
    let prefix = &mut signature[..length.min(6) as usize];
    source.seek(SeekFrom::Start(0)).map_err(read_error)?;
    source.read_exact(prefix).map_err(read_error)?;
    source.seek(SeekFrom::Start(0)).map_err(read_error)?;
    let kind = if zip_signature(prefix) {
        ImageKind::Zip
    } else if seven_zip_signature(prefix) {
        ImageKind::SevenZip
    } else if gzip_signature(prefix) {
        ImageKind::Gzip
    } else {
        ImageKind::Raw
    };
    Ok(InspectedInput { length, kind })
}

struct DecodedMember {
    length: u64,
    package_required: bool,
    matching_extension: Option<usize>,
}

impl DecodedMember {
    fn unnamed(length: u64) -> Self {
        Self {
            length,
            package_required: false,
            matching_extension: None,
        }
    }
}

fn decode_into(
    mut source: impl Read + Seek,
    input: InspectedInput,
    selection: MemberSelection<'_>,
    limits: ArchiveReadLimits,
    output: &mut impl Write,
) -> Result<DecodedMember, ArchiveReadError> {
    match input.kind {
        ImageKind::Zip => zip::member(source, input.length, selection, limits, output),
        ImageKind::SevenZip => seven_zip::member(source, input.length, selection, limits, output),
        ImageKind::Gzip => gzip_image(source, input.length, selection.max_bytes, limits, output)
            .map(DecodedMember::unnamed),
        ImageKind::Raw => {
            check_limit(
                input.length,
                selection.max_bytes as u64,
                ArchiveResource::DecodedBytes,
            )?;
            copy_bounded(&mut source, selection.max_bytes as u64, output)
                .map(DecodedMember::unnamed)
        }
    }
}

pub(super) fn seekable_cartridge_image(
    source: File,
    cartridge: CartridgeSystem,
    limits: ArchiveReadLimits,
) -> crate::Result<Result<File, ArchiveReadError>> {
    let directory = std::env::temp_dir();
    let access_error = |source| crate::Error::Io {
        path: directory.clone(),
        source,
    };
    let length = source.metadata().map_err(access_error)?.len();
    let mut source = ScratchFile::new(source, length);
    let input = inspect_input(&mut source, limits);
    if let Some(error) = source.error.take() {
        return Err(access_error(error));
    }
    let input = match input {
        Ok(input) => input,
        Err(error) => return Ok(Err(error)),
    };
    if input.kind == ImageKind::Raw {
        return Ok(check_limit(
            input.length,
            limits.decoded_bytes,
            ArchiveResource::DecodedBytes,
        )
        .map(|()| source.file));
    }

    let mut output = ScratchFile::new(tempfile::tempfile_in(&directory).map_err(access_error)?, 0);
    let selection = MemberSelection::cartridge(cartridge, limits);
    let result = decode_into(&mut source, input, selection, limits, &mut output)
        .and_then(|decoded| reject_nested_archive(&mut output, decoded, selection.arduboy, limits));
    if let Some(error) = source.error.or(output.error) {
        return Err(access_error(error));
    }
    Ok(result.map(|()| output.file))
}

struct ScratchFile<F> {
    file: F,
    length: u64,
    position: u64,
    error: Option<io::Error>,
}

impl<F> ScratchFile<F> {
    fn new(file: F, length: u64) -> Self {
        Self {
            file,
            length,
            position: 0,
            error: None,
        }
    }

    fn access<T>(&mut self, mut operation: impl FnMut(&mut F) -> io::Result<T>) -> io::Result<T> {
        loop {
            match operation(&mut self.file) {
                Ok(value) => return Ok(value),
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => {
                    let kind = error.kind();
                    self.error.get_or_insert(error);
                    return Err(io::Error::new(
                        kind,
                        "Temporary cartridge file access failed",
                    ));
                }
            }
        }
    }
}

impl<F: Read> Read for ScratchFile<F> {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        let count = self.access(|file| file.read(bytes))?;
        self.position += count as u64;
        Ok(count)
    }
}

impl<F: Seek> Seek for ScratchFile<F> {
    fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
        let target = match position {
            SeekFrom::Start(target) => Some(target),
            SeekFrom::Current(delta) => self.position.checked_add_signed(delta),
            SeekFrom::End(delta) => self.length.checked_add_signed(delta),
        };
        // An impossible parser offset is archive damage, not a disk-access error.
        let target = target
            .filter(|target| *target <= self.length)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Seek outside archive"))?;
        let position = self.access(|file| file.seek(SeekFrom::Start(target)))?;
        self.position = position;
        Ok(position)
    }
}

impl<F: Write> Write for ScratchFile<F> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let count = self.access(|file| file.write(bytes))?;
        self.position += count as u64;
        self.length = self.length.max(self.position);
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.access(Write::flush)
    }
}

fn reject_nested_archive(
    source: &mut (impl Read + Seek),
    decoded: DecodedMember,
    arduboy: bool,
    limits: ArchiveReadLimits,
) -> Result<(), ArchiveReadError> {
    let DecodedMember {
        length,
        package_required,
        ..
    } = decoded;
    let mut signature = [0; 6];
    let prefix = &mut signature[..length.min(6) as usize];
    source.rewind().map_err(read_error)?;
    source.read_exact(prefix).map_err(read_error)?;
    if package_required && !zip_signature(prefix) {
        return Err(ArchiveReadError::UnsupportedLayout);
    }
    if archive_signature(prefix) {
        if arduboy && zip_signature(prefix) {
            let archive = zip::checked_archive(source, length, None, limits)?;
            if zip::has_arduboy_manifest(&archive) {
                return Ok(());
            }
        }
        return Err(ArchiveReadError::NestedArchive);
    }
    Ok(())
}

pub(super) fn archive_signature(bytes: &[u8]) -> bool {
    zip_signature(bytes) || seven_zip_signature(bytes) || gzip_signature(bytes)
}

pub(super) fn probe_archive_signature(source: &mut std::fs::File, length: u64) -> io::Result<bool> {
    let mut signature = [0; 6];
    let prefix = &mut signature[..length.min(6) as usize];
    source.read_exact(prefix)?;
    Ok(archive_signature(prefix))
}

fn read_at<const N: usize>(
    source: &mut (impl Read + Seek),
    offset: u64,
) -> Result<[u8; N], ArchiveReadError> {
    source.seek(SeekFrom::Start(offset)).map_err(read_error)?;
    let mut bytes = [0; N];
    source.read_exact(&mut bytes).map_err(read_error)?;
    Ok(bytes)
}

pub(super) fn zip_signature(bytes: &[u8]) -> bool {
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
pub(in crate::store) fn patch_archive_format(
    bytes: &[u8],
    extension: &str,
) -> Option<&'static str> {
    const FORMATS: [(&str, &[u8]); 2] = [("bps", b"BPS1"), ("ips", b"PATCH")];
    const EXTENSIONS: [&str; 2] = [FORMATS[0].0, FORMATS[1].0];

    if !matches_archive_format(bytes, extension) {
        return None;
    }
    let selection = MemberSelection {
        extensions: &EXTENSIONS,
        max_bytes: super::MAX_BPS_PATCH_BYTES,
        arduboy: false,
        wrapped_disk_names: false,
    };
    let (patch, matching_extension) =
        read_member_image(Cursor::new(bytes), selection, ArchiveReadLimits::default()).ok()?;
    let (format, signature) = FORMATS[matching_extension?];
    patch.starts_with(signature).then_some(format)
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
    source: impl Read + Seek,
    length: u64,
    max_bytes: usize,
    limits: ArchiveReadLimits,
    output: &mut impl Write,
) -> Result<u64, ArchiveReadError> {
    let mut written = 0;
    let mut members = 0;
    let mut metadata_left = limits.metadata_bytes;
    let mut source = BufReader::new(source);
    loop {
        let offset = source.stream_position().map_err(read_error)?;
        if offset == length {
            return Ok(written);
        }
        members += 1;
        check_limit(members, u64::from(limits.entries), ArchiveResource::Entries)?;
        let header_bytes = gzip_header_bytes(
            &mut source,
            length - offset,
            metadata_left,
            limits.metadata_bytes,
        )?;
        metadata_left -= header_bytes + 8;
        source.seek(SeekFrom::Start(offset)).map_err(read_error)?;

        // A member decoder preserves unread input. Read through EOF to validate
        // its CRC and length, including empty members after a full output buffer.
        let decoder = GzDecoder::new(&mut source);
        written +=
            copy_bounded(decoder, max_bytes as u64 - written, output).map_err(
                |error| match error {
                    ArchiveReadError::ResourceLimit { .. } => ArchiveReadError::ResourceLimit {
                        resource: ArchiveResource::DecodedBytes,
                        limit: max_bytes as u64,
                    },
                    error => error,
                },
            )?;
    }
}

/// Bound optional-header scanning and allocation before GzDecoder::new parses
/// the unchanged member. flate2 still owns decompression and all CRC checks.
fn gzip_header_bytes(
    source: &mut impl BufRead,
    available: u64,
    metadata_left: u64,
    metadata_limit: u64,
) -> Result<u64, ArchiveReadError> {
    let mut fixed = [0; 10];
    source.read_exact(&mut fixed).map_err(read_error)?;
    if !gzip_signature(&fixed) || fixed[3] & 0xe0 != 0 {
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
    let bounded_len = available.min(header_limit);
    let incomplete = || {
        if bounded_len < available {
            exhausted()
        } else {
            ArchiveReadError::Corrupt
        }
    };
    let mut remaining = source.take(bounded_len.checked_sub(10).ok_or_else(incomplete)?);
    let flags = fixed[3];
    if flags & 0x04 != 0 {
        let mut length = [0; 2];
        remaining
            .read_exact(&mut length)
            .map_err(|_| incomplete())?;
        let length = u64::from(u16::from_le_bytes(length));
        skip_gzip_header_bytes(&mut remaining, length, incomplete)?;
    }
    for flag in [0x08, 0x10] {
        if flags & flag != 0 {
            loop {
                let chunk = remaining.fill_buf().map_err(read_error)?;
                if chunk.is_empty() {
                    return Err(incomplete());
                }
                if let Some(nul) = chunk.iter().position(|byte| *byte == 0) {
                    remaining.consume(nul + 1);
                    break;
                }
                let consumed = chunk.len();
                remaining.consume(consumed);
            }
        }
    }
    if flags & 0x02 != 0 {
        skip_gzip_header_bytes(&mut remaining, 2, incomplete)?;
    }
    Ok(bounded_len - remaining.limit())
}

fn skip_gzip_header_bytes(
    mut source: impl Read,
    length: u64,
    incomplete: impl FnOnce() -> ArchiveReadError,
) -> Result<(), ArchiveReadError> {
    let skipped =
        io::copy(&mut source.by_ref().take(length), &mut io::sink()).map_err(read_error)?;
    if skipped != length {
        return Err(incomplete());
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct MemberSelection<'a> {
    extensions: &'a [&'a str],
    max_bytes: usize,
    arduboy: bool,
    wrapped_disk_names: bool,
}

impl MemberSelection<'_> {
    fn cartridge(cartridge: CartridgeSystem, limits: ArchiveReadLimits) -> Self {
        Self {
            extensions: cartridge.extensions(),
            max_bytes: usize::try_from(limits.decoded_bytes).unwrap_or(usize::MAX),
            arduboy: matches!(cartridge, CartridgeSystem::Arduboy),
            wrapped_disk_names: matches!(cartridge, CartridgeSystem::Apple2),
        }
    }

    fn check_companion(self, name: &str) -> Result<(), ArchiveReadError> {
        if self.arduboy {
            let file = name.rsplit(['/', '\\']).next().unwrap_or(name);
            let extension = Path::new(file)
                .extension()
                .and_then(|extension| extension.to_str());
            if file.eq_ignore_ascii_case("info.json")
                || extension.is_some_and(|ext| ext.eq_ignore_ascii_case("bin"))
            {
                return Err(ArchiveReadError::UnsupportedLayout);
            }
        }
        Ok(())
    }

    fn requires_package(self, name: &str) -> bool {
        self.arduboy && CartridgeSystem::Arduboy.requires_arduboy_package(name)
    }

    fn accepts(self, name: &str) -> bool {
        self.matching_extension(name).is_some()
    }

    fn matching_extension(self, name: &str) -> Option<usize> {
        let path = Path::new(name);
        let path = match path.extension().and_then(|extension| extension.to_str()) {
            Some(extension)
                if self.wrapped_disk_names
                    && ["zip", "7z", "gz", "gzip"]
                        .iter()
                        .any(|wrapper| extension.eq_ignore_ascii_case(wrapper)) =>
            {
                // A named disk counts toward ambiguity even inside a nested wrapper.
                path.file_stem().map_or(path, Path::new)
            }
            _ => path,
        };
        path.extension()
            .and_then(|ext| ext.to_str())
            .and_then(|ext| {
                self.extensions
                    .iter()
                    .position(|candidate| ext.eq_ignore_ascii_case(candidate))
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
fn copy_bounded(
    reader: impl Read,
    max_bytes: u64,
    output: &mut impl Write,
) -> Result<u64, ArchiveReadError> {
    let written =
        io::copy(&mut reader.take(max_bytes.saturating_add(1)), output).map_err(read_error)?;
    check_limit(written, max_bytes, ArchiveResource::DecodedBytes)?;
    Ok(written)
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

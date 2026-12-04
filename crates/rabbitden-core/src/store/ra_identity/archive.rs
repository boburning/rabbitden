use super::CartridgeSystem;
use flate2::bufread::GzDecoder;
use rabbitden_rcheevos::CartridgeHashError;
use sevenz_rust2::{Archive, BlockDecoder, EncoderMethod, Password};
use std::{
    borrow::Cow,
    io::{Cursor, Read},
    path::Path,
};
use zip::{
    ZipArchive,
    read::{ArchiveOffset, Config, ZipFile, ZipFileEntry},
    result::{ZipError, ZipResult},
    unstable::{
        format::{
            blocks::{Zip32CentralDirectoryEnd, ZipCentralEntryBlock, ZipLocalEntryBlock},
            data_descriptor::{ZipDataDescriptor, ZipDataDescriptorBlock},
            flags::ZipFlags,
        },
        stream::{ZipStreamReader, ZipStreamVisitor},
    },
};

const MAX_ARCHIVE_ENTRIES: usize = 128;
const MAX_7Z_HEADER_KIB: usize = 128;
const MAX_7Z_DECODER_KIB: usize = 32 * 1024;
// lzma-rust2 counts 40 KiB of decoder state and a 64 KiB range buffer
// in addition to the LZMA2 dictionary. The next dictionary size is 48 MiB.
const LZMA2_DECODER_OVERHEAD_KIB: usize = 104;

/// Identify a cartridge inside a verified archive without extracting files to disk.
pub(super) fn hash_image(
    cartridge: CartridgeSystem,
    bytes: &[u8],
) -> Result<String, CartridgeHashError> {
    cartridge.hash(&image(cartridge, bytes)?)
}

pub(super) fn image(
    cartridge: CartridgeSystem,
    bytes: &[u8],
) -> Result<Cow<'_, [u8]>, CartridgeHashError> {
    member(
        bytes,
        cartridge.extensions(),
        cartridge.max_bytes(),
        cartridge.source_limit(),
    )
    .ok_or(CartridgeHashError::UnsupportedFormat)
}

pub(super) fn member<'a>(
    bytes: &'a [u8],
    extensions: &[&str],
    max_bytes: usize,
    max_7z_total_bytes: usize,
) -> Option<Cow<'a, [u8]>> {
    let selection = MemberSelection {
        extensions,
        max_bytes,
    };
    let unpacked = if zip_signature(bytes) {
        zip_member(bytes, selection)?
    } else if seven_zip_signature(bytes) {
        seven_zip_member(bytes, selection, max_7z_total_bytes as u64)?
    } else if gzip_signature(bytes) {
        gzip_image(bytes, max_bytes)?
    } else {
        return (bytes.len() <= max_bytes).then_some(Cow::Borrowed(bytes));
    };
    (!zip_signature(&unpacked) && !seven_zip_signature(&unpacked) && !gzip_signature(&unpacked))
        .then_some(Cow::Owned(unpacked))
}

fn zip_signature(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06")
}

fn seven_zip_signature(bytes: &[u8]) -> bool {
    bytes.starts_with(b"7z\xbc\xaf\x27\x1c")
}

fn gzip_signature(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x1f, 0x8b, 0x08])
}

#[cfg(feature = "ra-web-api")]
pub(in crate::store) fn contains_bps_archive(bytes: &[u8], extension: &str) -> bool {
    matches_archive_format(bytes, extension)
        && member(
            bytes,
            &["bps"],
            super::MAX_BPS_PATCH_BYTES,
            super::MAX_BPS_PATCH_BYTES,
        )
        .is_some_and(|patch| patch.starts_with(b"BPS1"))
}

#[cfg(feature = "ra-web-api")]
pub(super) fn matches_archive_format(bytes: &[u8], extension: &str) -> bool {
    match extension {
        "zip" => zip_signature(bytes),
        "7z" => seven_zip_signature(bytes),
        _ => false,
    }
}

fn gzip_image(bytes: &[u8], max_bytes: usize) -> Option<Vec<u8>> {
    // The buffered decoder returns unused input. Read through the trailer to
    // validate CRC and size, then reject any second member or trailing bytes.
    let mut decoder = GzDecoder::new(bytes);
    let mut image = Vec::new();
    decoder
        .by_ref()
        .take(max_bytes as u64 + 1)
        .read_to_end(&mut image)
        .ok()?;
    (image.len() <= max_bytes && decoder.into_inner().is_empty()).then_some(image)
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

fn zip_member(bytes: &[u8], selection: MemberSelection<'_>) -> Option<Vec<u8>> {
    streaming_zip_member(bytes, selection).or_else(|| descriptor_zip_member(bytes, selection))
}

fn streaming_zip_member(bytes: &[u8], selection: MemberSelection<'_>) -> Option<Vec<u8>> {
    let mut selected = ZipSelection {
        selection,
        local_count: 0,
        central_count: 0,
        image: None,
    };
    // The visitor stops each pass before the reader can retain excessive metadata.
    // The reader validates local headers against the central directory before returning.
    ZipStreamReader::new(Cursor::new(bytes))
        .enforce_header_consistency(true)
        .visit(&mut selected)
        .ok()?;
    selected.image
}

struct ZipSelection<'a> {
    selection: MemberSelection<'a>,
    local_count: usize,
    central_count: usize,
    image: Option<Vec<u8>>,
}

impl ZipStreamVisitor for ZipSelection<'_> {
    fn visit_file<R: Read>(&mut self, file: &mut ZipFile<'_, R>) -> ZipResult<()> {
        count_zip_entry(&mut self.local_count)?;
        if file.is_dir() || !self.selection.accepts(&file.name()?) {
            return Ok(());
        }
        let size = file.size();
        if self.image.is_some() || file.encrypted() || size > self.selection.max_bytes as u64 {
            return Err(ZipError::UnsupportedArchive(
                "Unsupported archive member selection",
            ));
        }
        self.image = Some(read_zip_image(file)?);
        Ok(())
    }

    fn visit_additional_metadata(&mut self, entry: &ZipFileEntry<'_>) -> ZipResult<()> {
        count_zip_entry(&mut self.central_count)?;
        let unix_type = entry.unix_mode().unwrap_or(0) & 0o170000;
        if !entry.is_dir()
            && self.selection.accepts(&entry.name()?)
            && (!entry.is_file() || !matches!(unix_type, 0 | 0o100000))
        {
            return Err(ZipError::UnsupportedArchive(
                "Archive member is not a regular file",
            ));
        }
        Ok(())
    }
}

fn count_zip_entry(count: &mut usize) -> ZipResult<()> {
    *count += 1;
    if *count > MAX_ARCHIVE_ENTRIES {
        return Err(ZipError::UnsupportedArchive("Too many archive entries"));
    }
    Ok(())
}

fn descriptor_zip_member(bytes: &[u8], selection: MemberSelection<'_>) -> Option<Vec<u8>> {
    let directory_start = bounded_zip32_directory(bytes)?;
    let config = Config {
        archive_offset: ArchiveOffset::Known(0),
    };
    let mut archive = ZipArchive::with_config(config, Cursor::new(bytes)).ok()?;
    archive.validate_header_consistency().ok()?;

    let mut ranges = Vec::with_capacity(archive.len());
    let mut selected = None;
    let mut has_descriptor = false;
    for index in 0..archive.len() {
        let entry = archive.by_index_raw(index).ok()?;
        let start = entry.header_start();
        let mut end = entry.data_start()?.checked_add(entry.compressed_size())?;
        let uses_descriptor = entry.flags().is_using_data_descriptor();
        if !entry.is_dir() && selection.accepts(&entry.name().ok()?) {
            let unix_type = entry.unix_mode().unwrap_or(0) & 0o170000;
            if selected.is_some()
                || !entry.is_file()
                || !matches!(unix_type, 0 | 0o100000)
                || entry.size() > selection.max_bytes as u64
            {
                return None;
            }
            selected = Some(index);
        }
        drop(entry);
        if uses_descriptor {
            let metadata = archive.by_index_with_data_descriptor(index).ok()?;
            let Some(ZipDataDescriptor::ZipDataDescriptorBlock(descriptor)) =
                metadata.data_descriptor()
            else {
                return None;
            };
            if descriptor.crc32 != metadata.crc32()
                || u64::from(descriptor.compressed_size) != metadata.compressed_size()
                || u64::from(descriptor.uncompressed_size) != metadata.size()
            {
                return None;
            }
            has_descriptor = true;
            end = end.checked_add(ZipDataDescriptorBlock::SIZE as u64)?;
        }
        ranges.push((start, end));
    }
    // The pinned consistency check accounts for headers and compressed data.
    // Include each descriptor in the physical layout before identifying a member.
    ranges.sort_unstable();
    let end = ranges
        .into_iter()
        .try_fold(0, |previous_end, (start, end)| {
            (start == previous_end).then_some(end)
        })?;
    if !has_descriptor || end != directory_start {
        return None;
    }
    read_zip_image(&mut archive.by_index(selected?).ok()?).ok()
}

fn read_zip_image<R: Read>(entry: &mut ZipFile<'_, R>) -> ZipResult<Vec<u8>> {
    let size = entry.size();
    let mut image = Vec::with_capacity(size as usize);
    entry.take(size + 1).read_to_end(&mut image)?;
    if image.len() as u64 != size {
        return Err(ZipError::UnsupportedArchive("Incomplete archive member"));
    }
    Ok(image)
}

fn bounded_zip32_directory(bytes: &[u8]) -> Option<u64> {
    // The seekable reader indexes entries during construction. Only allow a
    // terminal ZIP32 footer whose bounded central directory directly precedes it.
    // This gives the reader one terminal directory with no fallback on parse errors.
    let footer_offset = bytes.len().checked_sub(22)?;
    let mut footer = bytes.get(footer_offset..)?;
    let end = Zip32CentralDirectoryEnd::parse(&mut footer).ok()?;
    let count = usize::from(end.number_of_files);
    if !footer.is_empty()
        || end.may_be_zip64()
        || end.disk_number != 0
        || end.disk_with_central_directory != 0
        || end.number_of_files_on_this_disk != end.number_of_files
        || !(1..=MAX_ARCHIVE_ENTRIES).contains(&count)
        || u64::from(end.central_directory_offset) + u64::from(end.central_directory_size)
            != footer_offset as u64
    {
        return None;
    }
    let mut directory = bytes.get(end.central_directory_offset as usize..footer_offset)?;
    let supported_flags = u16::from(ZipFlags::CompressionSetting)
        | u16::from(ZipFlags::CompressionSetting2)
        | u16::from(ZipFlags::UsingDataDescriptor)
        | u16::from(ZipFlags::LanguageEncoding);
    for _ in 0..count {
        let entry = ZipCentralEntryBlock::parse(&mut directory).ok()?;
        let mut local_header =
            bytes.get(entry.offset as usize..end.central_directory_offset as usize)?;
        let local = ZipLocalEntryBlock::parse(&mut local_header).ok()?;
        if entry.disk_number != 0
            || entry.flags & !supported_flags != 0
            || local.flags != entry.flags
        {
            return None;
        }
        let variable_size = usize::from(entry.file_name_length)
            + usize::from(entry.extra_field_length)
            + usize::from(entry.file_comment_length);
        directory = directory.get(variable_size..)?;
    }
    directory
        .is_empty()
        .then_some(u64::from(end.central_directory_offset))
}

fn seven_zip_member(
    bytes: &[u8],
    selection: MemberSelection<'_>,
    max_total_bytes: u64,
) -> Option<Vec<u8>> {
    let mut source = Cursor::new(bytes);
    let password = Password::empty();
    // The crate also uses this limit for decoded header buffers. Use a separate,
    // smaller limit for metadata so file counts cannot drive large allocations.
    let archive =
        Archive::read_with_memory_limit(&mut source, &password, MAX_7Z_HEADER_KIB).ok()?;
    if archive.files.len() > MAX_ARCHIVE_ENTRIES {
        return None;
    }
    let total = archive
        .files
        .iter()
        .try_fold(0_u64, |total, entry| total.checked_add(entry.size))?;
    if total > max_total_bytes {
        return None;
    }
    let mut selected = None;
    for (index, entry) in archive.files.iter().enumerate() {
        if entry.is_directory || !selection.accepts(&entry.name) {
            continue;
        }
        // A 7z member can carry a Windows reparse bit or Unix file type in its attributes.
        let attributes = entry.windows_attributes;
        let unix_type = (attributes >> 16) & 0o170000;
        if selected.is_some()
            || entry.is_anti_item
            || !entry.has_stream
            || (attributes & 0x410 != 0)
            || !matches!(unix_type, 0 | 0o100000)
            || archive.is_file_encrypted(index)
            || entry.size > selection.max_bytes as u64
        {
            return None;
        }
        selected = Some((index, entry));
    }
    let (index, member) = selected?;
    let block_index = archive.stream_map.file_block_index[index]?;
    let block = archive.blocks.get(block_index)?;
    let [coder] = block.coders.as_slice() else {
        return None;
    };
    let method = coder.encoder_method_id();
    if !matches!(
        method,
        EncoderMethod::ID_COPY | EncoderMethod::ID_LZMA | EncoderMethod::ID_LZMA2
    ) || block.get_unpack_size() > max_total_bytes
    {
        return None;
    }

    let memory_limit = if method == EncoderMethod::ID_LZMA2 {
        MAX_7Z_DECODER_KIB + LZMA2_DECODER_OVERHEAD_KIB
    } else {
        MAX_7Z_DECODER_KIB
    };
    let decoder = BlockDecoder::new_with_memory_limit(
        1,
        memory_limit,
        block_index,
        &archive,
        &password,
        &mut source,
    );
    let size = member.size;
    let mut image = Vec::with_capacity(size as usize);
    // Finish the block to verify its CRC even if the selected entry appears first.
    decoder
        .for_each_entries(&mut |entry, reader| {
            if std::ptr::eq(entry, member) {
                reader.take(size + 1).read_to_end(&mut image)?;
            }
            Ok(true)
        })
        .ok()?;
    (image.len() as u64 == size).then_some(image)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Library, RaHashStatus};
    use flate2::{Compression, write::GzEncoder};
    use sevenz_rust2::{ArchiveEntry, ArchiveWriter, encoder_options::Lzma2Options};
    use std::{fs, io::Write};
    use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

    fn gzip(image: &[u8]) -> Vec<u8> {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(image).unwrap();
        encoder.finish().unwrap()
    }

    fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        zip_with_method(entries, CompressionMethod::Deflated)
    }

    fn zip_with_method(entries: &[(&str, &[u8])], method: CompressionMethod) -> Vec<u8> {
        let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default().compression_method(method);
        for (name, bytes) in entries {
            archive.start_file(*name, options).unwrap();
            archive.write_all(bytes).unwrap();
        }
        archive.finish().unwrap().into_inner()
    }

    fn seven_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        seven_zip_with_options(entries, Lzma2Options::from_level(1))
    }

    fn seven_zip_with_options(entries: &[(&str, &[u8])], options: Lzma2Options) -> Vec<u8> {
        let mut archive = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
        archive.set_content_methods(vec![options.into()]);
        for (name, bytes) in entries {
            archive
                .push_archive_entry(ArchiveEntry::new_file(name), Some(*bytes))
                .unwrap();
        }
        archive.finish().unwrap().into_inner()
    }

    fn snes_lorom() -> Vec<u8> {
        let mut image = vec![0; 0x8000];
        image[..3].copy_from_slice(&[0x78, 0x80, 0xfe]);
        image[0x7fd5] = 0x20;
        image[0x7fd7] = 5;
        image[0x7fdc..0x7fe0].copy_from_slice(&[0x66, 0xfb, 0x99, 0x04]);
        image[0x7ffc..0x7ffe].copy_from_slice(&[0, 0x80]);
        image
    }

    fn mega_drive() -> Vec<u8> {
        let mut image = vec![0; 0x20000];
        image[0x100..0x110].copy_from_slice(b"SEGA MEGA DRIVE ");
        image[0x1a4..0x1a8].copy_from_slice(&0x1ffff_u32.to_be_bytes());
        image[0x1ffff] = 0x37;
        image
    }

    fn nintendo64(last_byte: u8) -> Vec<u8> {
        let mut image = vec![0; 32_768];
        image[..4].copy_from_slice(&[0x80, 0x37, 0x12, 0x40]);
        image[32_767] = last_byte;
        image
    }

    #[tokio::test]
    async fn archive_identification_matches_inner_cartridges_and_verifies_outer_copy() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        fs::create_dir(&games).unwrap();

        let mut gb = vec![0; 32_768];
        gb[0x14d] = 0xe7;
        gb[32_767] = 0x37;
        let mut gbc = gb.clone();
        gbc[0x143] = 0xc0;
        gbc[0x14d] = 0x27;
        let mut gba = vec![0; 32 * 1024 * 1024];
        gba[0xb2] = 0x96;
        gba[0xbd] = 0x51;
        *gba.last_mut().unwrap() = 0x37;
        let mut nes = vec![0; 16 + 16_384];
        nes[..4].copy_from_slice(b"NES\x1a");
        nes[4] = 1;
        let mut snes = vec![0x5a; 512];
        snes.extend(snes_lorom());
        let cases = [
            (
                1,
                "nested/fixture.GEN",
                mega_drive(),
                "7f51582123b3a7766b99d24193d7f5c1",
            ),
            (
                2,
                "nested/fixture.Z64",
                nintendo64(0x37),
                "8d598e04af6e3ae643c06316f4eb2be6",
            ),
            (
                3,
                "nested/fixture.SMC",
                snes,
                "8015cacd1b4501b92bca1c66c6878e3b",
            ),
            (
                4,
                "nested/fixture.GB",
                gb,
                "8145426a211b5f84e9ee23fe2daade70",
            ),
            (
                5,
                "nested/fixture.GBA",
                gba,
                "2b723a6399c5e22f858b3f55d0d2f2cd",
            ),
            (
                6,
                "nested/fixture.GBC",
                gbc,
                "ed9d4652370e70128c513e52754c7df1",
            ),
            (
                7,
                "nested/fixture.nes",
                nes,
                "ce338fe6899778aacfc28414f2d9498b",
            ),
        ];
        for (system, name, image, _) in &cases {
            let entries = [
                (*name, image.as_slice()),
                ("readme.txt", b"Synthetic fixture"),
            ];
            let (zip_archive, seven_zip_archive) = if *system == 5 {
                // Exercise the source limit as well as the decoded cartridge limit.
                let stored = zip_with_method(&entries, CompressionMethod::Stored);
                assert!(stored.len() > image.len());
                let mut options = Lzma2Options::from_level(1);
                options.set_dictionary_size(32 * 1024 * 1024);
                (stored, seven_zip_with_options(&entries, options))
            } else {
                (zip(&entries), seven_zip(&entries[..1]))
            };
            fs::write(games.join(format!("{system}.zip")), zip_archive).unwrap();
            fs::write(games.join(format!("{system}.7z")), seven_zip_archive).unwrap();
            fs::write(games.join(format!("{system}.gz")), gzip(image)).unwrap();
        }

        let library = Library::open(temp.path().join("workspace/library.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        for entry in library.snapshot().await.unwrap().entries {
            let (system, _, _, expected) = cases
                .iter()
                .find(|(system, ..)| entry.file_name.starts_with(&format!("{system}.")))
                .unwrap();
            let report = library.identify_ra_copy(&entry.id, *system).await.unwrap();
            let RaHashStatus::Computed {
                ra_hash,
                file_sha256,
                ..
            } = report.probe.result
            else {
                panic!("Expected an archive hash for {}", entry.file_name);
            };
            assert_eq!(&ra_hash, expected);
            assert_eq!(file_sha256, entry.sha256);
            assert_eq!(
                report.identity.unwrap().observation.unwrap().ra_hash,
                ra_hash
            );

            // Change only the container without rescanning. Its saved fingerprint is stale.
            let path = games.join(&entry.file_name);
            let mut changed = fs::read(&path).unwrap();
            let last = changed.len() - 1;
            changed[last] ^= 1;
            fs::write(path, changed).unwrap();
            let changed = library.probe_ra_hash(&entry.id, *system).await.unwrap();
            assert!(matches!(changed.result, RaHashStatus::CopyChanged));
        }
    }

    #[test]
    fn nintendo64_requires_a_complete_big_endian_boot_region() {
        let cartridge = CartridgeSystem::Nintendo64;
        let image = nintendo64(0x37);
        assert_eq!(
            hash_image(cartridge, &image[..0xffc]),
            Err(CartridgeHashError::MalformedImage)
        );
        assert_eq!(
            hash_image(cartridge, &image[..image.len() - 1]),
            Err(CartridgeHashError::UnsupportedFormat)
        );
        assert_eq!(
            hash_image(cartridge, &zip(&[("wrong-system.n64", &image)])),
            Err(CartridgeHashError::UnsupportedFormat)
        );
        for magic in [
            [0x37, 0x80, 0x40, 0x12],
            [0x40, 0x12, 0x37, 0x80],
            [0xe8, 0, 0, 0],
        ] {
            let mut other = image.clone();
            other[..4].copy_from_slice(&magic);
            assert_eq!(
                hash_image(cartridge, &other),
                Err(CartridgeHashError::UnsupportedFormat)
            );
        }
    }

    #[test]
    fn simultaneous_nintendo64_hashes_read_their_own_images() {
        let jobs = [
            (0x19, "cebd6ec9625a7256fd8c78b2dcd4bf12"),
            (0x37, "8d598e04af6e3ae643c06316f4eb2be6"),
        ];
        let start = std::sync::Barrier::new(jobs.len());
        std::thread::scope(|scope| {
            for (last_byte, expected) in jobs {
                let start = &start;
                scope.spawn(move || {
                    let image = nintendo64(last_byte);
                    start.wait();
                    for _ in 0..8 {
                        assert_eq!(
                            CartridgeSystem::Nintendo64.hash(&image).as_deref(),
                            Ok(expected)
                        );
                    }
                });
            }
        });
    }

    #[test]
    fn mega_drive_requires_a_linear_cartridge_and_one_archive_candidate() {
        let mut image = mega_drive();
        let cartridge = CartridgeSystem::MegaDrive;
        let raw_hash = hash_image(cartridge, &image);
        assert_eq!(raw_hash.as_deref(), Ok("7f51582123b3a7766b99d24193d7f5c1"));
        assert_eq!(
            hash_image(cartridge, &zip(&[("fixture.BIN", &image)])),
            raw_hash
        );
        let ambiguous = [
            ("fixture.md", image.as_slice()),
            ("second.gen", image.as_slice()),
        ];
        for archive in [zip(&ambiguous), seven_zip(&ambiguous)] {
            assert_eq!(
                hash_image(cartridge, &archive),
                Err(CartridgeHashError::UnsupportedFormat)
            );
        }
        assert_eq!(
            hash_image(cartridge, &image[..image.len() - 2]),
            Err(CartridgeHashError::UnsupportedFormat)
        );
        image[0x1a4..0x1a8].copy_from_slice(&0x000f_ffff_u32.to_be_bytes());
        assert!(hash_image(cartridge, &image).is_ok());
        assert_eq!(
            hash_image(cartridge, &image[..image.len() - 2]),
            Err(CartridgeHashError::UnsupportedFormat)
        );
        for end in [0x0007_ffff_u32, 0x003f_ffff] {
            image[0x1a4..0x1a8].copy_from_slice(&end.to_be_bytes());
            assert_eq!(
                hash_image(cartridge, &image),
                Err(CartridgeHashError::UnsupportedFormat)
            );
        }
        image[0x1a4..0x1a8].copy_from_slice(&0x1ffff_u32.to_be_bytes());
        image[0x100..0x110].copy_from_slice(b"SEGA GENESIS    ");
        assert!(hash_image(cartridge, &image).is_ok());
        image[0x100..0x110].copy_from_slice(b"SEGA 32X        ");
        assert_eq!(
            hash_image(cartridge, &image),
            Err(CartridgeHashError::UnsupportedFormat)
        );
    }

    #[test]
    fn snes_checks_header_layout_and_counts_both_archive_extensions() {
        let mut image = snes_lorom();
        let snes = CartridgeSystem::Snes;
        assert_eq!(
            hash_image(snes, &image).as_deref(),
            Ok("8015cacd1b4501b92bca1c66c6878e3b")
        );
        assert_eq!(
            hash_image(snes, &zip(&[("fixture.sfc", &image)])),
            hash_image(snes, &image)
        );
        let duplicate = [
            ("fixture.sfc", image.as_slice()),
            ("other.smc", image.as_slice()),
        ];
        for archive in [zip(&duplicate), seven_zip(&duplicate)] {
            assert_eq!(
                hash_image(snes, &archive),
                Err(CartridgeHashError::UnsupportedFormat)
            );
        }
        image[0x7fd5] = 0x21;
        assert_eq!(
            hash_image(snes, &image),
            Err(CartridgeHashError::UnsupportedFormat)
        );
        let mut hirom = vec![0; 0x8000];
        hirom.extend(image);
        assert!(hash_image(snes, &hirom).is_ok());
        hirom[0xffdc] ^= 1;
        assert_eq!(
            hash_image(snes, &hirom),
            Err(CartridgeHashError::UnsupportedFormat)
        );
    }

    #[test]
    fn game_boy_advance_checks_header_bytes_instead_of_the_member_name() {
        let mut image = vec![0; 32_768];
        image[0xb2] = 0x96;
        image[0xbd] = 0x51;
        assert_eq!(
            hash_image(CartridgeSystem::GameBoyAdvance, &image[..0xbd]),
            Err(CartridgeHashError::MalformedImage)
        );
        for offset in [0xb2, 0xbd] {
            image[offset] ^= 1;
            assert_eq!(
                hash_image(
                    CartridgeSystem::GameBoyAdvance,
                    &zip(&[("invalid.gba", &image)])
                ),
                Err(CartridgeHashError::UnsupportedFormat)
            );
            image[offset] ^= 1;
        }
        assert_eq!(
            hash_image(
                CartridgeSystem::GameBoyAdvance,
                &zip(&[("wrong-system.gbc", &image)])
            ),
            Err(CartridgeHashError::UnsupportedFormat)
        );
    }

    #[test]
    fn gzip_checks_its_trailer_and_allows_only_one_bounded_member() {
        let mut image = vec![0_u8; 32_768];
        image[0x14d] = 0xe7;
        let good = gzip(&image);
        assert_eq!(
            gzip_image(&good, image.len()).as_deref(),
            Some(image.as_slice())
        );
        assert_eq!(gzip_image(&good, image.len() - 1), None);

        let mut bad_crc = good.clone();
        let trailer_start = bad_crc.len() - 8;
        bad_crc[trailer_start] ^= 1;
        let mut bad_size = good.clone();
        bad_size[trailer_start + 4] ^= 1;
        let truncated = &good[..good.len() - 1];
        let concatenated = [good.as_slice(), gzip(&[]).as_slice()].concat();
        let trailing = [good.as_slice(), &[0]].concat();
        for invalid in [&bad_crc, &bad_size, truncated, &concatenated, &trailing] {
            assert_eq!(
                hash_image(CartridgeSystem::GameBoy, invalid),
                Err(CartridgeHashError::UnsupportedFormat)
            );
        }
        image[..3].copy_from_slice(&[0x1f, 0x8b, 0x08]);
        assert_eq!(
            hash_image(CartridgeSystem::GameBoy, &gzip(&image)),
            Err(CartridgeHashError::UnsupportedFormat)
        );
    }

    #[test]
    fn zip_data_descriptors_must_match_the_bounded_directory() {
        let mut image = vec![0_u8; 32_768];
        image[0x14d] = 0xe7;
        let mut writer = ZipWriter::new_stream(Vec::new());
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        writer.start_file("nested/game.gb", options).unwrap();
        writer.write_all(&image).unwrap();
        writer.start_file("readme.txt", options).unwrap();
        writer.write_all(b"synthetic fixture").unwrap();
        let bytes = writer.finish().unwrap().into_inner();
        assert!(
            streaming_zip_member(
                &bytes,
                MemberSelection {
                    extensions: &["gb"],
                    max_bytes: CartridgeSystem::GameBoy.max_bytes()
                }
            )
            .is_none()
        );
        assert_eq!(
            hash_image(CartridgeSystem::GameBoy, &bytes),
            CartridgeSystem::GameBoy.hash(&image)
        );

        let mut bad_crc = bytes.clone();
        let descriptor = bad_crc
            .windows(4)
            .position(|window| window == b"PK\x07\x08")
            .unwrap();
        bad_crc[descriptor + 4] ^= 1;
        assert_eq!(
            hash_image(CartridgeSystem::GameBoy, &bad_crc),
            Err(CartridgeHashError::UnsupportedFormat)
        );

        let mut bad_count = bytes.clone();
        let footer = bad_count.len() - 22;
        bad_count[footer + 8..footer + 12].copy_from_slice(&[1, 0, 1, 0]);
        assert_eq!(
            hash_image(CartridgeSystem::GameBoy, &bad_count),
            Err(CartridgeHashError::UnsupportedFormat)
        );

        let mut bad_disk = bytes.clone();
        let directory = bounded_zip32_directory(&bytes).unwrap() as usize;
        bad_disk[directory + 34] = 1;
        assert_eq!(
            hash_image(CartridgeSystem::GameBoy, &bad_disk),
            Err(CartridgeHashError::UnsupportedFormat)
        );

        let mut patched_data = bytes.clone();
        let patched_flag = u16::from(ZipFlags::CompressedPatchedData) as u8;
        patched_data[6] |= patched_flag;
        assert!(bounded_zip32_directory(&patched_data).is_none());
        patched_data[directory + 8] |= patched_flag;
        assert_eq!(
            hash_image(CartridgeSystem::GameBoy, &patched_data),
            Err(CartridgeHashError::UnsupportedFormat)
        );
    }

    #[test]
    fn zip_requires_consistent_headers_and_rejects_nested_cartridges() {
        let mut image = vec![0_u8; 32_768];
        image[0x14d] = 0xe7;
        let mut zip_with_mismatched_name = zip(&[("game.gb", &image)]);
        let central_name = zip_with_mismatched_name
            .windows(b"game.gb".len())
            .rposition(|window| window == b"game.gb")
            .unwrap();
        zip_with_mismatched_name[central_name] = b'x';
        assert_eq!(
            hash_image(CartridgeSystem::GameBoy, &zip_with_mismatched_name),
            Err(CartridgeHashError::UnsupportedFormat)
        );

        // An archive signature can occur in bytes that still pass a cartridge's size
        // and checksum checks. Do not treat a nested container as a cartridge.
        image[..4].copy_from_slice(b"PK\x03\x04");
        assert_eq!(
            hash_image(CartridgeSystem::GameBoy, &zip(&[("nested.gb", &image)])),
            Err(CartridgeHashError::UnsupportedFormat)
        );
    }

    #[test]
    fn archives_with_multiple_or_oversized_candidates_are_unsupported() {
        let two = [("one.gb", &b"first"[..]), ("two.gb", &b"second"[..])];
        let many_names: Vec<_> = (0..MAX_ARCHIVE_ENTRIES)
            .map(|i| format!("{i}.txt"))
            .collect();
        let mut many: Vec<_> = many_names
            .iter()
            .map(|name| (name.as_str(), &b"x"[..]))
            .collect();
        let mut image = vec![0; 32_768];
        image[0x14d] = 0xe7;
        many.insert(0, ("game.gb", image.as_slice()));
        assert_eq!(
            hash_image(CartridgeSystem::GameBoy, &zip(&many[..MAX_ARCHIVE_ENTRIES])),
            CartridgeSystem::GameBoy.hash(&image)
        );
        let oversized = vec![0; CartridgeSystem::GameBoy.max_bytes() + 1];
        let oversized = [("large.gb", oversized.as_slice())];
        for archive in [
            zip(&two),
            seven_zip(&two),
            zip(&oversized),
            seven_zip(&oversized),
            zip(&many),
            seven_zip(&many),
        ] {
            assert_eq!(
                hash_image(CartridgeSystem::GameBoy, &archive),
                Err(CartridgeHashError::UnsupportedFormat)
            );
        }
    }
}

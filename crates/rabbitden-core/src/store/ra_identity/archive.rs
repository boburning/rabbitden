use super::DesktopCartridge;
use rabbitden_rcheevos::CartridgeHashError;
use sevenz_rust2::{ArchiveReader, Password};
use std::{
    io::{Cursor, Read},
    path::Path,
};
use zip::ZipArchive;

pub(super) const MAX_SOURCE_BYTES: usize = 16 * 1024 * 1024;
const MAX_ARCHIVE_ENTRIES: usize = 128;
const MAX_7Z_MEMORY_KIB: usize = 32 * 1024;
const MAX_7Z_TOTAL_BYTES: u64 = 16 * 1024 * 1024;

/// Identify a cartridge inside a verified archive without extracting files to disk.
pub(super) fn hash_image(
    cartridge: DesktopCartridge,
    bytes: &[u8],
) -> Result<String, CartridgeHashError> {
    let unpacked = if bytes.starts_with(b"PK\x03\x04") {
        Some(zip_member(bytes, cartridge))
    } else if bytes.starts_with(b"7z\xbc\xaf\x27\x1c") {
        Some(seven_zip_member(bytes, cartridge))
    } else {
        None
    };
    match unpacked {
        Some(Some(image)) => cartridge.hash(&image),
        Some(None) => Err(CartridgeHashError::UnsupportedFormat),
        None if bytes.len() > cartridge.max_bytes() => Err(CartridgeHashError::UnsupportedFormat),
        None => cartridge.hash(bytes),
    }
}

fn candidate(name: &str, cartridge: DesktopCartridge) -> bool {
    let extension = match cartridge {
        DesktopCartridge::GameBoy => "gb",
        DesktopCartridge::Nes => "nes",
    };
    Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
}

fn zip_member(bytes: &[u8], cartridge: DesktopCartridge) -> Option<Vec<u8>> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).ok()?;
    if archive.len() > MAX_ARCHIVE_ENTRIES || archive.has_duplicate_names() {
        return None;
    }
    let mut selected = None;
    for index in 0..archive.len() {
        let entry = archive.by_index_raw(index).ok()?;
        if entry.is_dir() || !candidate(&entry.name().ok()?, cartridge) {
            continue;
        }
        if selected.is_some() || !entry.is_file() || entry.encrypted() {
            return None;
        }
        selected = Some(index);
    }
    let mut entry = archive.by_index(selected?).ok()?;
    let size = entry.size();
    if size > cartridge.max_bytes() as u64 {
        return None;
    }
    let mut image = Vec::with_capacity(size as usize);
    entry.by_ref().take(size + 1).read_to_end(&mut image).ok()?;
    (image.len() as u64 == size).then_some(image)
}

fn seven_zip_member(bytes: &[u8], cartridge: DesktopCartridge) -> Option<Vec<u8>> {
    let mut reader = ArchiveReader::new_with_memory_limit(
        Cursor::new(bytes),
        Password::empty(),
        MAX_7Z_MEMORY_KIB,
    )
    .ok()?;
    reader.set_thread_count(1);
    let archive = reader.archive();
    if archive.files.len() > MAX_ARCHIVE_ENTRIES {
        return None;
    }
    let total = archive
        .files
        .iter()
        .try_fold(0_u64, |total, entry| total.checked_add(entry.size))?;
    if total > MAX_7Z_TOTAL_BYTES {
        return None;
    }
    let mut selected = None;
    for (index, entry) in archive.files.iter().enumerate() {
        if entry.is_directory || !candidate(&entry.name, cartridge) {
            continue;
        }
        // A 7z member can carry a Windows reparse bit or Unix file type in its attributes.
        let attributes = entry.windows_attributes;
        let unix_type = (attributes >> 16) & 0o170000;
        if selected.is_some()
            || entry.is_anti_item
            || !entry.has_stream
            || (attributes & 0x400 != 0)
            || !matches!(unix_type, 0 | 0o100000)
            || archive.is_file_encrypted(index)
            || entry.size > cartridge.max_bytes() as u64
        {
            return None;
        }
        selected = Some(entry);
    }
    let member = selected?;
    if archive
        .files
        .iter()
        .filter(|entry| entry.name == member.name)
        .count()
        != 1
    {
        return None;
    }
    let size = member.size;
    let name = member.name.clone();
    let image = reader.read_file(&name).ok()?;
    (image.len() as u64 == size).then_some(image)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Library, RaHashStatus};
    use sevenz_rust2::{ArchiveEntry, ArchiveWriter};
    use std::{fs, io::Write};
    use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

    fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (name, bytes) in entries {
            archive.start_file(*name, options).unwrap();
            archive.write_all(bytes).unwrap();
        }
        archive.finish().unwrap().into_inner()
    }

    fn seven_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut archive = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
        for (name, bytes) in entries {
            archive
                .push_archive_entry(ArchiveEntry::new_file(name), Some(*bytes))
                .unwrap();
        }
        archive.finish().unwrap().into_inner()
    }

    #[tokio::test]
    async fn archive_identification_matches_inner_cartridges_and_verifies_outer_copy() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        fs::create_dir(&games).unwrap();

        let mut gb = vec![0; 32_768];
        gb[0x14d] = 0xe7;
        gb[32_767] = 0x37;
        let mut nes = vec![0; 16 + 16_384];
        nes[..4].copy_from_slice(b"NES\x1a");
        nes[4] = 1;
        let cases = [
            (
                4,
                "nested/fixture.GB",
                gb,
                "8145426a211b5f84e9ee23fe2daade70",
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
            fs::write(games.join(format!("{system}.zip")), zip(&entries)).unwrap();
            fs::write(games.join(format!("{system}.7z")), seven_zip(&entries)).unwrap();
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
    fn archives_with_multiple_or_oversized_candidates_are_unsupported() {
        let two = [("one.gb", &b"first"[..]), ("two.gb", &b"second"[..])];
        let oversized = vec![0; DesktopCartridge::GameBoy.max_bytes() + 1];
        let oversized = [("large.gb", oversized.as_slice())];
        for archive in [
            zip(&two),
            seven_zip(&two),
            zip(&oversized),
            seven_zip(&oversized),
        ] {
            assert_eq!(
                hash_image(DesktopCartridge::GameBoy, &archive),
                Err(CartridgeHashError::UnsupportedFormat)
            );
        }
    }
}

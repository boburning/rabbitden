use super::*;
use crate::{Library, RaHashStatus};
use ::zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};
use flate2::{Compression, write::GzEncoder};
use rabbitden_rcheevos::CartridgeHashError;
use sevenz_rust2::{
    Archive, ArchiveEntry, ArchiveWriter, EncoderConfiguration, EncoderMethod, Password,
    SourceReader, encoder_options::Lzma2Options,
};
use std::{
    fs,
    io::{Cursor, Write},
};

fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut writer = GzEncoder::new(Vec::new(), Compression::fast());
    writer.write_all(bytes).unwrap();
    writer.finish().unwrap()
}

fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    zip_with_method(entries, CompressionMethod::Deflated)
}

fn zip_with_method(entries: &[(&str, &[u8])], method: CompressionMethod) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(method);
    for (name, bytes) in entries {
        writer.start_file(*name, options).unwrap();
        writer.write_all(bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

#[test]
fn zip_member_reports_unreadable_scratch_storage_separately_from_zip_errors() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("write-only-snapshot");
    let mut source = fs::File::create(path).unwrap();
    source.write_all(&zip(&[("game.pbp", b"payload")])).unwrap();

    assert!(matches!(
        read_zip_member(source, &["pbp"], ArchiveReadLimits::default()),
        Err(crate::Error::Io { path, .. }) if path == std::env::temp_dir()
    ));
}

fn seven_zip(entries: &[(&str, &[u8])], method: EncoderMethod, solid: bool) -> Vec<u8> {
    seven_zip_with_configuration(entries, EncoderConfiguration::new(method), solid)
}

fn seven_zip_with_configuration(
    entries: &[(&str, &[u8])],
    configuration: EncoderConfiguration,
    solid: bool,
) -> Vec<u8> {
    let mut writer = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
    writer.set_content_methods(vec![configuration]);
    if solid {
        writer
            .push_archive_entries(
                entries
                    .iter()
                    .map(|(name, _)| ArchiveEntry::new_file(name))
                    .collect(),
                entries
                    .iter()
                    .map(|(_, data)| SourceReader::new(*data))
                    .collect(),
            )
            .unwrap();
    } else {
        for (name, bytes) in entries {
            writer
                .push_archive_entry(ArchiveEntry::new_file(name), Some(*bytes))
                .unwrap();
        }
    }
    writer.finish().unwrap().into_inner()
}

/// Create the scanned folder in the scanner's canonical form, which is a
/// verbatim path on Windows, so hand-built output paths share its prefix.
fn library_folder(temp: &tempfile::TempDir) -> std::path::PathBuf {
    let games = temp.path().join("games");
    fs::create_dir(&games).unwrap();
    fs::canonicalize(games).unwrap()
}

fn gb() -> Vec<u8> {
    let mut bytes = vec![0; 32_768];
    bytes[0x14d] = 0xe7;
    bytes[32_767] = 0x37;
    bytes
}

fn hash(cartridge: CartridgeSystem, bytes: &[u8]) -> String {
    cartridge.hash(&image(cartridge, bytes).unwrap()).unwrap()
}

#[test]
fn wrappers_preserve_the_known_cartridge_hash() {
    let image = gb();
    let expected = "8145426a211b5f84e9ee23fe2daade70";
    assert_eq!(hash(CartridgeSystem::GameBoy, &image), expected);
    for wrapped in [
        zip(&[("nested/fixture.GB", &image), ("readme.txt", b"fixture")]),
        seven_zip(&[("fixture.gb", &image)], EncoderMethod::LZMA2, false),
        gzip(&image),
    ] {
        assert_eq!(hash(CartridgeSystem::GameBoy, &wrapped), expected);
    }
}

#[tokio::test]
async fn reviewed_game_boy_copy_accepts_raw_and_zip_within_the_decoded_budget() {
    use crate::{ArchiveReadLimitOverrides, RaPreparation};
    use sha2::{Digest, Sha256};

    let temp = tempfile::tempdir().unwrap();
    let games = temp.path().join("games");
    fs::create_dir(&games).unwrap();
    let cartridge = gb();
    fs::write(games.join("raw.gb"), &cartridge).unwrap();
    let archive = zip(&[("raw.gb", &cartridge)]);
    fs::write(games.join("wrapped.gb"), &archive).unwrap();
    let alternate_suffix = zip(&[("nested/raw.GBC", &cartridge)]);
    fs::write(games.join("wrapped.zip"), &alternate_suffix).unwrap();
    let library = Library::open(temp.path().join("library.sqlite3"))
        .await
        .unwrap();
    library.scan(&games).await.unwrap();
    let listing = serde_json::json!({
        "formatVersion": 1, "systemId": 4, "pageGameId": 99,
        "sourceUrl": "https://retroachievements.org/game/99/hashes",
        "title": "Synthetic cartridge", "capturedAt": "2026-01-01T00:00:00Z",
        "listedHashCount": 1, "hashes": [{"md5": hash(CartridgeSystem::GameBoy, &cartridge), "labels": []}],
    }).to_string();
    let capture = temp.path().join("capture.json");
    fs::write(&capture, &listing).unwrap();
    library.import_ra_capture(&capture).await.unwrap();
    let capture_sha = hex::encode(Sha256::digest(listing.as_bytes()));
    let snapshot = library.snapshot().await.unwrap();
    let entry = |name| {
        snapshot
            .entries
            .iter()
            .find(|entry| entry.file_name == name)
            .unwrap()
    };
    let raw = entry("raw.gb");
    let wrapped = entry("wrapped.gb");
    let output = temp.path().join("prepared.gb");
    let decoded_limit = cartridge.len() as u64 - 1;
    let limited = library
        .clone()
        .with_ra_read_limit_overrides(ArchiveReadLimitOverrides {
            decoded_bytes: Some(decoded_limit),
            ..Default::default()
        });
    let limited_result = limited
        .prepare_reviewed_game_boy_copy(
            &raw.id,
            raw.sha256.clone(),
            99,
            capture_sha.clone(),
            &output,
        )
        .await
        .unwrap();
    assert!(matches!(
        limited_result,
        RaPreparation::CopyRejected {
            reason: RaHashStatus::ArchiveRejected {
                reason: ArchiveReadError::ResourceLimit {
                    resource: ArchiveResource::DecodedBytes,
                    limit
                }
            }
        } if limit == decoded_limit
    ));
    assert!(matches!(
        library
            .prepare_reviewed_game_boy_copy(
                &wrapped.id,
                wrapped.sha256.clone(),
                99,
                capture_sha.clone(),
                &output
            )
            .await
            .unwrap(),
        RaPreparation::CopyRejected {
            reason: RaHashStatus::UnsupportedFormat
        }
    ));
    assert!(!output.exists());
    let expected = hex::encode(Sha256::digest(&cartridge));
    for (name, output) in [
        ("raw.gb", output),
        ("wrapped.zip", temp.path().join("prepared-from-zip.gb")),
    ] {
        let source = entry(name);
        let RaPreparation::Prepared { copy } = library
            .prepare_reviewed_game_boy_copy(
                &source.id,
                source.sha256.clone(),
                99,
                capture_sha.clone(),
                &output,
            )
            .await
            .unwrap()
        else {
            panic!("Expected an exact Game Boy copy from {name}");
        };
        assert_eq!(copy.output_sha256, expected);
        assert_eq!(fs::read(output).unwrap(), cartridge);
    }
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    {
        let source = entry("wrapped.zip");
        let output = temp.path().join("cartridge.gb");
        let RaPreparation::Prepared { copy } = library
            .prepare_ra_copy(&source.id, 4, 99, &output)
            .await
            .unwrap()
        else {
            panic!("Expected an exact Game Boy copy from a standard archive");
        };
        assert_ne!(alternate_suffix.len(), copy.output_bytes);
        let archive_path = games.join("wrapped.zip");
        let modified = fs::metadata(&archive_path).unwrap().modified().unwrap();
        let mut changed = alternate_suffix.clone();
        *changed.last_mut().unwrap() ^= 1;
        fs::write(&archive_path, changed).unwrap();
        fs::File::options()
            .write(true)
            .open(&archive_path)
            .unwrap()
            .set_modified(modified)
            .unwrap();

        let mut guard = library.pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
        assert!(matches!(
            Library::observe_current_retroarch_play(&mut guard, &copy, false).await,
            Err(crate::Error::LibraryChanged)
        ));
        fs::write(&archive_path, &alternate_suffix).unwrap();
        let restored = Library::observe_current_retroarch_play(&mut guard, &copy, false)
            .await
            .unwrap();
        restored.recheck_for_launch().unwrap();
        drop(restored);
        guard.rollback().await.unwrap();
        assert_eq!(fs::read(output).unwrap(), cartridge);
    }
    assert_eq!(fs::read(games.join("wrapped.gb")).unwrap(), archive);
    assert_eq!(
        fs::read(games.join("wrapped.zip")).unwrap(),
        alternate_suffix
    );
}

#[tokio::test]
async fn reviewed_game_boy_color_copy_reopens_as_its_own_library_entry() {
    use crate::{RaPreparation, RaPreparedCopyOpen, RaPreparedCopyOpenRequest};
    use sha2::{Digest, Sha256};

    let temp = tempfile::tempdir().unwrap();
    let games = library_folder(&temp);
    let mut color = gb();
    color[0x143] = 0xc0;
    let archive = zip(&[("nested/color.GB", &color)]);
    let sources = [
        ("color.gbc", color.as_slice()),
        ("color.zip", archive.as_slice()),
    ];
    for (name, bytes) in sources {
        fs::write(games.join(name), bytes).unwrap();
    }
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    fs::write(games.join("wrapped.gbc"), &archive).unwrap();
    let library = Library::open(temp.path().join("library.sqlite3"))
        .await
        .unwrap();
    library.scan(&games).await.unwrap();
    let snapshot = library.snapshot().await.unwrap();
    let expected_hash = hash(CartridgeSystem::GameBoyColor, &color);
    let capture = temp.path().join("capture.json");
    let listing = serde_json::json!({
        "formatVersion": 1, "systemId": 6, "pageGameId": 99,
        "sourceUrl": "https://retroachievements.org/game/99/hashes",
        "title": "Synthetic color cartridge", "capturedAt": "2026-01-01T00:00:00Z",
        "listedHashCount": 1, "hashes": [{"md5": expected_hash, "labels": []}],
    })
    .to_string();
    fs::write(&capture, &listing).unwrap();
    library.import_ra_capture(&capture).await.unwrap();
    let capture_sha = hex::encode(Sha256::digest(listing.as_bytes()));

    let expected = hex::encode(Sha256::digest(&color));
    for (name, source_bytes) in sources {
        let entry = snapshot
            .entries
            .iter()
            .find(|entry| entry.file_name == name)
            .unwrap();
        let output = games.join(format!("prepared-{name}.gbc"));
        let RaPreparation::Prepared { copy } = library
            .prepare_reviewed_game_boy_color_copy(
                &entry.id,
                entry.sha256.clone(),
                99,
                capture_sha.clone(),
                &output,
            )
            .await
            .unwrap()
        else {
            panic!("Expected a verified Game Boy Color copy from {name}");
        };
        assert_eq!(copy.system_id, 6);
        assert_eq!(copy.output_sha256, expected);
        assert_ne!(copy.output, games.join(name));
        assert_eq!(fs::read(&output).unwrap(), color);
        let open = library
            .open_prepared_ra_copy(RaPreparedCopyOpenRequest {
                source_copy_id: entry.id.clone(),
                source_sha256: entry.sha256.clone(),
                output,
                output_sha256: copy.output_sha256,
                output_bytes: u32::try_from(copy.output_bytes).unwrap(),
                ra_hash: copy.ra_hash,
                system_id: copy.system_id,
                page_game_id: 99,
                listing_capture_sha256: capture_sha.clone(),
            })
            .await
            .unwrap();
        let RaPreparedCopyOpen::Opened { entry: reopened } = open else {
            panic!("Expected the exact verified prepared copy to open");
        };
        assert_ne!(reopened.id, entry.id);
        assert_eq!(reopened.sha256, expected);
        assert_eq!(fs::read(games.join(name)).unwrap(), source_bytes);
    }

    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    {
        let raw = snapshot
            .entries
            .iter()
            .find(|entry| entry.file_name == "color.gbc")
            .unwrap();
        let launch_path = temp.path().join("cartridge.gbc");
        for name in ["color.zip", "wrapped.gbc"] {
            let wrapped = snapshot
                .entries
                .iter()
                .find(|entry| entry.file_name == name)
                .unwrap();
            assert!(matches!(
                library
                    .prepare_raw_retroarch_play(&wrapped.id, 6, 99, None, &launch_path)
                    .await
                    .unwrap(),
                RaPreparation::CopyRejected {
                    reason: RaHashStatus::UnsupportedFormat
                }
            ));
            assert!(!launch_path.exists());
        }

        let stale_capture = "0".repeat(64);
        assert!(matches!(
            library
                .prepare_raw_retroarch_play(&raw.id, 6, 99, Some(&stale_capture), &launch_path)
                .await
                .unwrap(),
            RaPreparation::ListingUnverified { .. }
        ));
        assert!(!launch_path.exists());

        let RaPreparation::Prepared { copy } = library
            .prepare_raw_retroarch_play(&raw.id, 6, 99, Some(&capture_sha), &launch_path)
            .await
            .unwrap()
        else {
            panic!("Expected to prepare the raw cartridge for play");
        };
        assert_eq!(copy.system_id, 6);
        assert_eq!(copy.source_sha256, copy.output_sha256);
        assert_eq!(fs::read(&launch_path).unwrap(), color);
        let mut guard = library.pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
        Library::observe_current_retroarch_play(&mut guard, &copy, true)
            .await
            .unwrap();
        guard.rollback().await.unwrap();

        let original = games.join(&raw.file_name);
        let mut changed = color.clone();
        changed[0] ^= 1;
        fs::write(&original, changed).unwrap();
        let mut guard = library.pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
        assert!(matches!(
            Library::observe_current_retroarch_play(&mut guard, &copy, true).await,
            Err(crate::Error::LibraryChanged)
        ));
        guard.rollback().await.unwrap();
        fs::write(&original, &color).unwrap();

        let refreshed = listing.replace("2026-01-01T00:00:00Z", "2026-01-02T00:00:00Z");
        fs::write(&capture, refreshed).unwrap();
        library.import_ra_capture(&capture).await.unwrap();
        let mut guard = library.pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
        assert!(matches!(
            Library::observe_current_retroarch_play(&mut guard, &copy, true).await,
            Err(crate::Error::LibraryChanged)
        ));
    }
}

fn nintendo_ds_images() -> (Vec<u8>, Vec<u8>) {
    let mut nds = vec![0; 0x20b];
    for (offset, value) in [
        (0x20, 0x200_u32),
        (0x2c, 4),
        (0x30, 0x204),
        (0x3c, 4),
        (0x68, 0x208),
    ] {
        nds[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    nds[0x200..].copy_from_slice(b"ARM9ARM7ICO");
    let mut dsi = nds.clone();
    dsi.resize(0x214, 0);
    dsi[0x12] = 2;
    for (offset, value) in [(0x1c0, 0x20c_u32), (0x1cc, 4), (0x1d0, 0x210), (0x1dc, 4)] {
        dsi[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    dsi[0x20c..].copy_from_slice(b"TWL9TWL7");
    (nds, dsi)
}

#[tokio::test]
async fn saves_and_reopens_desktop_nintendo_ds_and_dsi_without_changing_originals() {
    use crate::{RaPreparation, RaPreparedCopyOpen, RaPreparedCopyOpenRequest};
    use sha2::{Digest, Sha256};

    let temp = tempfile::tempdir().unwrap();
    let games = library_folder(&temp);
    let (_, dual) = nintendo_ds_images();
    let source = games.join("Dual.NDS");
    let ids = games.join("Dual.IDS");
    let wrapped = games.join("Wrapped.NDS");
    let save = games.join("Dual.srm");
    fs::write(&source, &dual).unwrap();
    fs::write(&ids, &dual).unwrap();
    fs::write(&wrapped, zip(&[("Dual.nds", &dual)])).unwrap();
    fs::write(&save, b"adjacent save").unwrap();

    let library = Library::open(temp.path().join("library.sqlite3"))
        .await
        .unwrap();
    library.scan(&games).await.unwrap();
    let entries = library.snapshot().await.unwrap().entries;
    let entry = |name| entries.iter().find(|file| file.file_name == name).unwrap();
    let raw = entry("Dual.NDS");
    let capture = temp.path().join("capture.json");
    for (system, cartridge, dsi, extension, page) in [
        (18, CartridgeSystem::NintendoDs, false, "nds", 170),
        (78, CartridgeSystem::NintendoDsi, true, "dsi", 171),
    ] {
        let identity_hash = hash(cartridge, &dual);
        let capture_bytes = serde_json::json!({
            "formatVersion": 1, "systemId": system, "pageGameId": page,
            "sourceUrl": format!("https://retroachievements.org/game/{page}/hashes"),
            "title": "Synthetic dual-mode cartridge", "capturedAt": "2026-01-01T00:00:00Z",
            "listedHashCount": 1, "hashes": [{"md5": identity_hash, "labels": []}],
        })
        .to_string();
        fs::write(&capture, &capture_bytes).unwrap();
        library.import_ra_capture(&capture).await.unwrap();
        let capture_sha = hex::encode(Sha256::digest(capture_bytes));
        let output = games.join(format!("Separate.{extension}"));

        let disguised = entry("Wrapped.NDS");
        assert!(matches!(
            library
                .prepare_reviewed_nintendo_ds_copy(
                    dsi,
                    &disguised.id,
                    disguised.sha256.clone(),
                    page,
                    capture_sha.clone(),
                    &output
                )
                .await
                .unwrap(),
            RaPreparation::CopyRejected {
                reason: RaHashStatus::UnsupportedFormat
            }
        ));
        assert!(!output.exists());
        if dsi {
            assert!(matches!(
                library
                    .prepare_reviewed_nintendo_ds_copy(
                        true,
                        &entry("Dual.IDS").id,
                        raw.sha256.clone(),
                        page,
                        capture_sha.clone(),
                        &games.join("Wrong.nds")
                    )
                    .await
                    .unwrap(),
                RaPreparation::InvalidOutputExtension { expected: "dsi" }
            ));
        }

        let RaPreparation::Prepared { copy } = library
            .prepare_reviewed_nintendo_ds_copy(
                dsi,
                &raw.id,
                raw.sha256.clone(),
                page,
                capture_sha.clone(),
                &output,
            )
            .await
            .unwrap()
        else {
            panic!("Expected a separate raw output");
        };
        assert_eq!(copy.system_id, system);
        assert_eq!(copy.source_sha256, copy.output_sha256);
        assert_eq!(fs::read(&output).unwrap(), dual);
        let request = || RaPreparedCopyOpenRequest {
            source_copy_id: raw.id.clone(),
            source_sha256: raw.sha256.clone(),
            output: output.clone(),
            output_sha256: copy.output_sha256.clone(),
            output_bytes: u32::try_from(copy.output_bytes).unwrap(),
            ra_hash: copy.ra_hash.clone(),
            system_id: system,
            page_game_id: page,
            listing_capture_sha256: capture_sha.clone(),
        };
        assert!(matches!(
            library.open_prepared_ra_copy(request()).await.unwrap(),
            RaPreparedCopyOpen::OutputChanged
        ));
        let mut changed = dual.clone();
        changed[0x180] ^= 1;
        fs::write(&source, changed).unwrap();
        assert!(matches!(
            library
                .open_desktop_prepared_ra_copy(request())
                .await
                .unwrap(),
            RaPreparedCopyOpen::SourceChanged
        ));
        fs::write(&source, &dual).unwrap();
        let RaPreparedCopyOpen::Opened { entry: opened } = library
            .open_desktop_prepared_ra_copy(request())
            .await
            .unwrap()
        else {
            panic!("Expected to open a physically independent verified copy");
        };
        assert_ne!(opened.id, raw.id);
        assert_eq!(opened.sha256, raw.sha256);
        assert_eq!(
            library
                .ra_identity(&opened.id, system)
                .await
                .unwrap()
                .observation
                .unwrap()
                .ra_hash,
            copy.ra_hash
        );
    }
    assert_eq!(fs::read(source).unwrap(), dual);
    assert_eq!(fs::read(save).unwrap(), b"adjacent save");
}

#[tokio::test]
async fn dedicated_desktop_checks_refuse_wrong_suffix_and_archives() {
    let temp = tempfile::tempdir().unwrap();
    let games = temp.path().join("games");
    fs::create_dir(&games).unwrap();
    let mut pce = vec![0x5a; 512];
    pce.extend(std::iter::repeat_n(0x37, 8192));
    let mut duck = vec![0; 10_923];
    duck[..3].copy_from_slice(&[0xc3, 0, 1]);
    duck[0x100] = 0xc9;
    duck[10_922] = 0x57;
    let mut neo = vec![0; 4096];
    neo[..4].copy_from_slice(b"NEO\x01");
    neo[4..8].copy_from_slice(&16_u32.to_le_bytes());
    neo[24..28].copy_from_slice(&16_u32.to_le_bytes());
    neo.extend_from_slice(b"Neo Geo program, tiles and sound");
    let mut coleco = vec![0; 107];
    coleco[..2].copy_from_slice(&[0x55, 0xaa]);
    coleco[10..12].copy_from_slice(&0x8024_u16.to_le_bytes());
    coleco[0x24] = 0xc9;
    coleco[106] = 0x37;
    let vectrex =
        b"g GCE 2026\x80\xfd\x0d\xf8\x50\x20\xd0FIRST\x80\xfa\x30\xd8\xc1SECOND\x80\0\x12\x39";
    let mut channel_f = vec![0; 2305];
    channel_f[..3].copy_from_slice(&[0x55, 0x2b, 0x1a]);
    channel_f[2304] = 0xcf;
    let mut supervision = vec![0; 32 * 1024];
    supervision[..2].copy_from_slice(&[0xea, 0x37]);
    supervision[32764..32766].copy_from_slice(&0x8000_u16.to_le_bytes());
    let d88_header = 0x2b0;
    let d88_size = (d88_header + 16 + 128) as u32;
    let mut d88 = vec![0; d88_size as usize];
    d88[0x1c..0x20].copy_from_slice(&d88_size.to_le_bytes());
    d88[0x20..0x24].copy_from_slice(&0x2b0_u32.to_le_bytes());
    d88[d88_header + 2] = 1;
    d88[d88_header + 4] = 1;
    d88[d88_header + 14] = 128;
    let cases = [
        ("Orbit.PCE", "Orbit.bin", "Wrapped.PCE", 8, pce),
        ("Garden.DUCK", "Garden.bin", "Wrapped.DUCK", 69, duck),
        ("Trail.NEO", "Trail.bin", "Wrapped.NEO", 27, neo),
        (
            "Harbor.COL",
            "Harbor.rom",
            "Wrapped.COL",
            44,
            coleco.clone(),
        ),
        ("Garden.CV", "Coleco.bin", "Wrapped.CV", 44, coleco),
        (
            "Orbits.VEC",
            "Orbits.bin",
            "Wrapped.VEC",
            46,
            vectrex.to_vec(),
        ),
        ("Flight.CHF", "Flight.bin", "Wrapped.CHF", 57, channel_f),
        ("Forest.SV", "Forest.bin", "Wrapped.SV", 63, supervision),
        ("Volumes.D88", "Volumes.bin", "Wrapped.D88", 47, d88),
    ];
    let library = Library::open(temp.path().join("library.sqlite3"))
        .await
        .unwrap();
    for (raw, wrong, wrapped, _, image) in &cases {
        fs::write(games.join(raw), image).unwrap();
        fs::write(games.join(wrong), image).unwrap();
        fs::write(games.join(wrapped), zip(&[(raw, image)])).unwrap();
    }
    library.scan(&games).await.unwrap();
    let entries = library.snapshot().await.unwrap().entries;
    let entry = |name| {
        entries
            .iter()
            .find(|entry| entry.file_name == name)
            .unwrap()
    };
    for (raw, wrong, wrapped, system, image) in cases {
        let identified = library
            .identify_desktop_ra_copy(&entry(raw).id, system)
            .await
            .unwrap();
        let observation = identified.identity.unwrap().observation.unwrap();
        assert_eq!(observation.file_sha256, entry(raw).sha256);
        for name in [wrong, wrapped] {
            let refusal = library
                .identify_desktop_ra_copy(&entry(name).id, system)
                .await
                .unwrap();
            assert!(matches!(
                refusal.probe.result,
                RaHashStatus::UnsupportedFormat
            ));
            assert!(refusal.identity.is_none());
        }
        for explicit in [wrong, wrapped] {
            let verified = library
                .identify_ra_copy(&entry(explicit).id, system)
                .await
                .unwrap();
            assert_eq!(
                verified.identity.unwrap().observation.unwrap().ra_hash,
                observation.ra_hash
            );
        }
        assert_eq!(fs::read(games.join(raw)).unwrap(), image);
    }
}

#[tokio::test]
async fn reviewed_hucard_requires_the_original_full_file_fingerprint() {
    use crate::{RaPreparation, RaPreparedCopyOpen, RaPreparedCopyOpenRequest};
    use sha2::{Digest, Sha256};

    let temp = tempfile::tempdir().unwrap();
    let games = temp.path().join("games");
    fs::create_dir(&games).unwrap();
    let original = games.join("Orbit.PCE");
    let output = games.join("Verified.pce");
    let mut image = vec![0x5a; 512];
    image.extend(std::iter::repeat_n(0x37, 8192));
    fs::write(&original, &image).unwrap();
    let library = Library::open(temp.path().join("library.sqlite3"))
        .await
        .unwrap();
    library.scan(&games).await.unwrap();
    let source = library.snapshot().await.unwrap().entries.remove(0);
    let ra_hash = hash(CartridgeSystem::PcEngine, &image);
    let capture = temp.path().join("capture.json");
    let listing = serde_json::json!({
        "formatVersion": 1, "systemId": 8, "pageGameId": 99,
        "sourceUrl": "https://retroachievements.org/game/99/hashes",
        "title": "Synthetic HuCard", "capturedAt": "2026-01-01T00:00:00Z",
        "listedHashCount": 1, "hashes": [{"md5": ra_hash, "labels": []}],
    })
    .to_string();
    fs::write(&capture, &listing).unwrap();
    library.import_ra_capture(&capture).await.unwrap();
    let capture_sha256 = hex::encode(Sha256::digest(listing.as_bytes()));
    let RaPreparation::Prepared { copy } = library
        .prepare_reviewed_dedicated_desktop_copy(
            "pce",
            &source.id,
            source.sha256.clone(),
            99,
            capture_sha256.clone(),
            &output,
        )
        .await
        .unwrap()
    else {
        panic!("Expected a separate verified HuCard image");
    };
    assert_eq!(fs::read(&output).unwrap(), image);
    let request = || RaPreparedCopyOpenRequest {
        source_copy_id: source.id.clone(),
        source_sha256: source.sha256.clone(),
        output: copy.output.clone(),
        output_sha256: copy.output_sha256.clone(),
        output_bytes: u32::try_from(copy.output_bytes).unwrap(),
        ra_hash: ra_hash.clone(),
        system_id: 8,
        page_game_id: 99,
        listing_capture_sha256: capture_sha256.clone(),
    };
    assert!(matches!(
        library.open_prepared_ra_copy(request()).await.unwrap(),
        RaPreparedCopyOpen::OutputChanged
    ));
    image[0] ^= 1;
    assert_eq!(hash(CartridgeSystem::PcEngine, &image), ra_hash);
    fs::write(&original, &image).unwrap();
    assert!(matches!(
        library
            .open_desktop_prepared_ra_copy(request())
            .await
            .unwrap(),
        RaPreparedCopyOpen::SourceChanged
    ));
    image[0] ^= 1;
    fs::write(original, &image).unwrap();
    let RaPreparedCopyOpen::Opened { entry } = library
        .open_desktop_prepared_ra_copy(request())
        .await
        .unwrap()
    else {
        panic!("Expected to open the independent copy with the current listing");
    };
    assert_ne!(entry.id, source.id);
    assert_eq!(entry.sha256, source.sha256);
}

#[tokio::test]
async fn reviewed_mega_duck_rejects_a_generic_bin_even_with_a_matching_listing() {
    use crate::{RaPreparation, RaPreparedCopyOpen, RaPreparedCopyOpenRequest};
    use sha2::{Digest, Sha256};

    let temp = tempfile::tempdir().unwrap();
    let games = temp.path().join("games");
    fs::create_dir(&games).unwrap();
    let mut image = vec![0; 10_923];
    image[..3].copy_from_slice(&[0xc3, 0, 1]);
    let raw = games.join("Garden.DUCK");
    let generic = games.join("Garden.bin");
    fs::write(&raw, &image).unwrap();
    fs::write(&generic, &image).unwrap();
    let library = Library::open(temp.path().join("library.sqlite3"))
        .await
        .unwrap();
    library.scan(&games).await.unwrap();
    let entries = library.snapshot().await.unwrap().entries;
    let source = |file_name: &str| {
        entries
            .iter()
            .find(|row| row.file_name == file_name)
            .unwrap()
    };
    let generic = source("Garden.bin");
    let raw = source("Garden.DUCK");
    let ra_hash = hash(CartridgeSystem::MegaDuck, &image);
    let capture = temp.path().join("capture.json");
    let listing = serde_json::json!({
        "formatVersion": 1, "systemId": 69, "pageGameId": 99,
        "sourceUrl": "https://retroachievements.org/game/99/hashes",
        "title": "Synthetic Mega Duck cartridge", "capturedAt": "2026-01-01T00:00:00Z",
        "listedHashCount": 1, "hashes": [{"md5": ra_hash, "labels": []}],
    })
    .to_string();
    fs::write(&capture, &listing).unwrap();
    library.import_ra_capture(&capture).await.unwrap();
    let capture_sha256 = hex::encode(Sha256::digest(listing.as_bytes()));
    let output = games.join("Verified.duck");
    assert!(matches!(
        library
            .prepare_reviewed_dedicated_desktop_copy(
                "duck",
                &generic.id,
                generic.sha256.clone(),
                99,
                capture_sha256.clone(),
                &output,
            )
            .await
            .unwrap(),
        RaPreparation::CopyRejected {
            reason: RaHashStatus::UnsupportedFormat
        }
    ));
    assert!(!output.exists());
    let RaPreparation::Prepared { copy } = library
        .prepare_reviewed_dedicated_desktop_copy(
            "duck",
            &raw.id,
            raw.sha256.clone(),
            99,
            capture_sha256.clone(),
            &output,
        )
        .await
        .unwrap()
    else {
        panic!("Expected the dedicated .DUCK source to be accepted");
    };
    assert!(matches!(
        library
            .open_desktop_prepared_ra_copy(RaPreparedCopyOpenRequest {
                source_copy_id: generic.id.clone(),
                source_sha256: generic.sha256.clone(),
                output: copy.output,
                output_sha256: copy.output_sha256,
                output_bytes: u32::try_from(copy.output_bytes).unwrap(),
                ra_hash,
                system_id: 69,
                page_game_id: 99,
                listing_capture_sha256: capture_sha256,
            })
            .await
            .unwrap(),
        RaPreparedCopyOpen::SourceChanged
    ));
    let generic_output = games.join("From RADen.duck");
    assert!(matches!(
        library
            .prepare_ra_copy(&generic.id, 69, 99, &generic_output)
            .await
            .unwrap(),
        RaPreparation::Prepared { .. }
    ));
    assert_eq!(fs::read(generic_output).unwrap(), image);
}

const APPLE2_CATALOG_START: usize = 17 * 16 * 256;

fn apple2_prodos_disk() -> Vec<u8> {
    let mut disk = vec![0; 280 * 512];
    let root = 2 * 512;
    let header = root + 4;
    disk[root + 2..root + 4].copy_from_slice(&[9, 0]);
    disk[header..header + 7].copy_from_slice(b"\xf6PRODOS");
    disk[header + 0x1f..header + 0x27].copy_from_slice(&[39, 13, 0, 0, 6, 0, 24, 1]);
    disk[9 * 512..9 * 512 + 2].copy_from_slice(&[2, 0]);
    *disk.last_mut().unwrap() = 0x31;
    disk
}

#[tokio::test]
async fn reviewed_game_boy_advance_copy_reopens_as_its_own_library_entry() {
    use crate::{RaPreparation, RaPreparedCopyOpen, RaPreparedCopyOpenRequest};
    use sha2::{Digest, Sha256};

    let temp = tempfile::tempdir().unwrap();
    let games = library_folder(&temp);
    let mut cartridge = vec![0; 256];
    cartridge[0xb2] = 0x96;
    cartridge[255] = 0x3a;
    let source = games.join("advance.gba");
    fs::write(&source, &cartridge).unwrap();
    let library = Library::open(temp.path().join("library.sqlite3"))
        .await
        .unwrap();
    library.scan(&games).await.unwrap();
    let snapshot = library.snapshot().await.unwrap();
    let entry = &snapshot.entries[0];
    let expected_hash = hash(CartridgeSystem::GameBoyAdvance, &cartridge);
    let capture = temp.path().join("capture.json");
    let listing = serde_json::json!({
        "formatVersion": 1, "systemId": 5, "pageGameId": 99,
        "sourceUrl": "https://retroachievements.org/game/99/hashes",
        "title": "Synthetic Game Boy Advance cartridge", "capturedAt": "2026-01-01T00:00:00Z",
        "listedHashCount": 1, "hashes": [{"md5": expected_hash, "labels": []}],
    })
    .to_string();
    fs::write(&capture, &listing).unwrap();
    library.import_ra_capture(&capture).await.unwrap();
    let capture_sha = hex::encode(Sha256::digest(listing.as_bytes()));

    let output = games.join("prepared.gba");
    let RaPreparation::Prepared { copy } = library
        .prepare_reviewed_game_boy_advance_copy(
            &entry.id,
            entry.sha256.clone(),
            99,
            capture_sha.clone(),
            &output,
        )
        .await
        .unwrap()
    else {
        panic!("Expected a verified raw Game Boy Advance copy");
    };
    assert_eq!(copy.system_id, 5);
    assert_eq!(copy.output_sha256, entry.sha256);
    assert_ne!(copy.output, source);
    assert_eq!(fs::read(&output).unwrap(), cartridge);
    let changed_output = {
        let mut changed = cartridge.clone();
        changed[255] ^= 1;
        changed
    };
    let request = || RaPreparedCopyOpenRequest {
        source_copy_id: entry.id.clone(),
        source_sha256: entry.sha256.clone(),
        output: output.clone(),
        output_sha256: copy.output_sha256.clone(),
        output_bytes: u32::try_from(copy.output_bytes).unwrap(),
        ra_hash: copy.ra_hash.clone(),
        system_id: copy.system_id,
        page_game_id: 99,
        listing_capture_sha256: capture_sha.clone(),
    };
    fs::write(&output, changed_output).unwrap();
    assert!(matches!(
        library.open_prepared_ra_copy(request()).await.unwrap(),
        RaPreparedCopyOpen::OutputChanged
    ));
    fs::write(&output, &cartridge).unwrap();
    let open = library.open_prepared_ra_copy(request()).await.unwrap();
    let RaPreparedCopyOpen::Opened { entry: reopened } = open else {
        panic!("Expected the exact verified prepared copy to open");
    };
    assert_ne!(reopened.id, entry.id);
    assert_eq!(reopened.sha256, entry.sha256);
    assert_eq!(fs::read(source).unwrap(), cartridge);
}

#[tokio::test]
async fn reviewed_game_boy_advance_zip_prepares_only_one_verified_cartridge() {
    use crate::{RaPreparation, RaPreparedCopyOpen, RaPreparedCopyOpenRequest};
    use sha2::{Digest, Sha256};

    let temp = tempfile::tempdir().unwrap();
    let games = library_folder(&temp);
    let mut cartridge = vec![0; 256];
    cartridge[0xb2] = 0x96;
    cartridge[255] = 0x3a;
    let mut changed_cartridge = cartridge.clone();
    changed_cartridge[255] ^= 1;
    let wrap = |bytes: &[u8]| {
        zip_with_method(
            &[("nested/one.GBA", bytes), ("readme.txt", b"fixture")],
            CompressionMethod::Stored,
        )
    };
    let archive = wrap(&cartridge);
    let source = games.join("advance.zip");
    fs::write(&source, &archive).unwrap();
    fs::write(games.join("wrong.zip"), gzip(&cartridge)).unwrap();
    fs::write(games.join("disguised.gba"), &archive).unwrap();
    fs::write(
        games.join("ambiguous.zip"),
        zip(&[("one.gba", &cartridge), ("two.gba", &changed_cartridge)]),
    )
    .unwrap();
    let mut malformed = cartridge.clone();
    malformed[0xb2] = 0;
    fs::write(games.join("malformed.zip"), wrap(&malformed)).unwrap();

    let library = Library::open(temp.path().join("library.sqlite3"))
        .await
        .unwrap();
    library.scan(&games).await.unwrap();
    let snapshot = library.snapshot().await.unwrap();
    let expected_hash = hash(CartridgeSystem::GameBoyAdvance, &cartridge);
    let capture = temp.path().join("capture.json");
    let listing = serde_json::json!({
        "formatVersion": 1, "systemId": 5, "pageGameId": 99,
        "sourceUrl": "https://retroachievements.org/game/99/hashes",
        "title": "Synthetic Game Boy Advance ZIP cartridge", "capturedAt": "2026-01-01T00:00:00Z",
        "listedHashCount": 1, "hashes": [{"md5": expected_hash, "labels": []}],
    })
    .to_string();
    fs::write(&capture, &listing).unwrap();
    library.import_ra_capture(&capture).await.unwrap();
    let capture_sha = hex::encode(Sha256::digest(listing.as_bytes()));
    let output = games.join("prepared.gba");
    let entry_named = |name: &str| {
        snapshot
            .entries
            .iter()
            .find(|entry| entry.file_name == name)
            .unwrap()
    };
    let prepare = async |name: &str| {
        let entry = entry_named(name);
        library
            .prepare_reviewed_game_boy_advance_copy(
                &entry.id,
                entry.sha256.clone(),
                99,
                capture_sha.clone(),
                &output,
            )
            .await
            .unwrap()
    };
    for (name, expected) in [
        ("wrong.zip", RaHashStatus::UnsupportedFormat),
        ("disguised.gba", RaHashStatus::UnsupportedFormat),
        (
            "ambiguous.zip",
            RaHashStatus::ArchiveRejected {
                reason: ArchiveReadError::AmbiguousMembers,
            },
        ),
        ("malformed.zip", RaHashStatus::UnsupportedFormat),
    ] {
        let RaPreparation::CopyRejected { reason } = prepare(name).await else {
            panic!("Expected to refuse {name}");
        };
        assert_eq!(
            serde_json::to_value(reason).unwrap(),
            serde_json::to_value(expected).unwrap(),
            "{name}"
        );
        assert!(!output.exists());
    }
    let changed = wrap(&changed_cartridge);
    assert_eq!(changed.len(), archive.len());
    fs::write(&source, changed).unwrap();
    assert!(matches!(
        prepare("advance.zip").await,
        RaPreparation::CopyRejected {
            reason: RaHashStatus::CopyChanged
        }
    ));
    assert!(!output.exists());
    fs::write(&source, &archive).unwrap();

    let RaPreparation::Prepared { copy } = prepare("advance.zip").await else {
        panic!("Expected to prepare the single verified GBA cartridge");
    };
    let entry = entry_named("advance.zip");
    assert_eq!(copy.ra_hash, expected_hash);
    assert_ne!(copy.output_sha256, entry.sha256);
    assert_eq!(fs::read(&output).unwrap(), cartridge);
    let open = library
        .open_prepared_ra_copy(RaPreparedCopyOpenRequest {
            source_copy_id: entry.id.clone(),
            source_sha256: entry.sha256.clone(),
            output,
            output_sha256: copy.output_sha256.clone(),
            output_bytes: u32::try_from(copy.output_bytes).unwrap(),
            ra_hash: copy.ra_hash,
            system_id: copy.system_id,
            page_game_id: 99,
            listing_capture_sha256: capture_sha,
        })
        .await
        .unwrap();
    let RaPreparedCopyOpen::Opened { entry: reopened } = open else {
        panic!("Expected the verified ZIP output to reopen");
    };
    assert_ne!(reopened.id, entry.id);
    assert_eq!(reopened.sha256, copy.output_sha256);
    assert_eq!(fs::read(source).unwrap(), archive);
}

#[test]
fn apple2_prodos_wrappers_keep_the_original_sector_order() {
    use crate::store::ra_identity::decode_verified_cartridge;

    let disk = apple2_prodos_disk();
    for wrapped in [
        disk.clone(),
        zip(&[("nested/game.PO", &disk)]),
        seven_zip(&[("game.po", &disk)], EncoderMethod::LZMA2, false),
        gzip(&disk),
    ] {
        let (decoded, hash) = decode_verified_cartridge(
            CartridgeSystem::Apple2,
            wrapped,
            ArchiveReadLimits::default(),
            false,
        )
        .unwrap();
        assert_eq!(hash, "25912f470317f265efe951eb538cfcd6");
        assert_eq!(decoded, disk);
        assert_eq!(CartridgeSystem::Apple2.prepared_extension(&decoded), "po");
    }

    let mut malformed = disk.clone();
    malformed[9 * 512 + 2] = 2;
    assert!(matches!(
        CartridgeSystem::Apple2.hash(&malformed),
        Err(rabbitden_rcheevos::CartridgeHashError::MalformedImage)
    ));
    let mut free_directory = disk.clone();
    free_directory[6 * 512 + 1] = 0x40;
    assert!(matches!(
        CartridgeSystem::Apple2.hash(&free_directory),
        Err(rabbitden_rcheevos::CartridgeHashError::MalformedImage)
    ));
    let mut hybrid = disk;
    let dos = apple2_dos_disk();
    let catalog = APPLE2_CATALOG_START..APPLE2_CATALOG_START + 16 * 256;
    hybrid[catalog.clone()].copy_from_slice(&dos[catalog]);
    assert!(matches!(
        CartridgeSystem::Apple2.hash(&hybrid),
        Err(rabbitden_rcheevos::CartridgeHashError::UnsupportedFormat)
    ));
    let mut dos_with_marker = dos;
    dos_with_marker[2 * 512 + 4] = 0xf0;
    assert_eq!(
        CartridgeSystem::Apple2.prepared_extension(&dos_with_marker),
        "dsk"
    );
    assert!(CartridgeSystem::Apple2.hash(&dos_with_marker).is_ok());
}

fn apple2_dos_disk() -> Vec<u8> {
    let mut disk = vec![0; 35 * 16 * 256];
    disk[APPLE2_CATALOG_START + 1..APPLE2_CATALOG_START + 4].copy_from_slice(&[17, 15, 3]);
    disk[APPLE2_CATALOG_START + 0x27] = 122;
    disk[APPLE2_CATALOG_START + 0x34..APPLE2_CATALOG_START + 0x38].copy_from_slice(&[35, 16, 0, 1]);
    for sector in 2_u8..16 {
        let start = APPLE2_CATALOG_START + usize::from(sector) * 256;
        disk[start + 1..start + 3].copy_from_slice(&[17, sector - 1]);
    }
    *disk.last_mut().unwrap() = 0xa5;
    disk
}

fn apple2_two_img(disk: &[u8], format: u32) -> Vec<u8> {
    let mut image = vec![0; 64];
    image[..12].copy_from_slice(b"2IMGTEST\x40\x00\x01\x00");
    image[0x0c..0x10].copy_from_slice(&format.to_le_bytes());
    image[0x10..0x14].copy_from_slice(&0x8000_017au32.to_le_bytes());
    let block_count = if format == 1 { disk.len() / 512 } else { 280 };
    image[0x14..0x18].copy_from_slice(&(block_count as u32).to_le_bytes());
    image[0x18..0x1c].copy_from_slice(&64u32.to_le_bytes());
    image[0x1c..0x20].copy_from_slice(&(disk.len() as u32).to_le_bytes());
    let comment = 64 + disk.len() as u32;
    image[0x20..0x24].copy_from_slice(&comment.to_le_bytes());
    image[0x24..0x28].copy_from_slice(&4u32.to_le_bytes());
    image[0x28..0x2c].copy_from_slice(&(comment + 4).to_le_bytes());
    image[0x2c..0x30].copy_from_slice(&2u32.to_le_bytes());
    image.extend(disk);
    image.extend(b"note\x00\xff");
    image
}

#[tokio::test]
async fn desktop_apple2_check_requires_the_representation_for_new_suffixes() {
    use crate::store::ra_identity::APPLE_II_SYSTEM_ID;

    let temp = tempfile::tempdir().unwrap();
    let games = library_folder(&temp);
    let prodos = apple2_prodos_disk();
    let disk_container = apple2_two_img(&prodos, 1);
    let dos = apple2_dos_disk();
    let renamed_zip = zip(&[("Original.PO", &prodos)]);
    let cases = [
        (
            "ProDOS.PO",
            &prodos,
            Some("25912f470317f265efe951eb538cfcd6"),
        ),
        (
            "Disk.2MG",
            &disk_container,
            Some("722ef64d6615128d04bff452a88e9924"),
        ),
        (
            "Alias.2IMG",
            &disk_container,
            Some("722ef64d6615128d04bff452a88e9924"),
        ),
        ("Container.PO", &disk_container, None),
        ("Sector.2MG", &prodos, None),
        ("DOS.PO", &dos, None),
        ("Archive.PO", &renamed_zip, None),
    ];
    for (name, bytes, _) in &cases {
        fs::write(games.join(name), bytes).unwrap();
    }
    let library = Library::open(temp.path().join("workspace/library.sqlite3"))
        .await
        .unwrap();
    library.scan(&games).await.unwrap();
    let entries = library.snapshot().await.unwrap().entries;
    for (name, _, expected) in cases {
        let entry = entries
            .iter()
            .find(|entry| entry.file_name == name)
            .unwrap();
        let check = library
            .identify_desktop_ra_copy(&entry.id, APPLE_II_SYSTEM_ID)
            .await
            .unwrap();
        match expected {
            Some(hash) => assert!(matches!(
                check.probe.result,
                RaHashStatus::Computed { ra_hash, .. } if ra_hash == hash
            )),
            None => {
                assert!(matches!(
                    check.probe.result,
                    RaHashStatus::UnsupportedFormat
                ));
                assert!(check.identity.is_none());
            }
        }
    }
}

#[tokio::test]
async fn reviewed_apple2_prodos_and_container_copies_reopen_with_exact_bytes() {
    use crate::{
        RaPreparation, RaPreparedCopyOpen, RaPreparedCopyOpenRequest,
        store::ra_identity::APPLE_II_SYSTEM_ID,
    };

    let temp = tempfile::tempdir().unwrap();
    let games = library_folder(&temp);
    let prodos = apple2_prodos_disk();
    let container = apple2_two_img(&prodos, 1);
    let mislabeled = games.join("Mislabeled.PO");
    fs::write(&mislabeled, &container).unwrap();
    let cases = [
        (
            "Volume.PO",
            "po",
            71,
            "25912f470317f265efe951eb538cfcd6",
            &prodos,
        ),
        (
            "Volume.2IMG",
            "2mg",
            72,
            "722ef64d6615128d04bff452a88e9924",
            &container,
        ),
    ];
    for (name, _, _, _, bytes) in cases {
        fs::write(games.join(name), bytes).unwrap();
    }
    let library = Library::open(temp.path().join("workspace/library.sqlite3"))
        .await
        .unwrap();
    library.scan(&games).await.unwrap();
    let entries = library.snapshot().await.unwrap().entries;
    let wrong = entries
        .iter()
        .find(|row| row.file_name == "Mislabeled.PO")
        .unwrap();
    for (name, extension, page_game_id, ra_hash, image) in cases {
        let source = entries.iter().find(|row| row.file_name == name).unwrap();
        let destination = games.join(format!("Verified.{extension}"));
        let capture = temp.path().join(format!("listing-{extension}.json"));
        fs::write(
            &capture,
            serde_json::json!({
                "formatVersion": 2, "systemId": APPLE_II_SYSTEM_ID, "pageGameId": page_game_id,
                "sourceUrl": format!("https://retroachievements.org/game/{page_game_id}/hashes"),
                "title": "Synthetic Apple II volume", "capturedAt": "2026-01-01T00:00:00Z",
                "listedHashCount": 1, "hashes": [{"md5": ra_hash, "labels": []}],
            })
            .to_string(),
        )
        .unwrap();
        let capture = library.import_ra_capture(&capture).await.unwrap();
        let alternative = if extension == "2mg" { "2img" } else { "dsk" };
        let wrong_output = games.join(format!("WrongOutput.{alternative}"));
        assert!(matches!(
            library
                .prepare_reviewed_dedicated_desktop_copy(
                    extension,
                    &source.id,
                    source.sha256.clone(),
                    page_game_id,
                    capture.capture_sha256.clone(),
                    &wrong_output,
                )
                .await
                .unwrap(),
            RaPreparation::InvalidOutputExtension { expected } if expected == extension
        ));
        assert!(!wrong_output.exists());
        let RaPreparation::Prepared { copy } = library
            .prepare_reviewed_dedicated_desktop_copy(
                extension,
                &source.id,
                source.sha256.clone(),
                page_game_id,
                capture.capture_sha256.clone(),
                &destination,
            )
            .await
            .unwrap()
        else {
            panic!("Expected a verified Apple II disk copy");
        };
        assert_eq!(fs::read(&destination).unwrap(), *image);
        assert_eq!(copy.ra_hash, ra_hash);
        assert_eq!(copy.source_sha256, copy.output_sha256);
        let request = || RaPreparedCopyOpenRequest {
            source_copy_id: source.id.clone(),
            source_sha256: copy.source_sha256.clone(),
            output: copy.output.clone(),
            output_sha256: copy.output_sha256.clone(),
            output_bytes: u32::try_from(copy.output_bytes).unwrap(),
            ra_hash: copy.ra_hash.clone(),
            system_id: APPLE_II_SYSTEM_ID,
            page_game_id,
            listing_capture_sha256: copy.listing.capture_sha256.clone(),
        };
        assert!(matches!(
            library.open_prepared_ra_copy(request()).await.unwrap(),
            RaPreparedCopyOpen::OutputChanged
        ));
        if extension == "2mg" {
            let refused = games.join("Refused.2mg");
            assert!(matches!(
                library
                    .prepare_reviewed_dedicated_desktop_copy(
                        extension,
                        &wrong.id,
                        wrong.sha256.clone(),
                        page_game_id,
                        capture.capture_sha256,
                        &refused,
                    )
                    .await
                    .unwrap(),
                RaPreparation::CopyRejected {
                    reason: RaHashStatus::UnsupportedFormat
                }
            ));
            assert!(!refused.exists());
            let mut swapped = request();
            swapped.source_copy_id = wrong.id.clone();
            assert!(matches!(
                library
                    .open_desktop_prepared_ra_copy(swapped)
                    .await
                    .unwrap(),
                RaPreparedCopyOpen::SourceChanged
            ));
        }
        let RaPreparedCopyOpen::Opened { entry } = library
            .open_desktop_prepared_ra_copy(request())
            .await
            .unwrap()
        else {
            panic!("Expected a separate Library copy");
        };
        assert_ne!(entry.id, source.id);
        assert_eq!(entry.sha256, source.sha256);
    }
}

#[test]
fn apple2_800k_prodos_images_require_consistent_block_counts() {
    use crate::store::ra_identity::decode_verified_cartridge;

    let system = CartridgeSystem::Apple2;
    let mut disk = apple2_prodos_disk();
    disk.resize(800 * 1024, 0);
    let volume_block_count = 2 * 512 + 4 + 0x25;
    disk[volume_block_count..volume_block_count + 2].copy_from_slice(&1600u16.to_le_bytes());
    *disk.last_mut().unwrap() = 0xb7;
    let container = apple2_two_img(&disk, 1);
    for (image, extension, expected) in [
        (&disk, "po", "8649857c6bb0b0e242fdce58be2098ba"),
        (&container, "2mg", "f4b02f6dc1d5a254d81b83b7881e85bc"),
    ] {
        let name = format!("disk.{extension}");
        for source in [
            image.to_vec(),
            zip(&[(&name, image)]),
            seven_zip(&[(&name, image)], EncoderMethod::LZMA2, false),
            gzip(image),
        ] {
            let (decoded, hash) =
                decode_verified_cartridge(system, source, ArchiveReadLimits::default(), false)
                    .unwrap();
            assert_eq!(&decoded, image);
            assert_eq!(hash, expected);
            assert_eq!(system.prepared_extension(&decoded), extension);
        }
    }
    let mut invalid = container;
    invalid[0x14..0x18].copy_from_slice(&280u32.to_le_bytes());
    assert_eq!(
        system.hash(&invalid),
        Err(CartridgeHashError::UnsupportedFormat)
    );
    disk[volume_block_count..volume_block_count + 2].copy_from_slice(&280u16.to_le_bytes());
    assert_eq!(system.hash(&disk), Err(CartridgeHashError::MalformedImage));
    disk[2 * 512 + 4] = 0;
    assert_eq!(
        system.hash(&disk),
        Err(CartridgeHashError::UnsupportedFormat)
    );

    let mut padded = apple2_two_img(&apple2_dos_disk(), 0);
    padded.resize(800 * 1024, 0);
    assert_eq!(system.prepared_extension(&padded), "2mg");
    assert!(system.hash(&padded).is_ok());
}

#[test]
fn apple2_two_img_wrappers_hash_and_preserve_the_entire_container() {
    use crate::store::ra_identity::decode_verified_cartridge;

    let system = CartridgeSystem::Apple2;
    for (disk, format, expected) in [
        (apple2_dos_disk(), 0, "1547ea0a0b0a719ee429af110ecbae38"),
        (apple2_prodos_disk(), 1, "722ef64d6615128d04bff452a88e9924"),
    ] {
        let image = apple2_two_img(&disk, format);
        for source in [
            image.clone(),
            zip(&[("nested/disk.2IMG", &image)]),
            seven_zip(&[("disk.2mg", &image)], EncoderMethod::LZMA2, false),
            gzip(&image),
        ] {
            let (decoded, hash) =
                decode_verified_cartridge(system, source, ArchiveReadLimits::default(), false)
                    .unwrap();
            assert_eq!(decoded, image);
            assert_eq!(hash, expected);
            assert_eq!(system.prepared_extension(&decoded), "2mg");
        }
        let mut changed = image;
        *changed.last_mut().unwrap() = 0xff ^ 1;
        assert_ne!(system.hash(&changed).unwrap(), expected);
    }
}

#[test]
fn apple2_two_img_refuses_unsupported_headers_and_invalid_chunks() {
    let system = CartridgeSystem::Apple2;
    let disk = apple2_dos_disk();
    let image = apple2_two_img(&disk, 0);
    let comment = (64 + disk.len()) as u32;
    for (field, value, reason) in [
        (8, 0x0001_0034, CartridgeHashError::UnsupportedFormat),
        (8, 0x0002_0040, CartridgeHashError::UnsupportedFormat),
        (0x0c, 1, CartridgeHashError::MalformedImage),
        (0x0c, 2, CartridgeHashError::UnsupportedFormat),
        (0x18, 63, CartridgeHashError::MalformedImage),
        (0x18, u32::MAX, CartridgeHashError::MalformedImage),
        (0x1c, 0, CartridgeHashError::UnsupportedFormat),
        (0x20, comment - 1, CartridgeHashError::MalformedImage),
        (0x24, u32::MAX, CartridgeHashError::MalformedImage),
        (0x28, comment + 3, CartridgeHashError::MalformedImage),
        (0x2c, 0, CartridgeHashError::MalformedImage),
        (0x30, 1, CartridgeHashError::MalformedImage),
    ] {
        let mut malformed = image.clone();
        malformed[field..field + 4].copy_from_slice(&value.to_le_bytes());
        assert_eq!(system.hash(&malformed), Err(reason), "field {field:#x}");
    }
    assert_eq!(
        system.hash(&image[..image.len() - 1]),
        Err(CartridgeHashError::MalformedImage)
    );
    let mut raw = disk;
    raw[..4].copy_from_slice(b"2IMG");
    assert_eq!(system.prepared_extension(&raw), "dsk");
    assert!(system.hash(&raw).is_ok());
}

const NIB_TRACK_BYTES: usize = 6656;
const NB2_TRACK_BYTES: usize = 6384;
const NIB_FIRST_SECTOR: usize = 40;
const NIB_SECTOR_BYTES: usize = 480;

fn apple2_nibble_disk() -> Vec<u8> {
    apple2_nibble_image(NIB_TRACK_BYTES, 13)
}

fn apple2_nibble_image(track_bytes: usize, sectors: u8) -> Vec<u8> {
    let (spacing, prolog, encoded_bytes, zero) = if sectors == 13 {
        (NIB_SECTOR_BYTES, b"\xd5\xaa\xb5", 411, 0xab)
    } else {
        (375, b"\xd5\xaa\x96", 343, 0x96)
    };
    let mut disk = vec![0xff; 35 * track_bytes];
    for (track_number, track) in disk.chunks_exact_mut(track_bytes).enumerate() {
        let track_number = track_number as u8;
        for sector in 0..sectors {
            let start = NIB_FIRST_SECTOR + usize::from(sector) * spacing;
            let address = &mut track[start..start + 14];
            address[..3].copy_from_slice(prolog);
            let (words, _) = address[3..11].as_chunks_mut::<2>();
            for (pair, byte) in
                words
                    .iter_mut()
                    .zip([254, track_number, sector, 254 ^ track_number ^ sector])
            {
                pair.copy_from_slice(&[((byte >> 1) | 0xaa), byte | 0xaa]);
            }
            address[11..].copy_from_slice(b"\xde\xaa\xeb");
            let data = &mut track[start + 24..start + 24 + encoded_bytes + 6];
            data[..3].copy_from_slice(b"\xd5\xaa\xad");
            data[3..encoded_bytes + 3].fill(zero);
            data[encoded_bytes + 3..].copy_from_slice(b"\xde\xaa\xeb");
        }
    }
    disk
}

#[test]
fn apple2_sixteen_sector_images_keep_their_stored_track_length() {
    use crate::store::ra_identity::decode_verified_cartridge;

    let system = CartridgeSystem::Apple2;
    for (track_bytes, extension, expected) in [
        (NIB_TRACK_BYTES, "nib", "a9b7a2c6e8baf67b85afe58db85560de"),
        (NB2_TRACK_BYTES, "nb2", "0bbe970821d3353da5545048006e8c66"),
    ] {
        let mut disk = apple2_nibble_image(track_bytes, 16);
        disk[..track_bytes].rotate_left(NIB_FIRST_SECTOR + 1);
        let member = format!("nested/floppy.{extension}");
        for source in [
            disk.clone(),
            zip(&[(&member, &disk)]),
            seven_zip(&[(&member, &disk)], EncoderMethod::LZMA2, false),
            gzip(&disk),
        ] {
            let (decoded, hash) =
                decode_verified_cartridge(system, source, ArchiveReadLimits::default(), false)
                    .unwrap();
            assert_eq!(decoded, disk);
            assert_eq!(hash, expected);
            assert_eq!(system.prepared_extension(&decoded), extension);
        }
        disk[track_bytes + NIB_FIRST_SECTOR + 27] = 0x97;
        assert_eq!(system.hash(&disk), Err(CartridgeHashError::MalformedImage));
    }
}

#[test]
fn apple2_nibble_refuses_mixed_tracks_and_thirteen_sector_nb2() {
    let system = CartridgeSystem::Apple2;
    let mut mixed = apple2_nibble_image(NIB_TRACK_BYTES, 16);
    let thirteen = apple2_nibble_disk();
    mixed[..NIB_TRACK_BYTES].copy_from_slice(&thirteen[..NIB_TRACK_BYTES]);
    assert_eq!(
        system.hash(&mixed),
        Err(CartridgeHashError::UnsupportedFormat)
    );
    let packed = apple2_nibble_image(NB2_TRACK_BYTES, 13);
    assert_eq!(
        system.hash(&packed),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

#[test]
fn apple2_two_img_preserves_nibble_data_and_container_metadata() {
    use crate::store::ra_identity::decode_verified_cartridge;

    let system = CartridgeSystem::Apple2;
    for (sectors, expected) in [
        (13, "abca6d9fee1e3eaba522f6120a1db62c"),
        (16, "ee8ed4060552ee9754949c55abc62068"),
    ] {
        let mut disk = apple2_nibble_image(NIB_TRACK_BYTES, sectors);
        disk[..NIB_TRACK_BYTES].rotate_left(NIB_FIRST_SECTOR + 1);
        let container = apple2_two_img(&disk, 2);
        for source in [
            container.clone(),
            zip(&[("nested/floppy.2IMG", &container)]),
            seven_zip(&[("floppy.2mg", &container)], EncoderMethod::LZMA2, false),
            gzip(&container),
        ] {
            let (decoded, hash) =
                decode_verified_cartridge(system, source, ArchiveReadLimits::default(), false)
                    .unwrap();
            assert_eq!(decoded, container);
            assert_eq!(hash, expected);
            assert_eq!(system.prepared_extension(&decoded), "2mg");
        }
        let mut changed = container;
        changed[0x10] ^= 1;
        assert_ne!(system.hash(&changed).unwrap(), expected);
    }
}

#[test]
fn apple2_two_img_refuses_packed_nibbles_and_corrupt_full_tracks() {
    let system = CartridgeSystem::Apple2;
    let packed = apple2_two_img(&apple2_nibble_image(NB2_TRACK_BYTES, 16), 2);
    assert_eq!(
        system.hash(&packed),
        Err(CartridgeHashError::UnsupportedFormat)
    );

    let mut disk = apple2_nibble_image(NIB_TRACK_BYTES, 16);
    disk[NIB_FIRST_SECTOR + 27] = 0x97;
    let damaged = apple2_two_img(&disk, 2);
    assert_eq!(
        system.hash(&damaged),
        Err(CartridgeHashError::MalformedImage)
    );
}

#[test]
fn apple2_nibble_wrappers_retain_circular_tracks_byte_for_byte() {
    use crate::store::ra_identity::decode_verified_cartridge;

    let mut disk = apple2_nibble_disk();
    disk[..NIB_TRACK_BYTES].rotate_left(NIB_FIRST_SECTOR + 1);
    disk[NIB_TRACK_BYTES..2 * NIB_TRACK_BYTES].rotate_left(NIB_FIRST_SECTOR + 80);
    let system = CartridgeSystem::Apple2;
    for source in [
        disk.clone(),
        zip(&[("nested/floppy.NIB", &disk)]),
        seven_zip(&[("floppy.nib", &disk)], EncoderMethod::LZMA2, false),
        gzip(&disk),
    ] {
        let (decoded, hash) =
            decode_verified_cartridge(system, source, ArchiveReadLimits::default(), false).unwrap();
        assert_eq!(decoded, disk);
        assert_eq!(hash, "e0d1c054daf9f8647529d0111a4fad2d");
        assert_eq!(system.prepared_extension(&decoded), "nib");
    }
}

#[test]
fn apple2_nibble_refuses_invalid_addresses_data_and_duplicate_sectors() {
    let system = CartridgeSystem::Apple2;
    let disk = apple2_nibble_disk();
    for (index, invalid_byte) in [
        (0, 0x01),
        (NIB_FIRST_SECTOR + 4, 0),
        (NIB_FIRST_SECTOR + 27, 0x96),
        (NIB_FIRST_SECTOR + 27, 0xad),
    ] {
        let mut damaged = disk.clone();
        damaged[index] = invalid_byte;
        assert_eq!(
            system.hash(&damaged),
            Err(CartridgeHashError::MalformedImage)
        );
    }
    let mut duplicate = disk;
    duplicate.copy_within(
        NIB_FIRST_SECTOR..NIB_FIRST_SECTOR + 14,
        NIB_FIRST_SECTOR + NIB_SECTOR_BYTES,
    );
    assert_eq!(
        system.hash(&duplicate),
        Err(CartridgeHashError::MalformedImage)
    );
}

#[test]
fn apple2_nibble_checks_mixed_framing_at_each_physical_track_seam() {
    let system = CartridgeSystem::Apple2;
    let mut disk = apple2_nibble_disk();
    disk[NIB_TRACK_BYTES - 1] = 0xd5;
    disk[NIB_TRACK_BYTES..NIB_TRACK_BYTES + 2].copy_from_slice(b"\xaa\x96");
    disk[0] = 0;
    assert!(system.hash(&disk).is_ok());

    disk[..2].copy_from_slice(b"\xaa\x96");
    assert_eq!(
        system.hash(&disk),
        Err(CartridgeHashError::UnsupportedFormat)
    );
    disk[..NIB_TRACK_BYTES].rotate_left(10);
    assert_eq!(
        system.hash(&disk),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

#[test]
fn apple2_dos_wrappers_preserve_disk_order_and_reject_multiple_disk_formats() {
    use crate::store::ra_identity::decode_verified_cartridge;

    let mut disk = apple2_dos_disk();
    let readme = gzip(b"fixture notes");
    let entries = [
        ("nested/game.DO", disk.as_slice()),
        ("readme.txt.gz", readme.as_slice()),
    ];
    for wrapped in [
        disk.clone(),
        zip(&entries),
        seven_zip(&entries, EncoderMethod::LZMA2, false),
        gzip(&disk),
    ] {
        let (decoded, hash) = decode_verified_cartridge(
            CartridgeSystem::Apple2,
            wrapped,
            ArchiveReadLimits::default(),
            false,
        )
        .unwrap();
        assert_eq!(hash, "0f0935e3b0db46154174037aea2034fb");
        assert_eq!(decoded, disk);
        assert_eq!(CartridgeSystem::Apple2.prepared_extension(&decoded), "dsk");
    }

    let compressed_disk = gzip(&disk);
    for other in [
        ("other.NB2", b"nibble disk".as_slice()),
        ("other.SDK", b"ShrinkIt disk".as_slice()),
        ("other.DSK.GZ", compressed_disk.as_slice()),
    ] {
        let mixed = [entries[0], other];
        for wrapped in [zip(&mixed), seven_zip(&mixed, EncoderMethod::LZMA2, false)] {
            assert_eq!(
                image(CartridgeSystem::Apple2, &wrapped),
                Err(ArchiveReadError::AmbiguousMembers)
            );
        }
    }
    let nested = zip(&[("game.dsk.gz", &compressed_disk)]);
    assert_eq!(
        image(CartridgeSystem::Apple2, &nested),
        Err(ArchiveReadError::NestedArchive)
    );

    disk.swap(
        APPLE2_CATALOG_START + 2 * 256 + 2,
        APPLE2_CATALOG_START + 3 * 256 + 2,
    );
    assert_eq!(
        CartridgeSystem::Apple2.hash(&disk),
        Err(CartridgeHashError::MalformedImage)
    );
}

#[test]
fn msx_binary_cassette_wrappers_preserve_bytes_and_detect_mixed_media() {
    use crate::store::ra_identity::decode_verified_cartridge;

    let mut cassette = b"\x1f\xa6\xde\xba\xcc\x13\x7d\x74".to_vec();
    cassette.extend_from_slice(&[0xd0; 10]);
    cassette
        .extend_from_slice(b"GAME  \x1f\xa6\xde\xba\xcc\x13\x7d\x74\x00\xc0\x02\xc0\x00\xc0cas");
    let entries = [
        ("nested/game.CAS", cassette.as_slice()),
        ("readme.txt", b"fixture"),
    ];
    for wrapped in [
        cassette.clone(),
        zip(&entries),
        seven_zip(&entries, EncoderMethod::LZMA2, false),
        gzip(&cassette),
    ] {
        let (decoded, hash) = decode_verified_cartridge(
            CartridgeSystem::Msx,
            wrapped,
            ArchiveReadLimits::default(),
            false,
        )
        .unwrap();
        assert_eq!(hash, "8b1841adc8ec4935c28a80e773884cf5");
        assert_eq!(decoded, cassette);
        assert_eq!(CartridgeSystem::Msx.prepared_extension(&decoded), "cas");
    }

    let mixed = zip(&[entries[0], ("game.ROM", b"another candidate")]);
    assert_eq!(
        image(CartridgeSystem::Msx, &mixed),
        Err(ArchiveReadError::AmbiguousMembers)
    );
}

#[tokio::test]
async fn msx_desktop_checks_only_the_selected_raw_media() {
    use crate::{RaHashStatus, RaIdentityState};

    let temp = tempfile::tempdir().unwrap();
    let games = temp.path().join("games");
    fs::create_dir(&games).unwrap();
    let mut cartridge = b"AB\x10\x40".to_vec();
    cartridge.resize(16, 0);
    let mut second_cartridge = cartridge.clone();
    cartridge.extend_from_slice(b"MSX synthetic ROM");
    second_cartridge.extend_from_slice(b"MSX synthetic TWO");
    let mut cassette = b"\x1f\xa6\xde\xba\xcc\x13\x7d\x74".to_vec();
    cassette.extend_from_slice(&[0xd0; 10]);
    cassette
        .extend_from_slice(b"GAME  \x1f\xa6\xde\xba\xcc\x13\x7d\x74\x00\xc0\x02\xc0\x00\xc0cas");
    let archive = zip(&[("tape.CAS", &cassette)]);
    let cases: &[(&str, &[u8], Option<&str>)] = &[
        (
            "First.MX1",
            &cartridge,
            Some("2450b0046e2c3717764a00735fe49e5f"),
        ),
        (
            "Second.MX2",
            &second_cartridge,
            Some("90e32dbb2d25170791ef5d206dbdff1e"),
        ),
        (
            "Tape.CAS",
            &cassette,
            Some("8b1841adc8ec4935c28a80e773884cf5"),
        ),
        ("Cart as tape.cas", &cartridge, None),
        ("Tape as cart.mx2", &cassette, None),
        ("Archive.CAS", &archive, None),
        ("Generic.ROM", &cartridge, None),
        ("Generic.RI", &cartridge, None),
    ];
    for (name, bytes, _) in cases {
        fs::write(games.join(name), bytes).unwrap();
    }
    let library = Library::open(temp.path().join("workspace/library.sqlite3"))
        .await
        .unwrap();
    library.scan(&games).await.unwrap();
    let entries = library.snapshot().await.unwrap().entries;
    for (name, _, expected) in cases {
        let copy = entries
            .iter()
            .find(|entry| entry.file_name == *name)
            .unwrap();
        let checked = library
            .identify_desktop_ra_copy(&copy.id, 29)
            .await
            .unwrap();
        if let Some(expected) = expected {
            let identity = checked.identity.unwrap();
            assert!(matches!(identity.state, RaIdentityState::Unknown), "{name}");
            let observation = identity.observation.unwrap();
            assert_eq!(observation.ra_hash, *expected, "{name}");
            assert!(observation.raw_input, "{name}");
        } else {
            assert!(
                matches!(checked.probe.result, RaHashStatus::UnsupportedFormat),
                "{name}"
            );
            assert!(checked.identity.is_none(), "{name}");
            assert!(
                library
                    .ra_identity(&copy.id, 29)
                    .await
                    .unwrap()
                    .observation
                    .is_none()
            );
        }
    }

    let copy = entries
        .iter()
        .find(|entry| entry.file_name == "Archive.CAS")
        .unwrap();
    let previous = library
        .identify_ra_copy(&copy.id, 29)
        .await
        .unwrap()
        .identity
        .unwrap();
    let previous = previous.observation.unwrap();
    assert!(!previous.raw_input);
    assert!(matches!(
        library
            .identify_desktop_ra_copy(&copy.id, 29)
            .await
            .unwrap()
            .probe
            .result,
        RaHashStatus::UnsupportedFormat
    ));
    let retained = library
        .ra_identity(&copy.id, 29)
        .await
        .unwrap()
        .observation
        .unwrap();
    assert_eq!(retained.ra_hash, previous.ra_hash);
    assert_eq!(retained.observed_at, previous.observed_at);
    assert!(!retained.raw_input);
}

#[tokio::test]
async fn msx_reader_change_requires_rechecking_old_mixed_archive_observations_and_receipts() {
    use crate::{
        RaIdentityState, RaPreparedVerificationState, verify_prepared_copy_with_limit_overrides,
    };
    use rabbitden_rcheevos::{VALIDATOR_REVISION, VERSION};
    use sha2::{Digest, Sha256};

    let temp = tempfile::tempdir().unwrap();
    let games = temp.path().join("games");
    fs::create_dir(&games).unwrap();
    let mut cartridge = b"AB\x10\x40".to_vec();
    cartridge.resize(16, 0);
    cartridge.push(0xc9);
    let rom_hash = CartridgeSystem::Msx.hash(&cartridge).unwrap();
    // The previous MSX selector only considered cartridge extensions.
    fs::write(
        games.join("mixed.zip"),
        zip(&[("game.rom", &cartridge), ("game.cas", b"another candidate")]),
    )
    .unwrap();
    let library = Library::open(temp.path().join("workspace/library.sqlite3"))
        .await
        .unwrap();
    library.scan(&games).await.unwrap();
    let copy = library.snapshot().await.unwrap().entries.remove(0);
    sqlx::query(
        "INSERT INTO ra_copy_hash_observations (copy_id, system_id, file_sha256, ra_hash, engine_version, reader_version, validator_version, observed_at)
         VALUES (?, 29, ?, ?, ?, ?, ?, '2026-12-03T00:00:00Z')",
    )
    .bind(&copy.id)
    .bind(&copy.sha256)
    .bind(&rom_hash)
    .bind(VERSION)
    .bind(READER_REVISION)
    .bind(VALIDATOR_REVISION)
    .execute(&library.pool)
    .await
    .unwrap();

    let identity = library.ra_identity(&copy.id, 29).await.unwrap();
    assert!(matches!(identity.state, RaIdentityState::ReaderChanged));
    assert_eq!(identity.observation.unwrap().ra_hash, rom_hash);
    let recheck = library.identify_ra_copy(&copy.id, 29).await.unwrap();
    assert!(matches!(
        recheck.probe.result,
        RaHashStatus::ArchiveRejected {
            reason: ArchiveReadError::AmbiguousMembers
        }
    ));
    assert!(recheck.identity.is_none());

    let candidate = temp.path().join("prepared.rom");
    fs::write(&candidate, &cartridge).unwrap();
    let receipt = temp.path().join("prepared.json");
    fs::write(
        &receipt,
        serde_json::to_vec(&serde_json::json!({
            "state": "prepared",
            "copy": {
                "copyId": copy.id,
                "systemId": 29,
                "outputSha256": hex::encode(Sha256::digest(&cartridge)),
                "outputBytes": cartridge.len(),
                "raHash": rom_hash,
                "engineVersion": VERSION,
                "readerVersion": READER_REVISION,
                "validatorVersion": VALIDATOR_REVISION
            }
        }))
        .unwrap(),
    )
    .unwrap();
    let verification = verify_prepared_copy_with_limit_overrides(
        &receipt,
        &candidate,
        ArchiveReadLimitOverrides::default(),
    )
    .await
    .unwrap();
    assert!(matches!(
        verification.state,
        RaPreparedVerificationState::ReaderChanged
    ));
}

#[tokio::test]
async fn desktop_elektor_and_uzebox_checks_and_preparation_require_complete_raw_media() {
    use crate::{RaPreparation, RaPreparedCopyOpen, RaPreparedCopyOpenRequest};
    let temp = tempfile::tempdir().unwrap();
    let games = temp.path().join("games");
    fs::create_dir(&games).unwrap();
    let tvc = b"\x02\x11\x20\x11\x20\x7a\x40\xa5";
    let mut uze = vec![0; 512];
    uze[..12].copy_from_slice(b"UZEBOX\x01\0\x04\0\0\0");
    uze[0x14e..0x152].copy_from_slice(&[0x0f, 0x6b, 0x14, 0x28]);
    uze.extend_from_slice(&[0, 0xc0, 0xff, 0xcf]);
    let mut dependent = uze.clone();
    dependent[0x195..0x199].copy_from_slice(&3_u32.to_le_bytes());
    dependent.resize(512 + 60 * 1024, 0xff);
    dependent.extend_from_slice(b"abc");
    let cases: &[(&str, u32, &[u8], &str)] = &[
        ("Program.TVC", 75, tvc, "0f8bf427aed78838d8b8dd82c64e2e31"),
        ("Local.UZE", 80, &uze, "1d19ac8286563abf7688f6afb76f3a52"),
        (
            "With dependency.uze",
            80,
            &dependent,
            "82d2c8e243b1ac396b27336285419bc1",
        ),
    ];
    for (name, _, bytes, _) in cases {
        fs::write(games.join(name), bytes).unwrap();
        fs::write(games.join(format!("Wrapped-{name}")), zip(&[(name, bytes)])).unwrap();
    }
    fs::write(games.join("Incomplete.TVC"), &tvc[..5]).unwrap();
    fs::write(
        games.join("Incomplete.UZE"),
        &dependent[..dependent.len() - 1],
    )
    .unwrap();
    let library = Library::open(temp.path().join("library.sqlite3"))
        .await
        .unwrap();
    library.scan(&games).await.unwrap();
    let entries = library.snapshot().await.unwrap().entries;
    let entry = |name: &str| entries.iter().find(|file| file.file_name == name).unwrap();

    let mut captures = std::collections::HashMap::new();
    for system in [75, 80] {
        let page = 8800 + system;
        let hashes: Vec<_> = cases
            .iter()
            .filter(|(_, case_system, _, _)| *case_system == system)
            .map(|(_, _, _, md5)| serde_json::json!({"md5": md5, "labels": []}))
            .collect();
        let path = temp.path().join(format!("listing-{system}.json"));
        fs::write(
            &path,
            serde_json::json!({
                "formatVersion": 2, "systemId": system, "pageGameId": page,
                "sourceUrl": format!("https://retroachievements.org/game/{page}/hashes"),
                "title": "Synthetic game", "capturedAt": "2026-01-01T00:00:00Z",
                "listedHashCount": hashes.len(), "hashes": hashes,
            })
            .to_string(),
        )
        .unwrap();
        captures.insert(
            system,
            library
                .import_ra_capture(&path)
                .await
                .unwrap()
                .capture_sha256,
        );
    }

    for (name, system, bytes, expected) in cases {
        let raw = entry(name);
        let result = library
            .identify_desktop_ra_copy(&raw.id, *system)
            .await
            .unwrap();
        let observation = result.identity.unwrap().observation.unwrap();
        assert!(observation.raw_input, "{name}");
        assert_eq!(observation.ra_hash, *expected, "{name}");
        let wrapped = entry(&format!("Wrapped-{name}"));
        let explicit = library
            .identify_ra_copy(&wrapped.id, *system)
            .await
            .unwrap()
            .identity
            .unwrap()
            .observation
            .unwrap();
        assert!(!explicit.raw_input, "{name}");
        assert_eq!(explicit.ra_hash, *expected, "{name}");
        let result = library
            .identify_desktop_ra_copy(&wrapped.id, *system)
            .await
            .unwrap();
        assert!(
            matches!(result.probe.result, RaHashStatus::UnsupportedFormat),
            "{name}"
        );
        let retained = library
            .ra_identity(&wrapped.id, *system)
            .await
            .unwrap()
            .observation
            .unwrap();
        assert_eq!(retained.ra_hash, explicit.ra_hash, "{name}");
        assert!(!retained.raw_input, "{name}");

        let extension = if *system == 75 { "tvc" } else { "uze" };
        let page_game_id = 8800 + *system;
        let capture = captures.get(system).unwrap();
        let output = games.join(format!("Prepared-{name}"));
        let result = library
            .prepare_reviewed_dedicated_desktop_copy(
                extension,
                &wrapped.id,
                wrapped.sha256.clone(),
                page_game_id,
                capture.clone(),
                &output,
            )
            .await
            .unwrap();
        assert!(matches!(
            result,
            RaPreparation::CopyRejected {
                reason: RaHashStatus::UnsupportedFormat
            }
        ));
        assert!(!output.exists());
        let RaPreparation::Prepared { copy } = library
            .prepare_reviewed_dedicated_desktop_copy(
                extension,
                &raw.id,
                raw.sha256.clone(),
                page_game_id,
                capture.clone(),
                &output,
            )
            .await
            .unwrap()
        else {
            panic!("Expected a verified copy of {name}");
        };
        assert_eq!(fs::read(&output).unwrap(), *bytes);
        assert_eq!(copy.ra_hash, *expected);
        let request = || RaPreparedCopyOpenRequest {
            source_copy_id: raw.id.clone(),
            source_sha256: copy.source_sha256.clone(),
            output: copy.output.clone(),
            output_sha256: copy.output_sha256.clone(),
            output_bytes: u32::try_from(copy.output_bytes).unwrap(),
            ra_hash: copy.ra_hash.clone(),
            system_id: *system,
            page_game_id,
            listing_capture_sha256: capture.clone(),
        };
        let mut changed = bytes.to_vec();
        *changed.last_mut().unwrap() ^= 1;
        fs::write(&output, changed).unwrap();
        assert!(matches!(
            library
                .open_desktop_prepared_ra_copy(request())
                .await
                .unwrap(),
            RaPreparedCopyOpen::OutputChanged
        ));
        fs::write(&output, bytes).unwrap();
        let RaPreparedCopyOpen::Opened { entry } = library
            .open_desktop_prepared_ra_copy(request())
            .await
            .unwrap()
        else {
            panic!("Expected a separate Library copy of {name}");
        };
        assert_ne!(entry.id, raw.id);
        assert_eq!(entry.sha256, raw.sha256);
        assert_eq!(fs::read(games.join(name)).unwrap(), *bytes);
    }
    for (name, system) in [("Incomplete.TVC", 75), ("Incomplete.UZE", 80)] {
        let result = library
            .identify_desktop_ra_copy(&entry(name).id, system)
            .await
            .unwrap();
        assert!(
            matches!(result.probe.result, RaHashStatus::RejectedImage),
            "{name}"
        );
        assert!(result.identity.is_none(), "{name}");
    }
}

const ARDUBOY_HEX: &[u8] = b":040000000C9400005C\r\n:00000001FF";
const ARDUBOY_MANIFEST: &[u8] =
    br#"{"binaries":[{"filename":"game.hex","flashdata":"fx.bin","flashsave":"save.bin"}]}"#;
const ARDUBOY_HASH: &str = "a63391a1de5e67aac71f655146559774";

fn arduboy_package() -> Vec<u8> {
    zip(&[
        ("game.hex", ARDUBOY_HEX),
        ("fx.bin", b"data"),
        ("save.bin", b"save"),
        ("info.json", ARDUBOY_MANIFEST),
        ("title.png", b"metadata"),
    ])
}

#[test]
fn arduboy_packages_keep_the_original_zip_and_hash_verified_payloads() {
    let cartridge = CartridgeSystem::Arduboy;
    let limits = ArchiveReadLimits::default();
    let package = arduboy_package();
    let entries = [
        ("nested/game.ARDUBOY", package.as_slice()),
        ("readme.txt", b"notes"),
    ];
    for source in [
        package.clone(),
        zip(&entries),
        seven_zip(&entries, EncoderMethod::LZMA2, true),
        gzip(&package),
    ] {
        let (decoded, ra_hash) =
            crate::store::ra_identity::decode_verified_cartridge(cartridge, source, limits, false)
                .unwrap();
        assert_eq!(decoded, package);
        assert_eq!(ra_hash, ARDUBOY_HASH);
        assert_eq!(cartridge.prepared_extension(&decoded), "arduboy");
    }

    let reordered = zip_with_method(
        &[
            ("info.json", ARDUBOY_MANIFEST),
            ("save.bin", b"save"),
            ("title.png", b"different metadata"),
            ("fx.bin", b"data"),
            ("game.hex", ARDUBOY_HEX),
        ],
        CompressionMethod::Stored,
    );
    assert_ne!(reordered, package);
    assert_eq!(
        arduboy::hash_package(&reordered, limits)
            .as_deref()
            .unwrap(),
        ARDUBOY_HASH
    );

    let unicode_name = zip(&[
        ("café.hex", ARDUBOY_HEX),
        (
            "info.json",
            r#"{"binaries":[{"filename":"café.hex"}]}"#.as_bytes(),
        ),
    ]);
    assert_eq!(
        arduboy::hash_package(&unicode_name, limits).unwrap(),
        "297b1798dcb71aa517c38bb88501ed53"
    );

    let different_save = zip(&[
        ("game.hex", ARDUBOY_HEX),
        ("fx.bin", b"data"),
        ("save.bin", b"changed"),
        ("info.json", ARDUBOY_MANIFEST),
    ]);
    assert_ne!(
        arduboy::hash_package(&different_save, limits).unwrap(),
        ARDUBOY_HASH
    );
}

#[tokio::test]
async fn desktop_arduboy_check_hashes_only_the_selected_native_package() {
    use crate::RaHashStatus;

    let temp = tempfile::tempdir().unwrap();
    let games = temp.path().join("games");
    fs::create_dir(&games).unwrap();
    let package = arduboy_package();
    let wrapped = zip(&[("inside/Game.arduboy", &package)]);
    let missing = zip(&[("info.json", ARDUBOY_MANIFEST), ("game.hex", ARDUBOY_HEX)]);
    let undeclared = zip(&[
        ("info.json", ARDUBOY_MANIFEST),
        ("game.hex", ARDUBOY_HEX),
        ("fx.bin", b"data"),
        ("save.bin", b"save"),
        ("extra.bin", b"other data"),
    ]);
    for (name, bytes) in [
        ("Direct.ARDUBOY", package.as_slice()),
        ("Wrapper.arduboy", wrapped.as_slice()),
        ("Missing.arduboy", missing.as_slice()),
        ("Undeclared.arduboy", undeclared.as_slice()),
        ("Renamed.arduboy", ARDUBOY_HEX),
        ("Direct.zip", package.as_slice()),
    ] {
        fs::write(games.join(name), bytes).unwrap();
    }
    let library = Library::open(temp.path().join("library.sqlite3"))
        .await
        .unwrap();
    library.scan(&games).await.unwrap();
    let entries = library.snapshot().await.unwrap().entries;
    let entry = |name: &str| entries.iter().find(|file| file.file_name == name).unwrap();
    let system = 71;
    let direct = entry("Direct.ARDUBOY");
    let observation = library
        .identify_desktop_ra_copy(&direct.id, system)
        .await
        .unwrap()
        .identity
        .unwrap()
        .observation
        .unwrap();
    assert_eq!(observation.ra_hash, ARDUBOY_HASH);
    assert_eq!(observation.file_sha256, direct.sha256);
    assert!(!observation.raw_input);

    let wrapper = entry("Wrapper.arduboy");
    let old = library
        .identify_ra_copy(&wrapper.id, system)
        .await
        .unwrap()
        .identity
        .unwrap()
        .observation
        .unwrap();
    assert_eq!(old.ra_hash, ARDUBOY_HASH);

    for (name, reason) in [
        ("Wrapper.arduboy", Some(ArchiveReadError::UnsupportedLayout)),
        ("Missing.arduboy", Some(ArchiveReadError::NoMatchingMember)),
        (
            "Undeclared.arduboy",
            Some(ArchiveReadError::AmbiguousMembers),
        ),
        ("Renamed.arduboy", None),
        ("Direct.zip", None),
    ] {
        let result = library
            .identify_desktop_ra_copy(&entry(name).id, system)
            .await
            .unwrap();
        assert!(result.identity.is_none(), "{name}");
        if let Some(expected) = reason {
            assert!(
                matches!(result.probe.result, RaHashStatus::ArchiveRejected { reason } if reason == expected),
                "{name}"
            );
        } else {
            assert!(
                matches!(result.probe.result, RaHashStatus::UnsupportedFormat),
                "{name}"
            );
        }
    }
    let retained = library
        .ra_identity(&wrapper.id, system)
        .await
        .unwrap()
        .observation
        .unwrap();
    assert_eq!(retained.ra_hash, old.ra_hash);
    assert_eq!(retained.file_sha256, old.file_sha256);
    assert_eq!(retained.observed_at, old.observed_at);

    let decoded_bytes =
        (ARDUBOY_HEX.len() + ARDUBOY_MANIFEST.len() + b"datasavemetadata".len()) as u64;
    assert!(decoded_bytes < package.len() as u64);
    let restricted = library.with_ra_read_limit_overrides(crate::ArchiveReadLimitOverrides {
        decoded_bytes: Some(decoded_bytes),
        ..Default::default()
    });
    let result = restricted
        .identify_desktop_ra_copy(&direct.id, system)
        .await
        .unwrap();
    assert!(matches!(
        result.probe.result,
        RaHashStatus::ArchiveRejected {
            reason: ArchiveReadError::ResourceLimit {
                resource: ArchiveResource::DecodedBytes,
                limit,
            },
        } if limit == decoded_bytes
    ));
    assert!(result.identity.is_none());
}

#[tokio::test]
async fn reviewed_arduboy_package_preserves_and_reopens_only_the_verified_bytes() {
    use crate::{
        RaPreparation, RaPreparedCopyOpen, RaPreparedCopyOpenRequest,
        store::ra_identity::ARDUBOY_SYSTEM_ID,
    };

    let temp = tempfile::tempdir().unwrap();
    let games = library_folder(&temp);
    let package = arduboy_package();
    let original = games.join("Original.ARDUBOY");
    let wrapper = games.join("Wrapped.arduboy");
    let destination = games.join("Separate.arduboy");
    fs::write(&original, &package).unwrap();
    fs::write(&wrapper, zip(&[("inside/Game.arduboy", &package)])).unwrap();
    let library = Library::open(temp.path().join("workspace/library.sqlite3"))
        .await
        .unwrap();
    library.scan(&games).await.unwrap();
    let entries = library.snapshot().await.unwrap().entries;
    let source = entries
        .iter()
        .find(|row| row.file_name == "Original.ARDUBOY")
        .unwrap();
    let wrapped = entries
        .iter()
        .find(|row| row.file_name == "Wrapped.arduboy")
        .unwrap();
    let page = 7110;
    let capture_path = temp.path().join("listing.json");
    fs::write(
        &capture_path,
        serde_json::json!({
            "formatVersion": 2, "systemId": ARDUBOY_SYSTEM_ID, "pageGameId": page,
            "sourceUrl": format!("https://retroachievements.org/game/{page}/hashes"),
            "title": "Synthetic Arduboy package", "capturedAt": "2026-01-01T00:00:00Z",
            "listedHashCount": 1, "hashes": [{"md5": ARDUBOY_HASH, "labels": []}],
        })
        .to_string(),
    )
    .unwrap();
    let capture = library.import_ra_capture(&capture_path).await.unwrap();
    let prepare = |entry: &crate::LibraryEntry, output: &Path| {
        let id = entry.id.clone();
        let sha256 = entry.sha256.clone();
        let capture_sha256 = capture.capture_sha256.clone();
        let output = output.to_owned();
        let library = &library;
        async move {
            library
                .prepare_reviewed_dedicated_desktop_copy(
                    "arduboy",
                    &id,
                    sha256,
                    page,
                    capture_sha256,
                    &output,
                )
                .await
                .unwrap()
        }
    };
    let wrong_output = games.join("Wrong.hex");
    assert!(matches!(
        prepare(source, &wrong_output).await,
        RaPreparation::InvalidOutputExtension {
            expected: "arduboy"
        }
    ));
    assert!(!wrong_output.exists());
    assert!(matches!(
        prepare(wrapped, &destination).await,
        RaPreparation::CopyRejected {
            reason: RaHashStatus::ArchiveRejected {
                reason: ArchiveReadError::UnsupportedLayout
            },
        }
    ));
    assert!(!destination.exists());

    let RaPreparation::Prepared { copy } = prepare(source, &destination).await else {
        panic!("Expected a separate Arduboy package");
    };
    assert_eq!(fs::read(&destination).unwrap(), package);
    assert_eq!(copy.ra_hash, ARDUBOY_HASH);
    assert_eq!(copy.source_sha256, copy.output_sha256);
    let request = || RaPreparedCopyOpenRequest {
        source_copy_id: source.id.clone(),
        source_sha256: copy.source_sha256.clone(),
        output: copy.output.clone(),
        output_sha256: copy.output_sha256.clone(),
        output_bytes: u32::try_from(copy.output_bytes).unwrap(),
        ra_hash: copy.ra_hash.clone(),
        system_id: ARDUBOY_SYSTEM_ID,
        page_game_id: page,
        listing_capture_sha256: copy.listing.capture_sha256.clone(),
    };
    let mut changed = package.clone();
    changed[10] ^= 1;
    fs::write(&destination, &changed).unwrap();
    assert!(matches!(
        library
            .open_desktop_prepared_ra_copy(request())
            .await
            .unwrap(),
        RaPreparedCopyOpen::OutputChanged
    ));
    fs::write(&destination, &package).unwrap();
    let RaPreparedCopyOpen::Opened { entry } = library
        .open_desktop_prepared_ra_copy(request())
        .await
        .unwrap()
    else {
        panic!("Expected a separate Library copy");
    };
    assert_ne!(entry.id, source.id);
    assert_eq!(entry.sha256, source.sha256);
    assert_eq!(fs::read(&original).unwrap(), package);
    let observation = library
        .ra_identity(&entry.id, ARDUBOY_SYSTEM_ID)
        .await
        .unwrap()
        .observation
        .unwrap();
    assert_eq!(observation.ra_hash, ARDUBOY_HASH);
    assert!(!observation.raw_input);
}

#[test]
fn arduboy_archive_rejects_incomplete_packages_and_ambiguous_wrappers() {
    let cartridge = CartridgeSystem::Arduboy;
    let limits = ArchiveReadLimits::default();
    for marker in ["nested/INFO.JSON", "fxdata.BIN"] {
        let entries = [("game.hex", ARDUBOY_HEX), (marker, b"companion")];
        for wrapped in [
            zip(&entries),
            seven_zip(&entries, EncoderMethod::LZMA2, false),
        ] {
            assert_eq!(
                image(cartridge, &wrapped),
                Err(ArchiveReadError::UnsupportedLayout)
            );
        }
    }
    let package = arduboy_package();
    let mixed = [("game.hex", ARDUBOY_HEX), ("game.arduboy", &package)];
    for wrapped in [zip(&mixed), seven_zip(&mixed, EncoderMethod::LZMA2, false)] {
        assert_eq!(
            image(cartridge, &wrapped),
            Err(ArchiveReadError::AmbiguousMembers)
        );
    }
    let disguised = [("game.arduboy", ARDUBOY_HEX)];
    for wrapped in [
        zip(&disguised),
        seven_zip(&disguised, EncoderMethod::LZMA2, false),
    ] {
        assert_eq!(
            image(cartridge, &wrapped),
            Err(ArchiveReadError::UnsupportedLayout)
        );
    }
    let unrelated = zip(&[("game.hex", ARDUBOY_HEX)]);
    assert_eq!(
        image(cartridge, &gzip(&unrelated)),
        Err(ArchiveReadError::NestedArchive)
    );

    let incomplete = zip(&[("game.hex", ARDUBOY_HEX), ("info.json", ARDUBOY_MANIFEST)]);
    assert!(matches!(
        arduboy::hash_package(&incomplete, limits),
        Err(RaHashStatus::ArchiveRejected {
            reason: ArchiveReadError::NoMatchingMember
        })
    ));

    let hidden_payload = zip(&[
        ("game.hex", ARDUBOY_HEX),
        ("info.json", br#"{"binaries":[{"filename":"game.hex"}]}"#),
        ("assets/.BiN", b"extra FX data"),
    ]);
    assert!(matches!(
        arduboy::hash_package(&hidden_payload, limits),
        Err(RaHashStatus::ArchiveRejected {
            reason: ArchiveReadError::AmbiguousMembers
        })
    ));

    let mut ambiguous_footer = package.clone();
    let end = ambiguous_footer.len();
    ambiguous_footer[end - 2..].copy_from_slice(&4_u16.to_le_bytes());
    ambiguous_footer.extend_from_slice(b"PK\x05\x06");
    assert!(matches!(
        arduboy::hash_package(&ambiguous_footer, limits),
        Err(RaHashStatus::ArchiveRejected {
            reason: ArchiveReadError::UnsupportedLayout
        })
    ));

    let mut damaged = zip_with_method(
        &[
            ("game.hex", ARDUBOY_HEX),
            ("fx.bin", b"test flash data"),
            ("save.bin", b"save"),
            ("info.json", ARDUBOY_MANIFEST),
        ],
        CompressionMethod::Stored,
    );
    let data_offset = damaged
        .windows(b"test flash data".len())
        .position(|bytes| bytes == b"test flash data")
        .unwrap();
    damaged[data_offset] ^= 1;
    assert!(matches!(
        arduboy::hash_package(&damaged, limits),
        Err(RaHashStatus::ArchiveRejected {
            reason: ArchiveReadError::Corrupt
        })
    ));
}

#[test]
fn seekable_zip_can_skip_a_large_unselected_member() {
    use std::cell::Cell;

    struct CountedSource<'a> {
        source: Cursor<Vec<u8>>,
        bytes_read: &'a Cell<usize>,
    }

    impl Read for CountedSource<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            let count = self.source.read(buffer)?;
            self.bytes_read.set(self.bytes_read.get() + count);
            Ok(count)
        }
    }

    impl Seek for CountedSource<'_> {
        fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
            self.source.seek(position)
        }
    }

    let unrelated = vec![0xac; 2 * 1024 * 1024];
    let cart = gb();
    let zip = zip_with_method(
        &[("unrelated.bin", &unrelated), ("fixture.gb", &cart)],
        CompressionMethod::Stored,
    );
    let bytes_read = Cell::new(0);
    let source = CountedSource {
        source: Cursor::new(zip),
        bytes_read: &bytes_read,
    };
    let image = read_cartridge_image(
        source,
        CartridgeSystem::GameBoy,
        ArchiveReadLimits::default(),
    )
    .unwrap();
    assert_eq!(image, cart);
    assert!(bytes_read.get() < unrelated.len());
}

#[test]
fn seekable_scratch_retries_interrupts_and_retains_storage_errors() {
    let mut scratch = ScratchFile::new(Cursor::new(vec![0; 6]), 6);
    let mut interrupted = false;
    let mut bytes = [0; 2];
    let count = scratch
        .access(|file| {
            if !std::mem::replace(&mut interrupted, true) {
                return Err(io::ErrorKind::Interrupted.into());
            }
            file.read(&mut bytes)
        })
        .unwrap();
    assert_eq!(count, 2);
    assert!(scratch.error.is_none());

    let _: io::Result<()> = scratch.access(|_| Err(io::ErrorKind::PermissionDenied.into()));
    assert_eq!(
        scratch.error.unwrap().kind(),
        io::ErrorKind::PermissionDenied
    );
}

#[test]
fn resource_limits_preserve_all_u64_bits_on_the_json_boundary() {
    let error = ArchiveReadError::ResourceLimit {
        resource: ArchiveResource::DecodedBytes,
        limit: u64::MAX,
    };
    let value = serde_json::to_value(&error).unwrap();
    assert_eq!(value["limit"], "18446744073709551615");
    assert_eq!(
        serde_json::from_value::<ArchiveReadError>(value).unwrap(),
        error
    );
}

#[test]
fn partial_limits_keep_each_operations_defaults() {
    let standard = ArchiveReadLimits::default();
    let seekable = ArchiveReadLimits::for_seekable_desktop(18);
    let overrides = ArchiveReadLimitOverrides {
        metadata_bytes: Some(128 * 1024),
        ..Default::default()
    };
    assert!(seekable.decoded_bytes > standard.decoded_bytes);
    for defaults in [standard, seekable] {
        let limits = overrides.resolve(defaults);
        assert_eq!(limits.decoded_bytes, defaults.decoded_bytes);
        assert_eq!(limits.source_bytes, defaults.source_bytes);
        assert_eq!(limits.metadata_bytes, 128 * 1024);
    }
    assert_eq!(
        ArchiveReadLimitOverrides::from(standard).resolve(seekable),
        standard
    );
}

#[test]
fn gzip_concatenation_is_one_complete_validated_stream() {
    let image = gb();
    let split = image.len() / 2;
    let first = gzip(&image[..split]);
    let second = gzip(&image[split..]);
    let combined = [first.as_slice(), second.as_slice(), gzip(&[]).as_slice()].concat();
    assert_eq!(
        member(&combined, &["gb"], image.len()).unwrap().as_ref(),
        image
    );
    assert_eq!(
        hash(CartridgeSystem::GameBoy, &combined),
        hash(CartridgeSystem::GameBoy, &image)
    );
    assert_eq!(
        member(&combined, &["gb"], image.len() - 1),
        Err(ArchiveReadError::ResourceLimit {
            resource: ArchiveResource::DecodedBytes,
            limit: (image.len() - 1) as u64,
        })
    );

    let mut damaged = second.clone();
    let crc = damaged.len() - 8;
    damaged[crc] ^= 1;
    for suffix in [damaged, second[..second.len() - 1].to_vec(), vec![0]] {
        let bad = [first.as_slice(), suffix.as_slice()].concat();
        assert_eq!(
            member(&bad, &["gb"], image.len()),
            Err(ArchiveReadError::Corrupt)
        );
    }
}

#[test]
fn zip_comments_zip64_and_streamed_descriptors_are_supported() {
    let image = gb();
    for large in [false, true] {
        let mut writer = ZipWriter::new_stream(Vec::new());
        writer.set_comment("A normal archive comment").unwrap();
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .large_file(large);
        writer.start_file("nested/game.gb", options).unwrap();
        writer.write_all(&image).unwrap();
        writer.start_file("readme.txt", options).unwrap();
        writer.write_all(b"not a cartridge").unwrap();
        let bytes = writer.finish().unwrap().into_inner();
        assert_eq!(
            member(&bytes, &["gb"], image.len()).unwrap().as_ref(),
            image
        );
        assert_eq!(
            member(&zip64_footer(bytes), &["gb"], image.len())
                .unwrap()
                .as_ref(),
            image
        );
    }
}

// A small legal ZIP64 EOCD avoids requiring a multi-gigabyte test fixture.
fn zip64_footer(bytes: Vec<u8>) -> Vec<u8> {
    zip64_footer_with_extension(bytes, &[])
}

fn zip64_footer_with_extension(mut bytes: Vec<u8>, extension: &[u8]) -> Vec<u8> {
    let footer = bytes.windows(4).rposition(|s| s == b"PK\x05\x06").unwrap();
    let mut classic = bytes[footer..].to_vec();
    let count = u16::from_le_bytes(classic[10..12].try_into().unwrap());
    let size = u32::from_le_bytes(classic[12..16].try_into().unwrap());
    let offset = u32::from_le_bytes(classic[16..20].try_into().unwrap());
    bytes.truncate(footer);
    bytes.extend_from_slice(b"PK\x06\x06");
    bytes.extend_from_slice(&(44 + extension.len() as u64).to_le_bytes());
    bytes.extend_from_slice(&45_u16.to_le_bytes());
    bytes.extend_from_slice(&45_u16.to_le_bytes());
    bytes.extend_from_slice(&0_u32.to_le_bytes());
    bytes.extend_from_slice(&0_u32.to_le_bytes());
    bytes.extend_from_slice(&u64::from(count).to_le_bytes());
    bytes.extend_from_slice(&u64::from(count).to_le_bytes());
    bytes.extend_from_slice(&u64::from(size).to_le_bytes());
    bytes.extend_from_slice(&u64::from(offset).to_le_bytes());
    bytes.extend_from_slice(extension);
    bytes.extend_from_slice(b"PK\x06\x07");
    bytes.extend_from_slice(&0_u32.to_le_bytes());
    bytes.extend_from_slice(&(footer as u64).to_le_bytes());
    bytes.extend_from_slice(&1_u32.to_le_bytes());
    classic[8..12].fill(0xff);
    classic[12..20].fill(0xff);
    bytes.extend_from_slice(&classic);
    bytes
}

#[test]
fn zip64_extensible_metadata_is_bounded_before_reader_construction() {
    let image = gb();
    // One opaque extensible-data item, substantially larger than the normal
    // metadata policy. Its payload is unrelated to the cartridge's contents.
    let mut extension = Vec::new();
    extension.extend_from_slice(&0xcafe_u16.to_le_bytes());
    extension.extend_from_slice(&(512 * 1024_u32).to_le_bytes());
    extension.resize(6 + 512 * 1024, 0);
    let bytes = zip64_footer_with_extension(zip(&[("game.gb", &image)]), &extension);
    let limits = ArchiveReadLimits::default();
    assert_eq!(
        member_with_limits(&bytes, &["gb"], image.len(), limits),
        Err(ArchiveReadError::ResourceLimit {
            resource: ArchiveResource::MetadataBytes,
            limit: limits.metadata_bytes,
        })
    );
    let raised = ArchiveReadLimits {
        metadata_bytes: 1024 * 1024,
        ..limits
    };
    assert_eq!(
        member_with_limits(&bytes, &["gb"], image.len(), raised)
            .unwrap()
            .as_ref(),
        image
    );
}

#[test]
fn zip_archive_comments_and_local_only_extras_share_the_metadata_budget() {
    let image = gb();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    writer.set_comment("x".repeat(16 * 1024)).unwrap();
    writer
        .start_file("game.gb", SimpleFileOptions::default())
        .unwrap();
    writer.write_all(&image).unwrap();
    let commented = writer.finish().unwrap().into_inner();

    // A valid unknown extra field present only in the local header. The
    // central directory deliberately has no corresponding variable allocation.
    let mut local_extra = zip(&[("game.gb", &image)]);
    let filename_length = u16::from_le_bytes(local_extra[26..28].try_into().unwrap()) as usize;
    let extra_length = u16::from_le_bytes(local_extra[28..30].try_into().unwrap()) as usize;
    let insert = 30 + filename_length + extra_length;
    let mut extra = Vec::new();
    extra.extend_from_slice(&0xcafe_u16.to_le_bytes());
    extra.extend_from_slice(&(16 * 1024_u16).to_le_bytes());
    extra.resize(4 + 16 * 1024, 0);
    local_extra.splice(insert..insert, extra.iter().copied());
    local_extra[28..30].copy_from_slice(&((extra_length + extra.len()) as u16).to_le_bytes());
    let footer = local_extra.len() - 22;
    let directory = u32::from_le_bytes(local_extra[footer + 16..footer + 20].try_into().unwrap());
    local_extra[footer + 16..footer + 20]
        .copy_from_slice(&(directory + extra.len() as u32).to_le_bytes());

    for bytes in [commented, local_extra] {
        let limits = ArchiveReadLimits {
            metadata_bytes: 1024,
            ..Default::default()
        };
        assert_eq!(
            member_with_limits(&bytes, &["gb"], image.len(), limits),
            Err(ArchiveReadError::ResourceLimit {
                resource: ArchiveResource::MetadataBytes,
                limit: 1024,
            })
        );
        let raised = ArchiveReadLimits {
            metadata_bytes: 32 * 1024,
            ..limits
        };
        assert_eq!(
            member_with_limits(&bytes, &["gb"], image.len(), raised)
                .unwrap()
                .as_ref(),
            image
        );
    }
}

#[test]
fn zip_footer_budget_does_not_treat_stored_payload_signatures_as_metadata() {
    let mut image = gb();
    image[128..132].copy_from_slice(b"PK\x05\x06");
    image[148..150].copy_from_slice(&32_000_u16.to_le_bytes());
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    writer
        .start_file(
            "game.gb",
            SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
        )
        .unwrap();
    writer.write_all(&image).unwrap();
    let bytes = writer.finish().unwrap().into_inner();
    let mut padded = bytes.clone();
    let footer = padded.len() - 22;
    padded.splice(footer..footer, [0_u8; 8]);
    let limits = ArchiveReadLimits {
        metadata_bytes: 1024,
        ..Default::default()
    };
    for bytes in [
        bytes.clone(),
        zip64_footer(bytes),
        padded.clone(),
        zip64_footer(padded),
    ] {
        assert_eq!(
            member_with_limits(&bytes, &["gb"], image.len(), limits)
                .unwrap()
                .as_ref(),
            image
        );
    }
}

#[test]
fn unsigned_zip_descriptor_is_validated_not_ignored() {
    let image = gb();
    for large in [false, true] {
        let mut writer = ZipWriter::new_stream(Vec::new());
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .large_file(large);
        writer.start_file("game.gb", options).unwrap();
        writer.write_all(&image).unwrap();
        let mut bytes = writer.finish().unwrap().into_inner();
        let descriptor = bytes.windows(4).position(|s| s == b"PK\x07\x08").unwrap();
        bytes.drain(descriptor..descriptor + 4);
        let footer = bytes.len() - 22;
        let offset = u32::from_le_bytes(bytes[footer + 16..footer + 20].try_into().unwrap()) - 4;
        bytes[footer + 16..footer + 20].copy_from_slice(&offset.to_le_bytes());
        assert_eq!(
            member(&bytes, &["gb"], image.len()).unwrap().as_ref(),
            image
        );
        bytes[descriptor] ^= 1;
        assert_eq!(
            member(&bytes, &["gb"], image.len()),
            Err(ArchiveReadError::Corrupt)
        );
    }
}

#[test]
fn zip_rejects_damaged_content_descriptor_and_conflicting_headers() {
    let image = gb();
    let good = zip(&[("game.gb", &image)]);
    let mut archive = ZipArchive::new(Cursor::new(&good)).unwrap();
    let file = archive.by_index_raw(0).unwrap();
    let body = file.data_start().unwrap() as usize;
    let central = file.central_header_start() as usize;
    let mut damaged = good.clone();
    damaged[body] ^= 0x80;
    assert_eq!(
        member(&damaged, &["gb"], image.len()),
        Err(ArchiveReadError::Corrupt)
    );
    let mut conflicting = good.clone();
    conflicting[central + 46] = b'x';
    assert_eq!(
        member(&conflicting, &["gb"], image.len()),
        Err(ArchiveReadError::Corrupt)
    );

    let mut writer = ZipWriter::new_stream(Vec::new());
    writer
        .start_file(
            "game.gb",
            SimpleFileOptions::default().compression_method(CompressionMethod::Deflated),
        )
        .unwrap();
    writer.write_all(&image).unwrap();
    let mut bad_descriptor = writer.finish().unwrap().into_inner();
    let at = bad_descriptor
        .windows(4)
        .position(|s| s == b"PK\x07\x08")
        .unwrap();
    bad_descriptor[at + 4] ^= 1;
    assert_eq!(
        member(&bad_descriptor, &["gb"], image.len()),
        Err(ArchiveReadError::Corrupt)
    );
}

#[test]
fn zip_keeps_selection_encryption_codec_and_budget_failures_distinct() {
    let bytes = zip(&[("first.gb", b"first"), ("other.gb", b"other")]);
    assert_eq!(
        member(&bytes, &["gb"], 32),
        Err(ArchiveReadError::AmbiguousMembers)
    );
    assert_eq!(
        member(&bytes, &["gba"], 32),
        Err(ArchiveReadError::NoMatchingMember)
    );

    let good = zip(&[("game.gb", b"fixture")]);
    let mut archive = ZipArchive::new(Cursor::new(&good)).unwrap();
    let central = archive.by_index_raw(0).unwrap().central_header_start() as usize;
    let mut encrypted = good.clone();
    encrypted[6] |= 1;
    encrypted[central + 8] |= 1;
    assert_eq!(
        member(&encrypted, &["gb"], 32),
        Err(ArchiveReadError::Encrypted)
    );

    let mut codec = good.clone();
    codec[8..10].copy_from_slice(&12_u16.to_le_bytes()); // BZip2 is not enabled.
    codec[central + 10..central + 12].copy_from_slice(&12_u16.to_le_bytes());
    assert_eq!(
        member(&codec, &["gb"], 32),
        Err(ArchiveReadError::UnsupportedCodec)
    );

    let limits = ArchiveReadLimits {
        entries: 1,
        ..Default::default()
    };
    assert_eq!(
        member_with_limits(&bytes, &["gb"], 32, limits),
        Err(ArchiveReadError::ResourceLimit {
            resource: ArchiveResource::Entries,
            limit: 1,
        })
    );
    let limits = ArchiveReadLimits {
        decoded_bytes: 3,
        ..Default::default()
    };
    assert_eq!(
        member_with_limits(&good, &["gb"], 32, limits),
        Err(ArchiveReadError::ResourceLimit {
            resource: ArchiveResource::DecodedBytes,
            limit: 3,
        })
    );
    assert_eq!(
        member(&zip(&[("../game.gb", b"unsafe")]), &["gb"], 32),
        Err(ArchiveReadError::UnsafeMember)
    );
}

#[test]
fn seven_zip_normal_encoded_headers_and_solid_blocks_match_raw_bytes() {
    let image = gb();
    let names: Vec<_> = (0..140)
        .map(|i| format!("documentation/readme-{i:03}.txt"))
        .collect();
    let mut entries: Vec<_> = names
        .iter()
        .map(|name| (name.as_str(), &b"documentation"[..]))
        .collect();
    entries.insert(1, ("game.gb", &image));
    for method in [EncoderMethod::LZMA, EncoderMethod::LZMA2] {
        let bytes = seven_zip(&entries, method, true);
        let next = 32 + u64::from_le_bytes(bytes[12..20].try_into().unwrap()) as usize;
        assert_eq!(bytes[next], 0x17, "fixture must have a compressed header");
        let archive = Archive::read_with_memory_limit(
            &mut Cursor::new(&bytes),
            &Password::empty(),
            64 * 1024,
        )
        .unwrap();
        assert!(archive.is_solid);
        assert_eq!(
            member(&bytes, &["gb"], image.len()).unwrap().as_ref(),
            image
        );
        assert_eq!(
            hash(CartridgeSystem::GameBoy, &bytes),
            hash(CartridgeSystem::GameBoy, &image)
        );
    }
}

// Minimal legal COPY archives let these tests deliberately omit unpacked CRCs.
// Otherwise a second checksum would hide the packed-CRC reader regression.
fn seven_zip_with_only_packed_crcs(entries: &[(&str, &[u8])], crcs: &[Option<u32>]) -> Vec<u8> {
    assert_eq!(entries.len(), crcs.len());
    let mut header = vec![0x01, 0x04, 0x06]; // Header, MainStreamsInfo, PackInfo.
    seven_zip_number(&mut header, 0);
    seven_zip_number(&mut header, entries.len() as u64);
    header.push(0x09);
    for (_, payload) in entries {
        seven_zip_number(&mut header, payload.len() as u64);
    }
    header.extend_from_slice(&[0x0a, 0]); // CRCs, explicit defined bitmap.
    for chunk in crcs.chunks(8) {
        let bits = chunk.iter().enumerate().fold(0_u8, |bits, (index, crc)| {
            bits | if crc.is_some() { 0x80 >> index } else { 0 }
        });
        header.push(bits);
    }
    for crc in crcs.iter().flatten() {
        header.extend_from_slice(&crc.to_le_bytes());
    }
    header.extend_from_slice(&[0, 0x07, 0x0b]); // PackInfo end, UnpackInfo, Folder.
    seven_zip_number(&mut header, entries.len() as u64);
    header.push(0); // Folder declarations are inline.
    for _ in entries {
        header.extend_from_slice(&[1, 1, 0]); // One COPY coder.
    }
    header.push(0x0c);
    for (_, payload) in entries {
        seven_zip_number(&mut header, payload.len() as u64);
    }
    header.extend_from_slice(&[0, 0x08, 0, 0, 0x05]); // Empty SubStreamsInfo, then FilesInfo.
    seven_zip_number(&mut header, entries.len() as u64);
    let mut names = vec![0];
    for (name, _) in entries {
        for word in name.encode_utf16().chain(std::iter::once(0)) {
            names.extend_from_slice(&word.to_le_bytes());
        }
    }
    header.push(0x11);
    seven_zip_number(&mut header, names.len() as u64);
    header.extend_from_slice(&names);
    header.extend_from_slice(&[0, 0]);
    let mut bytes = vec![0; 32];
    bytes[..8].copy_from_slice(b"7z\xbc\xaf\x27\x1c\x00\x04");
    for (_, payload) in entries {
        bytes.extend_from_slice(payload);
    }
    let next = bytes.len();
    bytes.extend_from_slice(&header);
    set_seven_zip_next_header(&mut bytes, next);
    bytes
}

fn seven_zip_number(output: &mut Vec<u8>, value: u64) {
    // The format's full-width representation is legal for every unsigned value.
    output.push(0xff);
    output.extend_from_slice(&value.to_le_bytes());
}

fn fixture_crc(bytes: &[u8]) -> u32 {
    let mut crc = flate2::Crc::new();
    crc.update(bytes);
    crc.sum()
}

fn set_seven_zip_next_header(bytes: &mut [u8], next: usize) {
    let size = bytes.len() - next;
    let crc = fixture_crc(&bytes[next..]);
    bytes[12..20].copy_from_slice(&((next - 32) as u64).to_le_bytes());
    bytes[20..28].copy_from_slice(&(size as u64).to_le_bytes());
    bytes[28..32].copy_from_slice(&crc.to_le_bytes());
    let crc = fixture_crc(&bytes[12..32]);
    bytes[8..12].copy_from_slice(&crc.to_le_bytes());
}

fn seven_zip_copy_encoded_header(mut bytes: Vec<u8>, wrong_packed_crc: bool) -> Vec<u8> {
    let original_next = 32 + u64::from_le_bytes(bytes[12..20].try_into().unwrap()) as usize;
    let size = bytes.len() - original_next;
    let crc = fixture_crc(&bytes[original_next..]) ^ u32::from(wrong_packed_crc);
    let mut header = vec![0x17, 0x06];
    seven_zip_number(&mut header, (original_next - 32) as u64);
    seven_zip_number(&mut header, 1);
    header.push(0x09);
    seven_zip_number(&mut header, size as u64);
    header.extend_from_slice(&[0x0a, 1]);
    header.extend_from_slice(&crc.to_le_bytes());
    header.extend_from_slice(&[0, 0x07, 0x0b, 1, 0, 1, 1, 0, 0x0c]);
    seven_zip_number(&mut header, size as u64);
    header.extend_from_slice(&[0, 0]);
    let next = bytes.len();
    bytes.extend_from_slice(&header);
    set_seven_zip_next_header(&mut bytes, next);
    bytes
}

#[test]
fn seven_zip_validates_packed_crc_when_no_unpacked_crc_is_present() {
    let image = gb();
    let entries = [("game.gb", image.as_slice())];
    let valid = seven_zip_with_only_packed_crcs(&entries, &[Some(fixture_crc(&image))]);
    let archive = Archive::read(&mut Cursor::new(&valid), &Password::empty()).unwrap();
    assert!(!archive.blocks[0].has_crc);
    assert!(!archive.files[0].has_crc);
    let contradictory = seven_zip_with_only_packed_crcs(&entries, &[Some(fixture_crc(&image) ^ 1)]);
    let mut damaged_payload = valid.clone();
    damaged_payload[32] ^= 1;
    for encoded in [false, true] {
        let wrap = |bytes| {
            if encoded {
                seven_zip_copy_encoded_header(bytes, false)
            } else {
                bytes
            }
        };
        assert_eq!(
            member(&wrap(valid.clone()), &["gb"], image.len())
                .unwrap()
                .as_ref(),
            image
        );
        for invalid in [&contradictory, &damaged_payload] {
            assert_eq!(
                member(&wrap(invalid.clone()), &["gb"], image.len()),
                Err(ArchiveReadError::Corrupt)
            );
        }
    }
    let corrupt_header_crc = seven_zip_copy_encoded_header(valid, true);
    assert!(matches!(
        Archive::read(&mut Cursor::new(&corrupt_header_crc), &Password::empty()),
        Err(sevenz_rust2::Error::ChecksumVerificationFailed)
    ));
    assert_eq!(
        member(&corrupt_header_crc, &["gb"], image.len()),
        Err(ArchiveReadError::Corrupt)
    );
}

#[test]
fn seekable_seven_zip_reports_an_out_of_range_header_offset_as_corrupt() {
    let cart = gb();
    let simple =
        seven_zip_with_only_packed_crcs(&[("game.gb", &cart)], &[Some(fixture_crc(&cart))]);
    let mut encoded = seven_zip_copy_encoded_header(simple, false);
    let header = 32 + u64::from_le_bytes(encoded[12..20].try_into().unwrap()) as usize;
    encoded[header + 3..header + 11].copy_from_slice(&(i64::MAX as u64 + 1).to_le_bytes());
    set_seven_zip_next_header(&mut encoded, header);
    let mut file = tempfile::tempfile().unwrap();
    file.write_all(&encoded).unwrap();
    assert!(matches!(
        seekable_cartridge_image(file, CartridgeSystem::GameBoy, ArchiveReadLimits::default()),
        Ok(Err(ArchiveReadError::Corrupt))
    ));
}

#[test]
fn seven_zip_packed_crc_validation_only_visits_the_selected_block() {
    let image = gb();
    let unrelated = b"unrelated independent block";
    let entries = [
        ("game.gb", image.as_slice()),
        ("other.gba", unrelated.as_slice()),
    ];
    let bytes = seven_zip_with_only_packed_crcs(
        &entries,
        &[Some(fixture_crc(&image)), Some(fixture_crc(unrelated) ^ 1)],
    );
    assert_eq!(
        member(&bytes, &["gb"], image.len()).unwrap().as_ref(),
        image
    );
    assert_eq!(
        member(&bytes, &["gba"], image.len()),
        Err(ArchiveReadError::Corrupt)
    );
    let optional = seven_zip_with_only_packed_crcs(&entries, &[None, Some(fixture_crc(unrelated))]);
    assert_eq!(
        member(&optional, &["gb"], image.len()).unwrap().as_ref(),
        image
    );
}

#[test]
fn seven_zip_entry_limit_precedes_file_table_allocation_and_name_parsing() {
    let mut oversized = vec![0; 32];
    oversized[..8].copy_from_slice(b"7z\xbc\xaf\x27\x1c\x00\x04");
    oversized.extend_from_slice(&[0x01, 0x05]); // Raw Header, FilesInfo.
    seven_zip_number(&mut oversized, 200_000);
    // Enough bounded header bytes to pass the upstream count/input check, but
    // intentionally malformed name metadata that must never be parsed here.
    oversized.extend_from_slice(&[0x11, 0xff]);
    oversized.resize(32 + 200_032, 0);
    set_seven_zip_next_header(&mut oversized, 32);
    let limits = ArchiveReadLimits {
        entries: 1,
        ..Default::default()
    };
    for bytes in [
        oversized.clone(),
        seven_zip_copy_encoded_header(oversized, false),
    ] {
        assert!(matches!(
            Archive::read_with_memory_and_entry_limit(
                &mut Cursor::new(&bytes),
                &Password::empty(),
                64 * 1024,
                1,
            ),
            Err(sevenz_rust2::Error::EntryLimitExceeded {
                max: 1,
                actual: 200_000,
            })
        ));
        assert_eq!(
            member_with_limits(&bytes, &["gb"], 32, limits),
            Err(ArchiveReadError::ResourceLimit {
                resource: ArchiveResource::Entries,
                limit: 1,
            })
        );
    }

    let image = gb();
    let valid = seven_zip(
        &[("game.gb", &image), ("readme.txt", b"two files")],
        EncoderMethod::LZMA2,
        false,
    );
    assert_eq!(
        member_with_limits(&valid, &["gb"], image.len(), limits),
        Err(ArchiveReadError::ResourceLimit {
            resource: ArchiveResource::Entries,
            limit: 1,
        })
    );
    assert_eq!(
        member_with_limits(
            &valid,
            &["gb"],
            image.len(),
            ArchiveReadLimits {
                entries: 2,
                ..limits
            },
        )
        .unwrap()
        .as_ref(),
        image
    );
}

#[test]
fn seven_zip_finishes_the_selected_block_and_reports_work_and_memory_limits() {
    let image = gb();
    let prefix = b"prefix";
    let tail = b"tail that must be verified";
    let entries = [
        ("before.txt", prefix.as_slice()),
        ("game.gb", image.as_slice()),
        ("after.txt", tail.as_slice()),
    ];
    let bytes = seven_zip(&entries, EncoderMethod::COPY, true);
    let mut corrupted_tail = bytes.clone();
    corrupted_tail[32 + prefix.len() + image.len()] ^= 1;
    assert_eq!(
        member(&corrupted_tail, &["gb"], image.len()),
        Err(ArchiveReadError::Corrupt)
    );

    let limits = ArchiveReadLimits {
        expanded_block_bytes: image.len() as u64,
        ..Default::default()
    };
    assert_eq!(
        member_with_limits(&bytes, &["gb"], image.len(), limits),
        Err(ArchiveReadError::ResourceLimit {
            resource: ArchiveResource::ExpandedBlockBytes,
            limit: image.len() as u64,
        })
    );
    assert_eq!(
        member(&bytes, &["gb"], image.len()).unwrap().as_ref(),
        image
    );

    let compressed = seven_zip(&entries, EncoderMethod::LZMA2, true);
    let limits = ArchiveReadLimits {
        dictionary_memory_bytes: 1024,
        ..Default::default()
    };
    assert_eq!(
        member_with_limits(&compressed, &["gb"], image.len(), limits),
        Err(ArchiveReadError::ResourceLimit {
            resource: ArchiveResource::DictionaryMemory,
            limit: 1024,
        })
    );
    let limits = ArchiveReadLimits {
        metadata_bytes: 16,
        ..Default::default()
    };
    assert_eq!(
        member_with_limits(&compressed, &["gb"], image.len(), limits),
        Err(ArchiveReadError::ResourceLimit {
            resource: ArchiveResource::MetadataBytes,
            limit: 16,
        })
    );
}

#[test]
fn source_budgets_and_nested_archives_have_explicit_results() {
    let bytes = zip(&[("game.gb", b"payload")]);
    let limits = ArchiveReadLimits {
        source_bytes: (bytes.len() - 1) as u64,
        ..Default::default()
    };
    assert_eq!(
        member_with_limits(&bytes, &["gb"], 32, limits),
        Err(ArchiveReadError::ResourceLimit {
            resource: ArchiveResource::SourceBytes,
            limit: limits.source_bytes,
        })
    );
    let nested = zip(&[("nested.gb", &bytes)]);
    assert_eq!(
        member(&nested, &["gb"], nested.len()),
        Err(ArchiveReadError::NestedArchive)
    );
}

// The official Windows Snes9x 1.22.2 core crashes while loading this 32 KiB
// image. Windows emulator sessions need a SNES fixture of 128 KiB or more.
fn snes_lorom() -> Vec<u8> {
    let mut image = vec![0; 0x8000];
    image[..3].copy_from_slice(&[0x78, 0x80, 0xfe]);
    image[0x7fd5] = 0x20;
    image[0x7fd7] = 5;
    image[0x7fdc..0x7fe0].copy_from_slice(&[0x66, 0xfb, 0x99, 0x04]);
    image[0x7ffc..0x7ffe].copy_from_slice(&[0, 0x80]);
    image
}

#[cfg(windows)]
#[tokio::test]
async fn cartridge_identification_refuses_a_substituted_ntfs_folder() {
    let temp = tempfile::tempdir().unwrap();
    let games = library_folder(&temp);
    let alternate = temp.path().join("alternate");
    fs::create_dir(&alternate).unwrap();
    let cartridge = snes_lorom();
    let archive = zip(&[("game.sfc", &cartridge)]);
    for folder in [&games, &alternate] {
        fs::write(folder.join("game.sfc"), &cartridge).unwrap();
        fs::write(folder.join("game.zip"), &archive).unwrap();
    }
    let library = Library::open(temp.path().join("workspace.sqlite3"))
        .await
        .unwrap();
    library.scan(&games).await.unwrap();
    let snapshot = library.snapshot().await.unwrap();
    let raw = snapshot
        .entries
        .iter()
        .find(|entry| entry.file_name == "game.sfc")
        .unwrap();
    let packed = snapshot
        .entries
        .iter()
        .find(|entry| entry.file_name == "game.zip")
        .unwrap();
    let mut read = library.pool.acquire().await.unwrap();
    let source = crate::store::ra_identity::probe_source(&mut read, &raw.id)
        .await
        .unwrap()
        .unwrap();
    drop(read);
    if source.windows_ntfs_identity.is_none() {
        return;
    }

    let saved = library.identify_ra_copy(&raw.id, 3).await.unwrap();
    let original_revision = library.library_overview().await.unwrap().revision;
    let original = temp.path().join("original");
    fs::rename(&games, &original).unwrap();
    fs::rename(&alternate, &games).unwrap();
    for copy in [raw, packed] {
        assert!(matches!(
            library.probe_ra_hash(&copy.id, 3).await,
            Err(crate::Error::RootBindingChanged)
        ));
        assert!(matches!(
            library.identify_ra_copy(&copy.id, 3).await,
            Err(crate::Error::RootBindingChanged)
        ));
    }
    assert_eq!(
        library.library_overview().await.unwrap().revision,
        original_revision
    );
    assert_eq!(
        serde_json::to_value(library.ra_identity(&raw.id, 3).await.unwrap()).unwrap(),
        serde_json::to_value(saved.identity.unwrap()).unwrap()
    );
    assert!(
        library
            .ra_identity(&packed.id, 3)
            .await
            .unwrap()
            .observation
            .is_none()
    );

    fs::rename(&games, &alternate).unwrap();
    fs::rename(&original, &games).unwrap();
    let expected_hash = hash(CartridgeSystem::Snes, &cartridge);
    for copy in [raw, packed] {
        let result = library.identify_ra_copy(&copy.id, 3).await.unwrap();
        assert!(
            matches!(result.probe.result, RaHashStatus::Computed { ra_hash, file_sha256, .. }
            if ra_hash == expected_hash && file_sha256 == copy.sha256)
        );
    }
    for folder in [&games, &alternate] {
        assert_eq!(fs::read(folder.join("game.sfc")).unwrap(), cartridge);
        assert_eq!(fs::read(folder.join("game.zip")).unwrap(), archive);
    }
}

#[tokio::test]
async fn reviewed_super_nintendo_copy_preserves_the_copier_header_and_opens_separately() {
    use crate::{RaPreparation, RaPreparedCopyOpen, RaPreparedCopyOpenRequest};
    use sha2::{Digest, Sha256};

    let temp = tempfile::tempdir().unwrap();
    let games = temp.path().join("games");
    fs::create_dir(&games).unwrap();
    let raw_cartridge = snes_lorom();
    let mut cartridge = vec![0; 512];
    cartridge.extend_from_slice(&raw_cartridge);
    let source = games.join("source.SMC");
    let archive = games.join("hidden.SFC");
    fs::write(&source, &cartridge).unwrap();
    fs::write(&archive, zip(&[("cartridge.sfc", &raw_cartridge)])).unwrap();
    let library = Library::open(temp.path().join("workspace.sqlite3"))
        .await
        .unwrap();
    library.scan(&games).await.unwrap();
    let snapshot = library.snapshot().await.unwrap();
    let selected = snapshot
        .entries
        .iter()
        .find(|entry| entry.file_name == "source.SMC")
        .unwrap();
    let disguised = snapshot
        .entries
        .iter()
        .find(|entry| entry.file_name == "hidden.SFC")
        .unwrap();
    let expected_hash = hash(CartridgeSystem::Snes, &raw_cartridge);
    let capture = temp.path().join("capture.json");
    let listing = serde_json::json!({
        "formatVersion": 1, "systemId": 3, "pageGameId": 99,
        "sourceUrl": "https://retroachievements.org/game/99/hashes",
        "title": "Synthetic Super Nintendo cartridge", "capturedAt": "2026-01-01T00:00:00Z",
        "listedHashCount": 1, "hashes": [{"md5": expected_hash, "labels": []}],
    })
    .to_string();
    fs::write(&capture, &listing).unwrap();
    library.import_ra_capture(&capture).await.unwrap();
    let capture_sha = hex::encode(Sha256::digest(listing.as_bytes()));

    let output = games.join("prepared.sfc");
    let refused = library
        .prepare_reviewed_super_nintendo_copy(
            &disguised.id,
            disguised.sha256.clone(),
            99,
            capture_sha.clone(),
            &output,
        )
        .await
        .unwrap();
    assert!(matches!(
        refused,
        RaPreparation::CopyRejected {
            reason: RaHashStatus::UnsupportedFormat
        }
    ));
    assert!(!output.exists());

    let mut changed = cartridge.clone();
    changed[512 + 256] ^= 1;
    fs::write(&source, changed).unwrap();
    let refused = library
        .prepare_reviewed_super_nintendo_copy(
            &selected.id,
            selected.sha256.clone(),
            99,
            capture_sha.clone(),
            &output,
        )
        .await
        .unwrap();
    assert!(matches!(
        refused,
        RaPreparation::CopyRejected {
            reason: RaHashStatus::CopyChanged
        }
    ));
    assert!(!output.exists());
    fs::write(&source, &cartridge).unwrap();

    let RaPreparation::Prepared { copy } = library
        .prepare_reviewed_super_nintendo_copy(
            &selected.id,
            selected.sha256.clone(),
            99,
            capture_sha.clone(),
            &output,
        )
        .await
        .unwrap()
    else {
        panic!("Expected a verified Super Nintendo copy");
    };
    assert_eq!(copy.ra_hash, expected_hash);
    assert_eq!(copy.output_sha256, selected.sha256);
    assert_eq!(fs::read(&output).unwrap(), cartridge);
    let occupied = library
        .prepare_reviewed_super_nintendo_copy(
            &selected.id,
            selected.sha256.clone(),
            99,
            capture_sha.clone(),
            &output,
        )
        .await
        .unwrap();
    assert!(matches!(occupied, RaPreparation::OutputExists { .. }));
    assert_eq!(fs::read(&output).unwrap(), cartridge);
    let request = || RaPreparedCopyOpenRequest {
        source_copy_id: selected.id.clone(),
        source_sha256: selected.sha256.clone(),
        output: copy.output.clone(),
        output_sha256: copy.output_sha256.clone(),
        output_bytes: u32::try_from(copy.output_bytes).unwrap(),
        ra_hash: copy.ra_hash.clone(),
        system_id: copy.system_id,
        page_game_id: 99,
        listing_capture_sha256: capture_sha.clone(),
    };

    #[cfg(windows)]
    {
        let mut read = library.pool.acquire().await.unwrap();
        let registered = crate::store::ra_identity::probe_source(&mut read, &selected.id)
            .await
            .unwrap()
            .unwrap();
        drop(read);
        if registered.windows_ntfs_identity.is_some() {
            let original = temp.path().join("original");
            let substitute = temp.path().join("substitute");
            fs::rename(&games, &original).unwrap();
            fs::create_dir(&games).unwrap();
            fs::write(&source, &cartridge).unwrap();
            fs::write(&output, &cartridge).unwrap();

            let new_output = games.join("new.sfc");
            assert!(matches!(
                library
                    .prepare_reviewed_super_nintendo_copy(
                        &selected.id,
                        selected.sha256.clone(),
                        99,
                        capture_sha.clone(),
                        &new_output,
                    )
                    .await,
                Err(crate::Error::RootBindingChanged)
            ));
            assert!(!new_output.exists());
            assert!(matches!(
                library.open_desktop_prepared_ra_copy(request()).await,
                Err(crate::Error::RootBindingChanged)
            ));
            // The shared non-desktop SNES route checks the prepared file without rereading the source.
            assert!(matches!(
                library.open_prepared_ra_copy(request()).await,
                Err(crate::Error::RootBindingChanged)
            ));
            assert_eq!(
                serde_json::to_value(library.snapshot().await.unwrap()).unwrap(),
                serde_json::to_value(&snapshot).unwrap()
            );
            fs::rename(&games, &substitute).unwrap();
            fs::rename(&original, &games).unwrap();
            assert_eq!(fs::read(substitute.join("source.SMC")).unwrap(), cartridge);
            assert_eq!(
                fs::read(substitute.join("prepared.sfc")).unwrap(),
                cartridge
            );
        }
    }

    let opened = library.open_prepared_ra_copy(request()).await.unwrap();
    let RaPreparedCopyOpen::Opened { entry } = opened else {
        panic!("Expected the separate Super Nintendo copy to open");
    };
    assert_ne!(entry.id, selected.id);
    assert_eq!(entry.sha256, selected.sha256);
    assert_eq!(fs::read(&source).unwrap(), cartridge);

    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    {
        let launch_path = temp.path().join("cartridge.sfc");
        assert!(matches!(
            library
                .prepare_raw_retroarch_play(&disguised.id, 3, 99, None, &launch_path)
                .await
                .unwrap(),
            RaPreparation::CopyRejected {
                reason: RaHashStatus::UnsupportedFormat
            }
        ));
        let RaPreparation::Prepared { copy } = library
            .prepare_raw_retroarch_play(&selected.id, 3, 99, None, &launch_path)
            .await
            .unwrap()
        else {
            panic!("Expected raw Super Nintendo play preparation");
        };
        assert_eq!(fs::read(&launch_path).unwrap(), cartridge);
        {
            let mut current = library.pool.acquire().await.unwrap();
            Library::observe_current_retroarch_play(&mut current, &copy, true)
                .await
                .unwrap();
        }
        fs::write(
            &capture,
            listing.replace("2026-01-01T00:00:00Z", "2026-01-02T00:00:00Z"),
        )
        .unwrap();
        library.import_ra_capture(&capture).await.unwrap();
        let mut current = library.pool.acquire().await.unwrap();
        assert!(matches!(
            Library::observe_current_retroarch_play(&mut current, &copy, true).await,
            Err(crate::Error::LibraryChanged)
        ));
    }
}

fn mega_drive() -> Vec<u8> {
    let mut image = vec![0; 0x20000];
    image[0x100..0x110].copy_from_slice(b"SEGA MEGA DRIVE ");
    image[0x1a4..0x1a8].copy_from_slice(&0x1ffff_u32.to_be_bytes());
    image[0x1ffff] = 0x37;
    image
}

#[tokio::test]
async fn reviewed_mega_drive_copy_keeps_verified_raw_bytes_and_opens_separately() {
    use crate::{RaPreparation, RaPreparedCopyOpen, RaPreparedCopyOpenRequest};
    use sha2::{Digest, Sha256};

    let temp = tempfile::tempdir().unwrap();
    let games = library_folder(&temp);
    let bytes = mega_drive();
    let source = games.join("source.GEN");
    fs::write(&source, &bytes).unwrap();
    fs::write(games.join("ambiguous.bin"), &bytes).unwrap();
    fs::write(games.join("archive.MD"), zip(&[("cartridge.md", &bytes)])).unwrap();
    let library = Library::open(temp.path().join("workspace.sqlite3"))
        .await
        .unwrap();
    library.scan(&games).await.unwrap();
    let snapshot = library.snapshot().await.unwrap();
    let entry_for = |name| {
        snapshot
            .entries
            .iter()
            .find(|entry| entry.file_name == name)
            .unwrap()
    };
    let selected = entry_for("source.GEN");
    let page_game_id = 99;
    let expected_hash = hash(CartridgeSystem::MegaDrive, &bytes);
    let capture = temp.path().join("capture.json");
    let listing = serde_json::json!({
        "formatVersion": 1, "systemId": 1, "pageGameId": page_game_id,
        "sourceUrl": "https://retroachievements.org/game/99/hashes",
        "title": "Synthetic Mega Drive cartridge", "capturedAt": "2026-01-01T00:00:00Z",
        "listedHashCount": 1, "hashes": [{"md5": expected_hash, "labels": []}],
    })
    .to_string();
    fs::write(&capture, &listing).unwrap();
    library.import_ra_capture(&capture).await.unwrap();
    let capture_sha = hex::encode(Sha256::digest(listing.as_bytes()));

    let output = games.join("prepared.md");
    for name in ["ambiguous.bin", "archive.MD"] {
        let entry = entry_for(name);
        let denied = library
            .prepare_reviewed_mega_drive_copy(
                &entry.id,
                entry.sha256.clone(),
                page_game_id,
                capture_sha.clone(),
                &output,
            )
            .await
            .unwrap();
        assert!(matches!(
            denied,
            RaPreparation::CopyRejected {
                reason: RaHashStatus::UnsupportedFormat
            }
        ));
        assert!(!output.exists());
    }

    let mut changed = bytes.clone();
    changed[0x200] ^= 1;
    fs::write(&source, changed).unwrap();
    let stale = library
        .prepare_reviewed_mega_drive_copy(
            &selected.id,
            selected.sha256.clone(),
            page_game_id,
            capture_sha.clone(),
            &output,
        )
        .await
        .unwrap();
    assert!(matches!(
        stale,
        RaPreparation::CopyRejected {
            reason: RaHashStatus::CopyChanged
        }
    ));
    assert!(!output.exists());
    fs::write(&source, &bytes).unwrap();

    let stale_listing = library
        .prepare_reviewed_mega_drive_copy(
            &selected.id,
            selected.sha256.clone(),
            page_game_id,
            "a".repeat(64),
            &output,
        )
        .await
        .unwrap();
    assert!(matches!(
        stale_listing,
        RaPreparation::ListingUnverified { .. }
    ));
    assert!(!output.exists());

    let RaPreparation::Prepared { copy } = library
        .prepare_reviewed_mega_drive_copy(
            &selected.id,
            selected.sha256.clone(),
            page_game_id,
            capture_sha.clone(),
            &output,
        )
        .await
        .unwrap()
    else {
        panic!("Expected a verified Mega Drive copy");
    };
    assert_eq!(copy.ra_hash, expected_hash);
    assert_eq!(copy.output_sha256, selected.sha256);
    let occupied = library
        .prepare_reviewed_mega_drive_copy(
            &selected.id,
            selected.sha256.clone(),
            page_game_id,
            capture_sha.clone(),
            &output,
        )
        .await
        .unwrap();
    assert!(matches!(occupied, RaPreparation::OutputExists { .. }));
    assert_eq!(fs::read(&output).unwrap(), bytes);

    let RaPreparedCopyOpen::Opened { entry } = library
        .open_prepared_ra_copy(RaPreparedCopyOpenRequest {
            source_copy_id: selected.id.clone(),
            source_sha256: selected.sha256.clone(),
            output,
            output_sha256: copy.output_sha256,
            output_bytes: u32::try_from(copy.output_bytes).unwrap(),
            ra_hash: copy.ra_hash,
            system_id: copy.system_id,
            page_game_id,
            listing_capture_sha256: capture_sha,
        })
        .await
        .unwrap()
    else {
        panic!("Expected the separate .md copy to open");
    };
    assert_ne!(entry.id, selected.id);
    assert_eq!(entry.extension.as_deref(), Some("md"));
    assert_eq!(entry.sha256, selected.sha256);
    assert_eq!(fs::read(source).unwrap(), bytes);
}

fn nintendo64(last_byte: u8) -> Vec<u8> {
    let mut image = vec![0; 32_768];
    image[..4].copy_from_slice(&[0x80, 0x37, 0x12, 0x40]);
    image[32_767] = last_byte;
    image
}

#[tokio::test]
async fn reviewed_raw_nintendo64_copies_keep_byte_order_and_verify_the_opened_suffix() {
    use crate::{RaPreparation, RaPreparedCopyOpen, RaPreparedCopyOpenRequest};
    use sha2::{Digest, Sha256};

    let temp = tempfile::tempdir().unwrap();
    let games = library_folder(&temp);
    let original = nintendo64(0x37);
    let expected_hash = "8d598e04af6e3ae643c06316f4eb2be6";
    let variants = [("z64", 0), ("v64", 1), ("n64", 3)].map(|(suffix, swap)| {
        let bytes = (0..original.len())
            .map(|index| original[index ^ swap])
            .collect::<Vec<_>>();
        let source = games.join(format!("source.{suffix}"));
        fs::write(&source, &bytes).unwrap();
        (suffix, source, bytes)
    });
    let disguised = games.join("archive.n64");
    fs::write(&disguised, zip(&[("cartridge.z64", &original)])).unwrap();
    let library = Library::open(temp.path().join("workspace.sqlite3"))
        .await
        .unwrap();
    library.scan(&games).await.unwrap();
    let snapshot = library.snapshot().await.unwrap();
    let entry_for = |path: &std::path::Path| {
        snapshot
            .entries
            .iter()
            .find(|entry| entry.file_name == path.file_name().unwrap().to_str().unwrap())
            .unwrap()
    };
    let capture = temp.path().join("capture.json");
    let listing = serde_json::json!({
        "formatVersion": 1, "systemId": 2, "pageGameId": 99,
        "sourceUrl": "https://retroachievements.org/game/99/hashes",
        "title": "Synthetic Nintendo 64 cartridge", "capturedAt": "2026-01-01T00:00:00Z",
        "listedHashCount": 1, "hashes": [{"md5": expected_hash, "labels": []}],
    })
    .to_string();
    fs::write(&capture, &listing).unwrap();
    library.import_ra_capture(&capture).await.unwrap();
    let capture_sha = hex::encode(Sha256::digest(listing.as_bytes()));

    let archive = entry_for(&disguised);
    let denied_path = games.join("denied.z64");
    let denied = library
        .prepare_reviewed_nintendo_64_copy(
            &archive.id,
            archive.sha256.clone(),
            99,
            capture_sha.clone(),
            &denied_path,
        )
        .await
        .unwrap();
    assert!(matches!(
        denied,
        RaPreparation::CopyRejected {
            reason: RaHashStatus::UnsupportedFormat
        }
    ));
    let (_, source, bytes) = &variants[0];
    let selected = entry_for(source);
    let mut mutated = bytes.clone();
    mutated[0x2200] ^= 1;
    fs::write(source, mutated).unwrap();
    let changed = library
        .prepare_reviewed_nintendo_64_copy(
            &selected.id,
            selected.sha256.clone(),
            99,
            capture_sha.clone(),
            &denied_path,
        )
        .await
        .unwrap();
    assert!(matches!(
        changed,
        RaPreparation::CopyRejected {
            reason: RaHashStatus::CopyChanged
        }
    ));
    fs::write(source, bytes).unwrap();
    assert!(!denied_path.exists());

    for (suffix, source, bytes) in variants {
        let selected = entry_for(&source);
        let wrong_suffix = if suffix == "z64" { "n64" } else { "z64" };
        let wrong_path = games.join(format!("wrong-{suffix}.{wrong_suffix}"));
        let wrong = library
            .prepare_reviewed_nintendo_64_copy(
                &selected.id,
                selected.sha256.clone(),
                99,
                capture_sha.clone(),
                &wrong_path,
            )
            .await
            .unwrap();
        assert!(
            matches!(wrong, RaPreparation::InvalidOutputExtension { expected } if expected == suffix)
        );
        assert!(!wrong_path.exists());

        let output = games.join(format!("prepared.{suffix}"));
        let RaPreparation::Prepared { copy } = library
            .prepare_reviewed_nintendo_64_copy(
                &selected.id,
                selected.sha256.clone(),
                99,
                capture_sha.clone(),
                &output,
            )
            .await
            .unwrap()
        else {
            panic!("Expected verified .{suffix} copy");
        };
        assert_eq!(copy.ra_hash, expected_hash);
        assert_eq!(copy.output_sha256, selected.sha256);
        let occupied = library
            .prepare_reviewed_nintendo_64_copy(
                &selected.id,
                selected.sha256.clone(),
                99,
                capture_sha.clone(),
                &output,
            )
            .await
            .unwrap();
        assert!(matches!(occupied, RaPreparation::OutputExists { .. }));
        assert_eq!(fs::read(&output).unwrap(), bytes);

        let open_request = |path| RaPreparedCopyOpenRequest {
            source_copy_id: selected.id.clone(),
            source_sha256: selected.sha256.clone(),
            output: path,
            output_sha256: copy.output_sha256.clone(),
            output_bytes: u32::try_from(copy.output_bytes).unwrap(),
            ra_hash: copy.ra_hash.clone(),
            system_id: copy.system_id,
            page_game_id: 99,
            listing_capture_sha256: capture_sha.clone(),
        };
        fs::write(&wrong_path, &bytes).unwrap();
        let wrong_open = library
            .open_prepared_ra_copy(open_request(wrong_path))
            .await
            .unwrap();
        assert!(matches!(wrong_open, RaPreparedCopyOpen::OutputChanged));
        let RaPreparedCopyOpen::Opened { entry } = library
            .open_prepared_ra_copy(open_request(output))
            .await
            .unwrap()
        else {
            panic!("Expected the separate .{suffix} copy to open");
        };
        assert_ne!(entry.id, selected.id);
        assert_eq!(entry.extension.as_deref(), Some(suffix));
        assert_eq!(entry.sha256, selected.sha256);
        assert_eq!(fs::read(source).unwrap(), bytes);
    }
}

#[test]
fn nintendo64_requires_a_complete_aligned_cartridge_boot_region() {
    let cartridge = CartridgeSystem::Nintendo64;
    let image = nintendo64(0x37);
    assert_eq!(
        cartridge.hash(&image[..0xffc]),
        Err(CartridgeHashError::MalformedImage)
    );
    assert_eq!(
        cartridge.hash(&image[..image.len() - 1]),
        Err(CartridgeHashError::UnsupportedFormat)
    );
    assert_eq!(
        super::image(cartridge, &zip(&[("wrong-system.ndd", &image)])),
        Err(ArchiveReadError::NoMatchingMember)
    );
    let mut disk = image;
    disk[..4].copy_from_slice(&[0xe8, 0, 0, 0]);
    assert_eq!(
        cartridge.hash(&disk),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

#[tokio::test]
async fn nintendo64_archives_hash_all_cartridge_orders_and_preserve_prepared_bytes() {
    let temp = tempfile::tempdir().unwrap();
    let games = temp.path().join("games");
    fs::create_dir(&games).unwrap();
    let n64 = CartridgeSystem::Nintendo64;
    let original = nintendo64(0x37);
    let expected = "8d598e04af6e3ae643c06316f4eb2be6";
    let library = Library::open(temp.path().join("library.sqlite3"))
        .await
        .unwrap();
    let capture = temp.path().join("capture.json");
    let listing = serde_json::json!({
        "formatVersion": 1, "systemId": 2, "pageGameId": 99,
        "sourceUrl": "https://retroachievements.org/game/99/hashes",
        "title": "Synthetic cartridge", "capturedAt": "2026-01-01T00:00:00Z",
        "listedHashCount": 1, "hashes": [{"md5": expected, "labels": ["synthetic"]}]
    });
    fs::write(&capture, listing.to_string()).unwrap();
    library.import_ra_capture(&capture).await.unwrap();

    for (extension, group) in [("v64", 2), ("n64", 4)] {
        let mut swapped = original.clone();
        for chunk in swapped.chunks_exact_mut(group) {
            chunk.reverse();
        }
        let member = format!("cartridge.{extension}");
        let entries = [(member.as_str(), swapped.as_slice())];
        let ambiguous = zip(&[("first.z64", &original), (member.as_str(), &swapped)]);
        assert_eq!(
            super::image(n64, &ambiguous),
            Err(ArchiveReadError::AmbiguousMembers)
        );
        let versions = [
            (member.clone(), swapped.clone()),
            (format!("{extension}.zip"), zip(&entries)),
            (
                format!("{extension}.7z"),
                seven_zip(&entries, EncoderMethod::LZMA2, false),
            ),
            (format!("{extension}.gz"), gzip(&swapped)),
        ];
        for (name, bytes) in &versions {
            fs::write(games.join(name), bytes).unwrap();
        }
        library.scan(&games).await.unwrap();
        let inventory = library.snapshot().await.unwrap();
        for (name, bytes) in versions {
            let entry = inventory
                .entries
                .iter()
                .find(|entry| entry.file_name == name)
                .unwrap();
            let proof = library.identify_ra_copy(&entry.id, 2).await.unwrap();
            let RaHashStatus::Computed {
                ra_hash,
                file_sha256,
                reader_version,
                ..
            } = proof.probe.result
            else {
                panic!("Expected a known cartridge for {name}");
            };
            assert_eq!(ra_hash, expected);
            assert_eq!(file_sha256, entry.sha256);
            assert_eq!(reader_version, n64.reader_version());
            let wrong = temp.path().join("wrong.z64");
            assert!(matches!(
                library.prepare_ra_copy(&entry.id, 2, 99, &wrong).await.unwrap(),
                crate::RaPreparation::InvalidOutputExtension { expected } if expected == extension
            ));
            assert!(!wrong.exists());
            let output = temp.path().join(format!("{name}.prepared.{extension}"));
            let prepared = library
                .prepare_ra_copy(&entry.id, 2, 99, &output)
                .await
                .unwrap();
            let crate::RaPreparation::Prepared { copy } = prepared else {
                panic!("Expected a prepared cartridge for {name}");
            };
            assert_eq!(copy.reader_version, n64.reader_version());
            assert_eq!(copy.source_sha256, file_sha256);
            assert_eq!(fs::read(output).unwrap(), swapped);
            assert_eq!(fs::read(games.join(name)).unwrap(), bytes);
        }
    }

    let entry = library
        .snapshot()
        .await
        .unwrap()
        .entries
        .into_iter()
        .find(|entry| entry.file_name == "v64.zip")
        .unwrap();
    sqlx::query("UPDATE ra_copy_hash_observations SET reader_version = ? WHERE copy_id = ?")
        .bind(CartridgeSystem::Nes.reader_version())
        .bind(&entry.id)
        .execute(&library.pool)
        .await
        .unwrap();
    let stale = library.ra_identity(&entry.id, 2).await.unwrap();
    assert!(matches!(stale.state, crate::RaIdentityState::ReaderChanged));
    assert_eq!(stale.observation.unwrap().ra_hash, expected);
    let refreshed = library.identify_ra_copy(&entry.id, 2).await.unwrap();
    assert!(matches!(
        refreshed.identity.unwrap().state,
        crate::RaIdentityState::ListedCompatible { .. }
    ));
    let unknown = temp.path().join("prepared.rom");
    assert!(matches!(
        library.prepare_ra_copy(&entry.id, 2, 99, &unknown).await.unwrap(),
        crate::RaPreparation::InvalidOutputExtensions { allowed } if allowed == ["z64", "v64", "n64"]
    ));
    assert!(!unknown.exists());

    let extracted = games.join("extracted.v64");
    let crate::RaPreparation::Prepared { copy } = library
        .prepare_ra_copy(&entry.id, 2, 99, &extracted)
        .await
        .unwrap()
    else {
        panic!("The explicit archive preparation should succeed");
    };
    assert_ne!(copy.source_sha256, copy.output_sha256);
    let request = || crate::RaPreparedCopyOpenRequest {
        source_copy_id: copy.copy_id.clone(),
        source_sha256: copy.source_sha256.clone(),
        output: copy.output.clone(),
        output_sha256: copy.output_sha256.clone(),
        output_bytes: u32::try_from(copy.output_bytes).unwrap(),
        ra_hash: copy.ra_hash.clone(),
        system_id: copy.system_id,
        page_game_id: copy.listing.page_game_id,
        listing_capture_sha256: copy.listing.capture_sha256.clone(),
    };
    assert!(matches!(
        library
            .open_desktop_prepared_ra_copy(request())
            .await
            .unwrap(),
        crate::RaPreparedCopyOpen::OutputChanged
    ));
    assert!(matches!(
        library.open_prepared_ra_copy(request()).await.unwrap(),
        crate::RaPreparedCopyOpen::Opened { entry } if entry.sha256 == copy.output_sha256
    ));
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
    let mut pce = vec![0x5a; 512];
    pce.resize(512 + 16_384, 0);
    *pce.last_mut().unwrap() = 0x37;
    let mut atari2600 = vec![0; 8192];
    *atari2600.last_mut().unwrap() = 0x37;
    let mut atari7800 = vec![0; 128 + 16_384];
    atari7800[0] = 4;
    atari7800[1..10].copy_from_slice(b"ATARI7800");
    atari7800[49..53].copy_from_slice(&16_384_u32.to_be_bytes());
    *atari7800.last_mut().unwrap() = 0x37;
    let mut lynx = vec![0; 64 + 8192];
    lynx[..4].copy_from_slice(b"LYNX");
    lynx[4..6].copy_from_slice(&0x100_u16.to_le_bytes());
    lynx[8..10].copy_from_slice(&1_u16.to_le_bytes());
    *lynx.last_mut().unwrap() = 0x37;
    let mut ngpc = vec![0; 128];
    ngpc[..28].copy_from_slice(b" LICENSED BY SNK CORPORATION");
    ngpc[0x1c..0x20].copy_from_slice(&0x20_0040_u32.to_le_bytes());
    ngpc[0x23] = 0x10;
    ngpc[127] = 0x37;
    let mut virtual_boy = vec![0; 256];
    virtual_boy[0] = 0x53;
    virtual_boy[255] = 0x37;
    let mut wonderswan = vec![0; 128 * 1024];
    wonderswan[0] = 0x50;
    let footer = wonderswan.last_chunk_mut::<16>().unwrap();
    footer[..5].copy_from_slice(&[0xea, 0, 0, 0, 0xfc]);
    footer[7] = 1;
    footer[15] = 0x37;
    let vectrex =
        b"g GCE 2026\x80\xfd\x0d\xf8\x50\x20\xd0FIRST\x80\xfa\x30\xd8\xc1SECOND\x80\0\x12\x39"
            .to_vec();
    let mut colecovision = vec![0; 107];
    colecovision[..2].copy_from_slice(&[0x55, 0xaa]);
    colecovision[10..12].copy_from_slice(&0x8024_u16.to_le_bytes());
    colecovision[0x24] = 0xc9;
    colecovision[106] = 0x37;
    let mut pokemon_mini = vec![0; 0x21d0 + 17];
    pokemon_mini[0x2100..0x2102].copy_from_slice(b"MN");
    pokemon_mini[0x21a4..0x21ac].copy_from_slice(b"NINTENDO");
    *pokemon_mini.last_mut().unwrap() = 0x37;
    let mut supervision = vec![0; 512 * 1024];
    supervision[..2].copy_from_slice(&[0xea, 0x37]);
    let supervision_vectors = supervision.last_chunk_mut::<4>().unwrap();
    supervision_vectors[..2].copy_from_slice(&0x8000_u16.to_le_bytes());
    let mut mega_duck = vec![0; 10923];
    mega_duck[..3].copy_from_slice(&[0xc3, 0, 1]);
    mega_duck[0x100] = 0xc9;
    *mega_duck.last_mut().unwrap() = 0x57;
    let mut odyssey2 = vec![0; 3 * 1024];
    odyssey2[..4].copy_from_slice(&[0x04, 0x20, 0x04, 0x22]);
    *odyssey2.last_mut().unwrap() = 0xb9;
    let mut channel_f = vec![0; 2305];
    channel_f[..3].copy_from_slice(&[0x55, 0x2b, 0x1a]);
    *channel_f.last_mut().unwrap() = 0xcf;
    let mut intellivision = vec![0; 569];
    intellivision[..7].copy_from_slice(&[0xa8, 1, 0xfe, 0x50, 0x50, 0, 0x51]);
    intellivision[517..519].copy_from_slice(&[0xb1, 0x94]);
    intellivision[567..].copy_from_slice(&[0xdf, 0x9d]);
    let wasm4 = b"\0asm\x01\0\0\0\x01\x04\x01\x60\0\0\x03\x02\x01\0\x07\x0a\x01\x06update\0\0\x0a\x04\x01\x02\0\x0b\0\x04\x01xYZ".to_vec();
    let mut uzebox = vec![0; 512];
    uzebox[..12].copy_from_slice(b"UZEBOX\x01\0\x04\0\0\0");
    uzebox[0x14e..0x152].copy_from_slice(&[0x0f, 0x6b, 0x14, 0x28]);
    uzebox[0x195..0x199].copy_from_slice(&3_u32.to_le_bytes());
    uzebox.extend_from_slice(&[0, 0xc0, 0xff, 0xcf]);
    uzebox.resize(512 + 60 * 1024, 0xff);
    uzebox.extend_from_slice(b"abc");
    let mut arcadia = vec![0; 3907];
    arcadia[..3].copy_from_slice(&[0x1f, 0, 4]);
    *arcadia.last_mut().unwrap() = 0x73;
    let mut interton = vec![0; 601];
    interton[..3].copy_from_slice(&[0x1f, 0, 4]);
    *interton.last_mut().unwrap() = 0x74;
    let mut famicom_disk = vec![0; 16 + 65_500];
    famicom_disk[..5].copy_from_slice(b"FDS\x1a\x01");
    famicom_disk[16..31].copy_from_slice(b"\x01*NINTENDO-HVC*");
    *famicom_disk.last_mut().unwrap() = 0x81;
    let mut jaguar = vec![0; 0x2002];
    jaguar[0x400..0x408].copy_from_slice(&[4, 4, 4, 4, 0, 0x80, 0x20, 0]);
    jaguar[0x2000..].copy_from_slice(&[0x60, 0xfe]);
    let (nds, dsi) = nintendo_ds_images();
    let mut sg1000 = vec![0; 48 * 1024];
    sg1000[0] = 0x53;
    *sg1000.last_mut().unwrap() = 0x37;
    let mut sms = vec![0; 0x8000];
    sms[0] = 0x37;
    sms[0x7ff0..0x7ff8].copy_from_slice(b"TMR SEGA");
    sms[0x7fff] = 0x4c;
    let mut game_gear = sms.clone();
    game_gear[0x7fff] = 0x6c;
    let mut sega32x = vec![0; 8192];
    sega32x[0x100..0x109].copy_from_slice(b"SEGA 32X ");
    sega32x[0x3d4..0x3d8].copy_from_slice(&0x800_u32.to_be_bytes());
    sega32x[0x3dc..0x3e0].copy_from_slice(&512_u32.to_be_bytes());
    *sega32x.last_mut().unwrap() = 0x37;
    let mut neo_geo = vec![0; 4096];
    neo_geo[..4].copy_from_slice(b"NEO\x01");
    neo_geo[4..8].copy_from_slice(&16_u32.to_le_bytes());
    neo_geo[24..28].copy_from_slice(&16_u32.to_le_bytes());
    neo_geo.extend_from_slice(b"Neo Geo program, tiles and sound");
    let mut msx = vec![0; 16];
    msx[..4].copy_from_slice(b"AB\x10\x40");
    msx.extend_from_slice(b"MSX synthetic ROM");
    let mut cpc_disk = vec![0; 768];
    cpc_disk[..34].copy_from_slice(b"EXTENDED CPC DSK File\r\nDisk-Info\r\n");
    cpc_disk[0x30..0x36].copy_from_slice(&[2, 1, 0, 0, 2, 0]);
    cpc_disk[0x100..0x10c].copy_from_slice(b"Track-Info\r\n");
    cpc_disk[0x115] = 1;
    cpc_disk[0x11e] = 128;
    cpc_disk[0x200] = 0xa5;
    let mut pc88_disk = vec![0; 0x340];
    pc88_disk[..4].copy_from_slice(b"Test");
    pc88_disk[0x1c..0x20].copy_from_slice(&0x340_u32.to_le_bytes());
    pc88_disk[0x20..0x24].copy_from_slice(&0x2b0_u32.to_le_bytes());
    pc88_disk[0x2b2] = 1;
    pc88_disk[0x2b4] = 1;
    pc88_disk[0x2be] = 128;
    pc88_disk[0x33f] = 0xa5;
    let cases = [
        (
            47,
            "nested/game.D88",
            pc88_disk,
            "63a8693f48dfa89ff46f77f0e7ff7b31",
        ),
        (
            37,
            "nested/game.DSK",
            cpc_disk,
            "3d78e06bacfa8998daa51cf184471dbe",
        ),
        (
            29,
            "nested/game.MX2",
            msx,
            "2450b0046e2c3717764a00735fe49e5f",
        ),
        (
            27,
            "nested/game.NEO",
            neo_geo,
            "b845fd32cf7d8c0e8fd012cf184215a8",
        ),
        (
            71,
            "nested/game.HEX",
            b":040000000C9400005C\r\n:00000001FF".to_vec(),
            "3fc711420a7380c5b4fe29627d90df6e",
        ),
        (
            18,
            "nested/fixture.NDS",
            nds,
            "711438ce9622f0c8931f6759bc342349",
        ),
        (
            78,
            "nested/fixture.DSI",
            dsi,
            "74f7359b7aaf96d49263ee6fdcf13608",
        ),
        (
            17,
            "nested/fixture.J64",
            jaguar,
            "6c40ea77621e4d8910adcc8befd754a0",
        ),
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
        (
            8,
            "nested/fixture.PCE",
            pce,
            "2d1097ba543b867831ec3f5d27e77082",
        ),
        (
            10,
            "nested/fixture.32X",
            sega32x,
            "d5818f4a56dca8adf5db6c7e0f0c892e",
        ),
        (
            11,
            "nested/fixture.SMS",
            sms,
            "db5403050c176b2fdd42bd3e866a5d3f",
        ),
        (
            13,
            "nested/fixture.LNX",
            lynx,
            "fe3e7bed36541ddb0458a75a8e923063",
        ),
        (
            14,
            "nested/fixture.NGPC",
            ngpc,
            "4ffbb83e982490c518c16b849abd906a",
        ),
        (
            15,
            "nested/fixture.GG",
            game_gear,
            "b41129fe747ad9fbec7e4d3434cf9ba5",
        ),
        (
            24,
            "nested/fixture.MIN",
            pokemon_mini,
            "dd199f2ef9317cf96dead84dcd5ccb15",
        ),
        (
            25,
            "nested/fixture.BIN",
            atari2600,
            "fe3e7bed36541ddb0458a75a8e923063",
        ),
        (
            28,
            "nested/fixture.VBOY",
            virtual_boy,
            "1b99837ba8caf204a887a40b44523c0c",
        ),
        (
            33,
            "nested/fixture.SG",
            sg1000,
            "90b763c7bbf9589bd38591e632aca039",
        ),
        (
            44,
            "nested/fixture.CV",
            colecovision,
            "0f757f32a971bddc2018b4de39257f37",
        ),
        (
            46,
            "nested/fixture.BIN",
            vectrex,
            "113a2cea6a91278946b55e240d3f9687",
        ),
        (
            51,
            "nested/fixture.A78",
            atari7800,
            "2d1097ba543b867831ec3f5d27e77082",
        ),
        (
            53,
            "nested/fixture.WSC",
            wonderswan,
            "3af6f40e02941216cef3e5f220df4e92",
        ),
        (
            63,
            "nested/fixture.SV",
            supervision,
            "d122009fd45aa4cd672a5c2a66cec48a",
        ),
        (
            69,
            "nested/fixture.DUCK",
            mega_duck,
            "7f604ee6724b5006e3286d3563a1d144",
        ),
        (
            23,
            "nested/fixture.BIN",
            odyssey2,
            "27623c77ade3363387423bd99d9a2c5e",
        ),
        (
            57,
            "nested/fixture.CHF",
            channel_f,
            "8ed1c9e58a6a3437c3ee0fa300c6bafa",
        ),
        (
            45,
            "nested/fixture.ROM",
            intellivision,
            "03f625cadf5083d97e03ff3cf9ad8212",
        ),
        (
            72,
            "nested/fixture.WASM",
            wasm4,
            "17514d293ab59af5f552cce3619d3569",
        ),
        (
            80,
            "nested/fixture.UZE",
            uzebox,
            "82d2c8e243b1ac396b27336285419bc1",
        ),
        (
            73,
            "nested/fixture.BIN",
            arcadia,
            "1fab51ce1c0cf6a6934c8dfacff60004",
        ),
        (
            74,
            "nested/fixture.BIN",
            interton,
            "dabe7831fed469b74b76ea5d7ddc0cde",
        ),
        (
            75,
            "nested/fixture.TVC",
            vec![2, 9, 0, 9, 1, 0x1f, 9, 3],
            "af4f001b629c269e447d20610a3952f9",
        ),
        (
            81,
            "nested/fixture.FDS",
            famicom_disk,
            "8731e71d72ae03ff24f00ef57eeb9fef",
        ),
    ];
    for (system, name, image, _) in &cases {
        let entries = [
            (*name, image.as_slice()),
            ("readme.txt", b"Synthetic fixture"),
        ];
        let (zip_archive, seven_zip_archive) = if *system == 5 {
            let stored = zip_with_method(&entries, CompressionMethod::Stored);
            assert!(stored.len() > image.len());
            let mut options = Lzma2Options::from_level(1);
            options.set_dictionary_size(32 * 1024 * 1024);
            let compressed = seven_zip_with_configuration(&entries, options.into(), false);
            let limits = ArchiveReadLimits {
                decoded_bytes: 16 * 1024 * 1024,
                ..Default::default()
            };
            assert_eq!(
                image_with_limits(CartridgeSystem::GameBoyAdvance, &compressed, limits),
                Err(ArchiveReadError::ResourceLimit {
                    resource: ArchiveResource::DecodedBytes,
                    limit: 16 * 1024 * 1024,
                })
            );
            (stored, compressed)
        } else {
            (
                zip(&entries),
                seven_zip(&entries[..1], EncoderMethod::LZMA2, false),
            )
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
        if matches!(*system, 18 | 78) {
            let desktop = library
                .identify_desktop_ra_copy(&entry.id, *system)
                .await
                .unwrap();
            assert!(matches!(
                desktop.probe.result,
                RaHashStatus::UnsupportedFormat
            ));
            assert!(desktop.identity.is_none());
            assert_eq!(
                library
                    .ra_identity(&entry.id, *system)
                    .await
                    .unwrap()
                    .observation
                    .unwrap()
                    .ra_hash,
                ra_hash
            );
        }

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

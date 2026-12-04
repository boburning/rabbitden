use super::*;

// All images below are synthetic, with no game or BIOS data. Expected digests
// were calculated independently with Python hashlib.md5 over the bytes that
// pinned rcheevos hashes: NES after its 16-byte header, SNES after any copier
// header, PCE after any copier header, N64 in big-endian order, and the
// unchanged GB/GBC/GBA/Genesis image.
// No result is a catalog or
// emulator-readiness claim.

fn nes_image(prg: usize, chr: usize) -> Vec<u8> {
    let mut image = vec![0; HEADER_BYTES + prg + chr];
    image[..4].copy_from_slice(b"NES\x1a");
    image
}

#[test]
fn concurrent_nintendo64_hashes_keep_each_byte_order_and_input_separate() {
    let jobs = [
        (0x19, "70a0f752b29bb5e15b42407d05a731a3"),
        (0x37, "77cac07224b3095a66e55a3b23d44ac4"),
    ];
    let start = std::sync::Barrier::new(jobs.len() * 3);
    std::thread::scope(|scope| {
        for (last_byte, expected) in jobs {
            for byte_order in [1, 2, 4] {
                let start = &start;
                scope.spawn(move || {
                    // Cross the upstream reader's 64 KiB chunk boundary.
                    let mut image = vec![0; 65_536 + 4];
                    image[..4].copy_from_slice(&[0x80, 0x37, 0x12, 0x40]);
                    *image.last_mut().unwrap() = last_byte;
                    for chunk in image.chunks_exact_mut(byte_order) {
                        chunk.reverse();
                    }
                    let original = image.clone();
                    start.wait();
                    for _ in 0..8 {
                        assert_eq!(hash_nintendo64(&image).as_deref(), Ok(expected));
                    }
                    assert_eq!(image, original);
                });
            }
        }
    });
}

#[test]
fn msx_linear_cartridge_preserves_unpadded_bytes_and_checks_the_init_pointer() {
    let mut image = vec![0; MSX_HEADER_BYTES];
    image[..4].copy_from_slice(b"AB\x10\x40");
    image.extend_from_slice(b"MSX synthetic ROM");

    assert_eq!(
        hash_msx_cartridge(&image).as_deref(),
        Ok("2450b0046e2c3717764a00735fe49e5f")
    );
    assert_eq!(
        hash_msx_cartridge(&image[..MSX_HEADER_BYTES]),
        Err(CartridgeHashError::MalformedImage)
    );
    image[2..4].copy_from_slice(&0x4100_u16.to_le_bytes());
    assert_eq!(
        hash_msx_cartridge(&image),
        Err(CartridgeHashError::MalformedImage)
    );
    image[2..4].copy_from_slice(&0_u16.to_le_bytes());
    assert_eq!(
        hash_msx_cartridge(&image),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

#[test]
fn msx_binary_cassette_validates_one_complete_program_and_hashes_every_byte() {
    let mut image = b"\x1f\xa6\xde\xba\xcc\x13\x7d\x74".to_vec();
    image.extend_from_slice(&[0xd0; 10]);
    image.extend_from_slice(b"GAME  \x1f\xa6\xde\xba\xcc\x13\x7d\x74\x00\xc0\x02\xc0\x00\xc0cas");
    assert_eq!(
        hash_msx_cassette(&image).as_deref(),
        Ok("8b1841adc8ec4935c28a80e773884cf5")
    );
    assert_eq!(
        hash_msx_cassette(&image[..image.len() - 1]),
        Err(CartridgeHashError::MalformedImage)
    );

    let two_programs = [image.as_slice(), image.as_slice()].concat();
    assert_eq!(
        hash_msx_cassette(&two_programs),
        Err(CartridgeHashError::UnsupportedFormat)
    );
    let trailing_bytes = [image.as_slice(), b"extra"].concat();
    assert_eq!(
        hash_msx_cassette(&trailing_bytes),
        Err(CartridgeHashError::MalformedImage)
    );

    let mut invalid_run = image.clone();
    invalid_run[36] = 3;
    assert_eq!(
        hash_msx_cassette(&invalid_run),
        Err(CartridgeHashError::MalformedImage)
    );

    let mut multi_block = image.clone();
    multi_block[34] += MSX_CAS_MARKER.len() as u8;
    multi_block.extend_from_slice(MSX_CAS_MARKER);
    assert_eq!(
        hash_msx_cassette(&multi_block),
        Err(CartridgeHashError::UnsupportedFormat)
    );

    image[8..18].fill(0xd3);
    assert_eq!(
        hash_msx_cassette(&image),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

#[test]
fn msx_ascii_cassette_preserves_all_files_and_checks_each_end_record() {
    let mut first = MSX_CAS_MARKER.to_vec();
    first.extend_from_slice(MSX_CAS_ASCII_TYPE);
    first.extend_from_slice(b"FIRST ");
    first.extend_from_slice(MSX_CAS_MARKER);
    first.extend_from_slice(&[b'A'; MSX_CAS_ASCII_RECORD_BYTES]);
    first.extend_from_slice(MSX_CAS_MARKER);
    first.push(b'Z');
    first.extend_from_slice(&[0x1a; MSX_CAS_ASCII_RECORD_BYTES - 1]);

    let mut second = MSX_CAS_MARKER.to_vec();
    second.extend_from_slice(MSX_CAS_ASCII_TYPE);
    second.extend_from_slice(b"SECOND");
    second.extend_from_slice(MSX_CAS_ASCII_TRAILER);
    second.extend_from_slice(MSX_CAS_MARKER);
    second.push(b'Z');
    second.extend_from_slice(&[0x1a; MSX_CAS_ASCII_RECORD_BYTES - 1]);
    second.extend_from_slice(MSX_CAS_ASCII_TRAILER);

    let tape = [first.as_slice(), second.as_slice()].concat();
    assert_eq!(
        hash_msx_cassette(&tape).as_deref(),
        Ok("50c8e04b3266a25440eecdd41ac6b784")
    );
    let data_end = tape.len() - MSX_CAS_ASCII_TRAILER.len();
    assert_eq!(
        hash_msx_cassette(&tape[..data_end - 1]),
        Err(CartridgeHashError::MalformedImage)
    );
    let mut bad_padding = tape.clone();
    bad_padding[data_end - 1] = b'X';
    assert_eq!(
        hash_msx_cassette(&bad_padding),
        Err(CartridgeHashError::MalformedImage)
    );

    second[MSX_CAS_MARKER.len()..][..MSX_CAS_ASCII_TYPE.len()].fill(0xd0);
    let mixed = [first.as_slice(), second.as_slice()].concat();
    assert_eq!(
        hash_msx_cassette(&mixed),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

#[test]
fn cpc_disk_validates_track_boundaries_and_hashes_both_formats_in_place() {
    let mut disk = vec![0; 768];
    disk[..34].copy_from_slice(b"MV - CPCEMU Disk-File\r\nDisk-Info\r\n");
    disk[0x30..0x34].copy_from_slice(&[1, 1, 0, 2]);
    disk[0x100..0x10c].copy_from_slice(b"Track-Info\r\n");
    disk[0x115] = 1;
    disk[0x200] = 0xa5;

    assert_eq!(
        hash_cpc_disk(&disk).as_deref(),
        Ok("941e4edd2091f65de7b2688b1a7ecbb1")
    );

    disk[..34].copy_from_slice(b"EXTENDED CPC DSK File\r\nDisk-Info\r\n");
    disk[0x30..0x36].copy_from_slice(&[2, 1, 0, 0, 2, 0]);
    disk[0x11e] = 128;
    assert_eq!(
        hash_cpc_disk(&disk).as_deref(),
        Ok("3d78e06bacfa8998daa51cf184471dbe")
    );
    assert_eq!(
        hash_cpc_disk(&disk[..disk.len() - 1]),
        Err(CartridgeHashError::MalformedImage)
    );

    // The declared stored length of this sector exceeds the track body.
    disk[0x11f] = 1;
    assert_eq!(
        hash_cpc_disk(&disk),
        Err(CartridgeHashError::MalformedImage)
    );
    disk[0x11f] = 0;
    disk[0x115] = 30;
    assert_eq!(
        hash_cpc_disk(&disk),
        Err(CartridgeHashError::MalformedImage)
    );
    disk[0x115] = 1;
    disk[0x35] = 2;
    assert_eq!(
        hash_cpc_disk(&disk),
        Err(CartridgeHashError::MalformedImage)
    );
}

#[test]
fn cpc_extended_disk_keeps_rounded_sector_tables_and_complete_offsets() {
    let mut disk = vec![0; 0x100 + 0x200 + 30 * 128];
    disk[..34].copy_from_slice(b"EXTENDED CPC DSK File\r\nDisk-Info\r\n");
    disk[0x30..0x35].copy_from_slice(&[1, 1, 0, 0, 17]);
    disk[0x100..0x10c].copy_from_slice(b"Track-Info\r\n");
    disk[0x115] = 30;
    for sector in 0..30 {
        disk[0x11e + sector * 8] = 128;
    }
    disk[0x300] = 0xa5;
    disk.extend_from_slice(b"Offset-Info\r\n\0\0");
    disk.extend_from_slice(&[0; 2 * 31]);

    assert_eq!(
        hash_cpc_disk(&disk).as_deref(),
        Ok("dec59db27c3500741675a724e08a2b94")
    );
    disk.pop();
    assert_eq!(
        hash_cpc_disk(&disk),
        Err(CartridgeHashError::MalformedImage)
    );
}

#[test]
fn neo_geo_cartridge_hashes_rom_regions_and_requires_the_complete_layout() {
    let payload = b"Neo Geo program, tiles and sound";
    let mut image = vec![0; NEO_GEO_HEADER_BYTES];
    image[..4].copy_from_slice(b"NEO\x01");
    image[4..8].copy_from_slice(&16_u32.to_le_bytes());
    image[24..28].copy_from_slice(&16_u32.to_le_bytes());
    image.extend_from_slice(payload);

    let expected = "b845fd32cf7d8c0e8fd012cf184215a8";
    assert_eq!(hash_neo_geo_cartridge(&image).as_deref(), Ok(expected));
    image[44..48].copy_from_slice(b"Name");
    assert_eq!(hash_neo_geo_cartridge(&image).as_deref(), Ok(expected));
    assert_eq!(
        hash_neo_geo_cartridge(&image[..image.len() - 1]),
        Err(CartridgeHashError::MalformedImage)
    );
    image.push(0);
    assert_eq!(
        hash_neo_geo_cartridge(&image),
        Err(CartridgeHashError::MalformedImage)
    );
    image.pop();
    image[4..8].fill(0);
    image[24..28].copy_from_slice(&32_u32.to_le_bytes());
    assert_eq!(
        hash_neo_geo_cartridge(&image),
        Err(CartridgeHashError::MalformedImage)
    );
    image[3] = 2;
    assert_eq!(
        hash_neo_geo_cartridge(&image),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

#[test]
fn pc_engine_header_normalization_matches_the_known_digest() {
    let mut image = vec![0; 2 * PC_ENGINE_BANK_BYTES];
    *image.last_mut().unwrap() = 0x37;
    let mut headed = vec![0xa5; PC_ENGINE_COPIER_HEADER_BYTES];
    headed.extend_from_slice(&image);
    for cartridge in [&image, &headed] {
        assert_eq!(
            hash_pc_engine(cartridge).as_deref(),
            Ok("2d1097ba543b867831ec3f5d27e77082")
        );
    }
    assert_eq!(
        hash_pc_engine(&headed[..PC_ENGINE_COPIER_HEADER_BYTES]),
        Err(CartridgeHashError::MalformedImage)
    );
    assert_eq!(
        hash_pc_engine(&image[..image.len() - 1]),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

#[test]
fn atari2600_hashes_conventional_cartridge_sizes_verbatim() {
    for (size, expected) in [
        (2048, "2beb5fe27ab9d9a46c780205cd9e0ed5"),
        (4096, "4171791eebab26190c45cb79cc2b790a"),
        (8192, "fe3e7bed36541ddb0458a75a8e923063"),
        (16_384, "2d1097ba543b867831ec3f5d27e77082"),
        (32_768, "7687aee1168a488ffb2fc0e55ff062c7"),
    ] {
        let mut image = vec![0; size];
        image[size - 1] = 0x37;
        assert_eq!(hash_atari2600(&image).as_deref(), Ok(expected));
    }
    assert_eq!(
        hash_atari2600(&vec![0; 8193]),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

#[test]
fn atari7800_hashes_declared_payload_and_refuses_invalid_lengths() {
    let payload_bytes = 16_384_u32;
    let mut image = vec![0; A78_HEADER_BYTES + payload_bytes as usize];
    image[0] = 4;
    image[1..10].copy_from_slice(b"ATARI7800");
    image[49..53].copy_from_slice(&payload_bytes.to_be_bytes());
    *image.last_mut().unwrap() = 0x37;
    let expected = Ok("2d1097ba543b867831ec3f5d27e77082");
    assert_eq!(hash_atari7800(&image).as_deref(), expected);
    image[17..22].copy_from_slice(b"Title");
    assert_eq!(hash_atari7800(&image).as_deref(), expected);
    assert_eq!(
        hash_atari7800(&image[..image.len() - 1]),
        Err(CartridgeHashError::MalformedImage)
    );
    assert_eq!(
        hash_atari7800(&image[..A78_HEADER_BYTES - 1]),
        Err(CartridgeHashError::MalformedImage)
    );
    assert_eq!(
        hash_atari7800(&image[A78_HEADER_BYTES..]),
        Err(CartridgeHashError::UnsupportedFormat)
    );
    image.push(0);
    assert_eq!(
        hash_atari7800(&image),
        Err(CartridgeHashError::MalformedImage)
    );
}

#[test]
fn lynx_hashes_stored_payload_without_padding_the_declared_bank() {
    let mut image = vec![0; LYNX_HEADER_BYTES + 8192];
    image[..4].copy_from_slice(b"LYNX");
    image[4..6].copy_from_slice(&0x100_u16.to_le_bytes());
    image[8..10].copy_from_slice(&1_u16.to_le_bytes());
    *image.last_mut().unwrap() = 0x37;
    let expected = Ok("fe3e7bed36541ddb0458a75a8e923063");
    assert_eq!(hash_lynx(&image).as_deref(), expected);
    image[10..15].copy_from_slice(b"Title");
    assert_eq!(hash_lynx(&image).as_deref(), expected);
    assert_eq!(
        hash_lynx(&image[..LYNX_HEADER_BYTES]),
        Err(CartridgeHashError::MalformedImage)
    );
    assert_eq!(
        hash_lynx(&image[LYNX_HEADER_BYTES..]),
        Err(CartridgeHashError::UnsupportedFormat)
    );
    image[7] = 1;
    assert_eq!(
        hash_lynx(&image),
        Err(CartridgeHashError::UnsupportedFormat)
    );
    image[7] = 0;
    image[59] = 1;
    assert_eq!(
        hash_lynx(&image),
        Err(CartridgeHashError::UnsupportedFormat)
    );
    image[59] = 0;
    image.resize(LYNX_HEADER_BYTES + 0x10001, 0);
    assert_eq!(hash_lynx(&image), Err(CartridgeHashError::MalformedImage));
}

#[test]
fn virtual_boy_hashes_the_entire_image_at_supported_sizes() {
    let largest = 16 * 1024 * 1024;
    let mut image = vec![0; largest * 2];
    image[0] = 0x53;
    image[255] = 0x37;
    image[largest - 1] = 0x61;
    assert_eq!(
        hash_virtual_boy(&image[..256]).as_deref(),
        Ok("1b99837ba8caf204a887a40b44523c0c")
    );
    assert_eq!(
        hash_virtual_boy(&image[..largest]).as_deref(),
        Ok("a076aa34c059937e8163bdd86441af83")
    );
    for length in [0, 128, 257, image.len()] {
        assert_eq!(
            hash_virtual_boy(&image[..length]),
            Err(CartridgeHashError::UnsupportedFormat)
        );
    }
}

#[test]
fn sg1000_hashes_the_complete_linear_cartridge() {
    let mut image = vec![0; 56 * 1024];
    image[0] = 0x53;
    image[48 * 1024 - 1] = 0x37;
    assert_eq!(
        hash_sg1000(&image[..48 * 1024]).as_deref(),
        Ok("90b763c7bbf9589bd38591e632aca039")
    );
    assert!(hash_sg1000(&image[..8 * 1024]).is_ok());
    for length in [0, 4 * 1024, 32 * 1024 + 512, image.len()] {
        assert_eq!(
            hash_sg1000(&image[..length]),
            Err(CartridgeHashError::UnsupportedFormat)
        );
    }
}

#[test]
fn neo_geo_pocket_hashes_both_display_modes_without_changing_the_header() {
    let mut image = [0; 128];
    image[0x1c..0x20].copy_from_slice(&0x20_0040_u32.to_le_bytes());
    image[127] = 0x37;
    for (licence, mode, extension, expected) in [
        (
            b"COPYRIGHT BY SNK CORPORATION",
            0x00,
            "ngp",
            "f317eee606590a7906ab517f05ecdcce",
        ),
        (
            b" LICENSED BY SNK CORPORATION",
            0x10,
            "ngc",
            "4ffbb83e982490c518c16b849abd906a",
        ),
    ] {
        image[..28].copy_from_slice(licence);
        image[0x23] = mode;
        assert_eq!(neo_geo_pocket_cartridge_extension(&image), Some(extension));
        assert_eq!(hash_neo_geo_pocket(&image).as_deref(), Ok(expected));
    }
    image[0x1f] = 0x01;
    assert_eq!(
        hash_neo_geo_pocket(&image).as_deref(),
        Ok("0ebeda359f3905e964be533446c40457")
    );
    assert_eq!(
        hash_neo_geo_pocket(&image[..64]),
        Err(CartridgeHashError::MalformedImage)
    );
    assert_eq!(
        hash_neo_geo_pocket(&image[..32]),
        Err(CartridgeHashError::MalformedImage)
    );
    image[0x1c..0x20].copy_from_slice(&0x80_0000_u32.to_le_bytes());
    assert_eq!(
        hash_neo_geo_pocket(&image),
        Err(CartridgeHashError::MalformedImage)
    );
    let mut banked_image = image.to_vec();
    banked_image.resize(2 * 1024 * 1024 + 1, 0);
    assert!(hash_neo_geo_pocket(&banked_image).is_ok());
    image[0x23] = 0xff;
    assert_eq!(
        hash_neo_geo_pocket(&image),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

#[test]
fn vectrex_hashes_the_complete_image_after_checking_its_title_lines() {
    let image =
        b"g GCE 2026\x80\xfd\x0d\xf8\x50\x20\xd0FIRST\x80\xfa\x30\xd8\xc1SECOND\x80\0\x12\x39";
    assert_eq!(
        hash_vectrex(image).as_deref(),
        Ok("113a2cea6a91278946b55e240d3f9687")
    );
    let mut alternate = *image;
    alternate[22] = 0x81;
    alternate[33] = 0x82;
    assert_eq!(
        hash_vectrex(&alternate).as_deref(),
        Ok("15f91ed5dcdc15edf887bf8ada6265d6")
    );
    alternate[10] = 0;
    assert_eq!(
        hash_vectrex(&alternate),
        Err(CartridgeHashError::MalformedImage)
    );
    alternate[5] = b'X';
    assert_eq!(
        hash_vectrex(&alternate),
        Err(CartridgeHashError::UnsupportedFormat)
    );
    for truncated in [&image[..10], &image[..12], &image[..33], &image[..35]] {
        assert_eq!(
            hash_vectrex(truncated),
            Err(CartridgeHashError::MalformedImage)
        );
    }
    assert_eq!(
        hash_vectrex(&image[5..]),
        Err(CartridgeHashError::UnsupportedFormat)
    );
    let mut larger = image.to_vec();
    larger.resize(MAX_VECTREX_BYTES, 0);
    assert!(hash_vectrex(&larger).is_ok());
    larger.push(0);
    assert_eq!(
        hash_vectrex(&larger),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

#[test]
fn wonderswan_preserves_its_footer_and_requires_the_declared_bank_count() {
    for (bank_count, size_code, mode, extension, expected) in [
        (2, 0, 0, "ws", "6c981d339c8aeb13b35c1e8c00639a06"),
        (2, 0, 1, "wsc", "3af6f40e02941216cef3e5f220df4e92"),
        (48, 5, 1, "wsc", "6cf8e6f61ffb428ab913c3838779b02c"),
    ] {
        let mut image = vec![0; bank_count * WONDERSWAN_ROM_BANK_BYTES];
        image[0] = 0x50;
        let footer = image.last_chunk_mut::<WONDERSWAN_FOOTER_BYTES>().unwrap();
        footer[..5].copy_from_slice(&[0xea, 0, 0, 0, 0xfc]);
        footer[7] = mode;
        footer[10] = size_code;
        footer[15] = 0x37;
        assert_eq!(wonderswan_cartridge_extension(&image), Some(extension));
        assert_eq!(hash_wonderswan(&image).as_deref(), Ok(expected));
        assert_eq!(
            hash_wonderswan(&image[1..]),
            Err(CartridgeHashError::MalformedImage)
        );
        let footer = image.last_chunk_mut::<WONDERSWAN_FOOTER_BYTES>().unwrap();
        footer[10] = 0xff;
        assert_eq!(
            hash_wonderswan(&image),
            Err(CartridgeHashError::UnsupportedFormat)
        );
    }
}

#[test]
fn colecovision_hashes_unpadded_linear_cartridges_with_either_signature() {
    let mut image = vec![0; 107];
    image[10..12].copy_from_slice(&0x8024_u16.to_le_bytes());
    image[0x24] = 0xc9;
    image[106] = 0x37;
    for (signature, expected) in [
        ([0x55, 0xaa], "0f757f32a971bddc2018b4de39257f37"),
        ([0xaa, 0x55], "2c5ee1d8ef3687ea9e28b1b0fe15d155"),
    ] {
        image[..2].copy_from_slice(&signature);
        assert_eq!(hash_colecovision(&image).as_deref(), Ok(expected));
    }
    assert_eq!(
        hash_colecovision(&image[..35]),
        Err(CartridgeHashError::MalformedImage)
    );
    assert_eq!(
        hash_colecovision(&image[..36]),
        Err(CartridgeHashError::MalformedImage)
    );
    image[10..12].copy_from_slice(&0xffff_u16.to_le_bytes());
    assert_eq!(
        hash_colecovision(&image),
        Err(CartridgeHashError::MalformedImage)
    );
    image.resize(MAX_COLECOVISION_LINEAR_BYTES, 0);
    assert!(hash_colecovision(&image).is_ok());
    image.push(0);
    assert_eq!(
        hash_colecovision(&image),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

#[test]
fn pokemon_mini_hashes_the_original_image_without_requiring_an_optional_marker() {
    let mut image = vec![0; POKEMON_MINI_HEADER_END + 17];
    image[0x2100..0x2102].copy_from_slice(b"MN");
    image[0x21a4..0x21ac].copy_from_slice(b"NINTENDO");
    *image.last_mut().unwrap() = 0x37;
    assert_eq!(
        hash_pokemon_mini(&image).as_deref(),
        Ok("dd199f2ef9317cf96dead84dcd5ccb15")
    );
    image[0x2100..0x2102].fill(0);
    assert_eq!(
        hash_pokemon_mini(&image).as_deref(),
        Ok("fd81fbc416f5635a4650f4d935e78f62")
    );
    for length in [POKEMON_MINI_HEADER_END - 1, POKEMON_MINI_HEADER_END] {
        assert_eq!(
            hash_pokemon_mini(&image[..length]),
            Err(CartridgeHashError::MalformedImage)
        );
    }
    image.resize(MAX_POKEMON_MINI_BYTES, 0);
    assert!(hash_pokemon_mini(&image).is_ok());
    image.push(0);
    assert_eq!(
        hash_pokemon_mini(&image),
        Err(CartridgeHashError::UnsupportedFormat)
    );
    image.pop();
    image[0x21a4] = 0;
    assert_eq!(
        hash_pokemon_mini(&image),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

#[test]
fn supervision_hashes_the_whole_rom_when_reset_points_to_a_cartridge_bank() {
    for (banks, expected) in [
        (2, "0ca8c368de6944cda58d415fb6b702b9"),
        (32, "d122009fd45aa4cd672a5c2a66cec48a"),
    ] {
        let size = banks * SUPERVISION_ROM_BANK_BYTES;
        let mut image = vec![0; size];
        image[..2].copy_from_slice(&[0xea, 0x37]);
        image[size - 4..size - 2].copy_from_slice(&0x8000_u16.to_le_bytes());
        assert_eq!(hash_supervision(&image).as_deref(), Ok(expected));
        assert_eq!(
            hash_supervision(&image[1..]),
            Err(CartridgeHashError::UnsupportedFormat)
        );
        image[size - 3] = 0x7f;
        assert_eq!(
            hash_supervision(&image),
            Err(CartridgeHashError::MalformedImage)
        );
    }
    let unknown_size = vec![0; 9 * SUPERVISION_ROM_BANK_BYTES];
    assert_eq!(
        hash_supervision(&unknown_size),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

#[test]
fn mega_duck_hashes_stored_unpadded_rom_bytes() {
    let mut image = vec![0; 10923];
    image[..3].copy_from_slice(&[0xc3, 0, 1]);
    image[0x100] = 0xc9;
    *image.last_mut().unwrap() = 0x57;
    assert_eq!(
        hash_mega_duck(&image).as_deref(),
        Ok("7f604ee6724b5006e3286d3563a1d144")
    );
    assert_eq!(hash_mega_duck(&[]), Err(CartridgeHashError::MalformedImage));
    image.resize(MAX_MEGA_DUCK_CARTRIDGE_BYTES, 0xff);
    assert!(hash_mega_duck(&image).is_ok());
    image.push(0);
    assert_eq!(
        hash_mega_duck(&image),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

#[test]
fn odyssey2_hashes_bank_layouts_without_repacking() {
    let mut image = vec![0; 3 * 1024];
    image[..4].copy_from_slice(&[0x04, 0x20, 0x04, 0x22]);
    *image.last_mut().unwrap() = 0xb9;
    assert_eq!(
        hash_odyssey2(&image).as_deref(),
        Ok("27623c77ade3363387423bd99d9a2c5e")
    );
    image.push(0);
    assert_eq!(
        hash_odyssey2(&image),
        Err(CartridgeHashError::UnsupportedFormat)
    );
    image.resize(1 << 20, 0xff);
    assert!(hash_odyssey2(&image).is_ok());
    image.truncate(48 * 1024);
    assert_eq!(
        hash_odyssey2(&image),
        Err(CartridgeHashError::UnsupportedFormat)
    );
    assert_eq!(
        hash_odyssey2(&[]),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

#[test]
fn channel_f_requires_a_cartridge_marker_and_hashes_unpadded_bytes() {
    let mut image = vec![0; 2305];
    image[..3].copy_from_slice(&[0x55, 0x2b, 0x1a]);
    *image.last_mut().unwrap() = 0xcf;
    assert_eq!(
        hash_channel_f(&image).as_deref(),
        Ok("8ed1c9e58a6a3437c3ee0fa300c6bafa")
    );
    image[0] = 0;
    assert_eq!(
        hash_channel_f(&image),
        Err(CartridgeHashError::MalformedImage)
    );
    assert_eq!(
        hash_channel_f(&[0x55, 0x2b]),
        Err(CartridgeHashError::MalformedImage)
    );
    image[0] = 0x55;
    image.resize(MAX_CHANNEL_F_LINEAR_BYTES, 0xff);
    assert!(hash_channel_f(&image).is_ok());
    image.push(0);
    assert_eq!(
        hash_channel_f(&image),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

#[test]
fn intellivision_hash_keeps_container_data_and_rejects_incomplete_segments() {
    let mut image = vec![0; 571];
    image[..7].copy_from_slice(&[0xa8, 1, 0xfe, 0x50, 0x50, 0, 0x51]);
    image[517..519].copy_from_slice(&[0xb1, 0x94]);
    image[567..].copy_from_slice(&[0xdf, 0x9d, 0, 0x80]);
    assert_eq!(
        hash_intellivision(&image).as_deref(),
        Ok("797c0c20dffdfb8ba1520b976021054b")
    );
    for length in [516, 568] {
        assert_eq!(
            hash_intellivision(&image[..length]),
            Err(CartridgeHashError::MalformedImage)
        );
    }
    image[3] = 0x51;
    assert_eq!(
        hash_intellivision(&image),
        Err(CartridgeHashError::MalformedImage)
    );
}

#[test]
fn wasm4_hash_keeps_custom_sections_and_rejects_short_sections() {
    let image = b"\0asm\x01\0\0\0\x01\x04\x01\x60\0\0\x03\x02\x01\0\x07\x0a\x01\x06update\0\0\x0a\x04\x01\x02\0\x0b\0\x04\x01xYZ";
    assert_eq!(
        hash_wasm4(image).as_deref(),
        Ok("17514d293ab59af5f552cce3619d3569")
    );
    assert_eq!(
        hash_wasm4(&image[..image.len() - 1]),
        Err(CartridgeHashError::MalformedImage)
    );
    let mut invalid = image.to_vec();
    invalid.extend_from_slice(&[0, 0x80, 0x80, 0x80, 0x80, 0x10]);
    assert_eq!(
        hash_wasm4(&invalid),
        Err(CartridgeHashError::MalformedImage)
    );
}

#[test]
fn wasm4_hash_accepts_a_cart_that_draws_with_data_sections_alone() {
    let image = b"\0asm\x01\0\0\0\x02\x10\x01\x03env\x06memory\x02\x01\x01\x01\x0b\x0e\x02\0\x41\x1f\x0b\x01\x01\0\x41\xa0\x01\x0b\x01\xff";
    assert_eq!(
        hash_wasm4(image).as_deref(),
        Ok("4a00c897407a33feaa23ba42d399749d")
    );
}

#[test]
fn uzebox_requires_a_complete_program_and_preserves_appended_data() {
    let mut image = vec![0; 512];
    image[..12].copy_from_slice(b"UZEBOX\x01\0\x04\0\0\0");
    image[0x14e..0x152].copy_from_slice(&[0x0f, 0x6b, 0x14, 0x28]);
    image.extend_from_slice(&[0, 0xc0, 0xff, 0xcf]);
    assert_eq!(
        hash_uzebox(&image).as_deref(),
        Ok("1d19ac8286563abf7688f6afb76f3a52")
    );
    image[0x195..0x199].copy_from_slice(&3_u32.to_le_bytes());
    assert_eq!(hash_uzebox(&image), Err(CartridgeHashError::MalformedImage));
    image.resize(512 + 60 * 1024, 0xff);
    image.extend_from_slice(b"abc");
    assert_eq!(
        hash_uzebox(&image).as_deref(),
        Ok("82d2c8e243b1ac396b27336285419bc1")
    );
    assert_eq!(
        hash_uzebox(&image[..image.len() - 1]),
        Err(CartridgeHashError::MalformedImage)
    );
}

#[test]
fn arcadia_2001_hashes_the_unpadded_cartridge_bytes() {
    let mut image = vec![0; 3907];
    image[..3].copy_from_slice(&[0x1f, 0, 4]);
    *image.last_mut().unwrap() = 0x73;
    assert_eq!(
        hash_arcadia_2001(&image).as_deref(),
        Ok("1fab51ce1c0cf6a6934c8dfacff60004")
    );
    assert_eq!(
        hash_arcadia_2001(&[]),
        Err(CartridgeHashError::MalformedImage)
    );
    image.resize(MAX_ARCADIA_2001_ROM_BYTES, 0xff);
    assert!(hash_arcadia_2001(&image).is_ok());
    image.push(0);
    assert_eq!(
        hash_arcadia_2001(&image),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

#[test]
fn interton_vc4000_hashes_the_unpadded_cartridge_bytes() {
    let mut image = vec![0; 601];
    image[..3].copy_from_slice(&[0x1f, 0, 4]);
    *image.last_mut().unwrap() = 0x74;
    assert_eq!(
        hash_interton_vc4000(&image).as_deref(),
        Ok("dabe7831fed469b74b76ea5d7ddc0cde")
    );
    assert_eq!(
        hash_interton_vc4000(&[]),
        Err(CartridgeHashError::MalformedImage)
    );
    image.resize(MAX_INTERTON_VC4000_ROM_BYTES, 0xff);
    assert!(hash_interton_vc4000(&image).is_ok());
    image.push(0);
    assert_eq!(
        hash_interton_vc4000(&image),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

#[test]
fn atari_jaguar_hashes_the_native_cartridge_with_its_header() {
    let mut cart = vec![0; 0x2002];
    cart[0x400..0x408].copy_from_slice(&[4, 4, 4, 4, 0, 0x80, 0x20, 0]);
    cart[0x2000..].copy_from_slice(&[0x60, 0xfe]);
    assert_eq!(
        hash_atari_jaguar(&cart).as_deref(),
        Ok("6c40ea77621e4d8910adcc8befd754a0")
    );
    assert_eq!(
        hash_atari_jaguar(&cart[..0x2001]),
        Err(CartridgeHashError::MalformedImage)
    );
    cart[0x407] = 1;
    assert_eq!(
        hash_atari_jaguar(&cart),
        Err(CartridgeHashError::MalformedImage)
    );
    cart[0x407] = 0;
    cart[..2].copy_from_slice(&[0x60, 0x1b]);
    assert_eq!(
        hash_atari_jaguar(&cart),
        Err(CartridgeHashError::UnsupportedFormat)
    );
    assert_eq!(
        hash_atari_jaguar(&vec![0; 1024 * 1024]),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

#[test]
fn atari_jaguar_accepts_low_cart_entries_and_rejects_copier_prefixes() {
    let mut cart = vec![0; 1024 * 1024];
    let vectors = [4, 4, 4, 4, 0, 0x80, 1, 0];
    cart[0x100..0x102].copy_from_slice(&[0x60, 0xfe]);
    cart[0x200..0x208].copy_from_slice(&vectors);
    cart[0x400..0x408].copy_from_slice(&vectors);
    assert!(hash_atari_jaguar(&cart).is_ok());

    let mut prefixed = vec![0; 512];
    prefixed.extend_from_slice(&cart);
    assert_eq!(
        hash_atari_jaguar(&prefixed),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

#[test]
fn elektor_tvc_hashes_its_header_and_bounds_the_load_range() {
    let image = [2, 9, 0, 9, 1, 0x1f, 9, 3];
    assert_eq!(
        hash_elektor_tvc(&image).as_deref(),
        Ok("af4f001b629c269e447d20610a3952f9")
    );
    for bad in [
        &image[..5],
        &[2, 0x7f, 0xff, 9, 0, 1, 2],
        &[2, 9, 0, 0x80, 0, 1],
    ] {
        assert_eq!(
            hash_elektor_tvc(bad),
            Err(CartridgeHashError::MalformedImage)
        );
    }
    assert!(hash_elektor_tvc(&[2, 0x7f, 0xff, 0x7f, 0xff, 1]).is_ok());
}

#[test]
fn famicom_disk_hash_omits_the_header_and_preserves_side_order() {
    let mut first = vec![0; FDS_SIDE_BYTES];
    first[..15].copy_from_slice(b"\x01*NINTENDO-HVC*");
    *first.last_mut().unwrap() = 0x81;
    let mut second = first.clone();
    *second.last_mut().unwrap() = 0x42;
    let mut image = b"FDS\x1a\x02\0\0\0\0\0\0\0\0\0\0\0".to_vec();
    image.extend_from_slice(&first);
    image.extend_from_slice(&second);
    for form in [image.as_slice(), &image[FDS_HEADER_BYTES..]] {
        assert_eq!(
            hash_famicom_disk(form).as_deref(),
            Ok("883ab3c7dfcc02d19d0e428dd43f098e")
        );
    }
    assert_eq!(
        hash_famicom_disk(&[second, first].concat()).as_deref(),
        Ok("429993bfa27ac2bb2a683130d289c6e4")
    );
    image[4] = 1;
    assert_eq!(
        hash_famicom_disk(&image),
        Err(CartridgeHashError::MalformedImage)
    );
    image[4] = 2;
    image[FDS_HEADER_BYTES + FDS_SIDE_BYTES] = 0;
    assert_eq!(
        hash_famicom_disk(&image),
        Err(CartridgeHashError::MalformedImage)
    );
}

#[test]
fn master_system_requires_a_console_header_and_hashes_copier_bytes() {
    for (size, offset, expected) in [
        (0x2000, 0x1ff0, "7388be95e44f72dc3732f7c532af6fa4"),
        (0x4000, 0x3ff0, "afa075014d884eb667a933d7b434d519"),
        (0x8000, 0x7ff0, "db5403050c176b2fdd42bd3e866a5d3f"),
    ] {
        let mut image = vec![0; size];
        image[0] = 0x37;
        image[offset..offset + 8].copy_from_slice(b"TMR SEGA");
        image[offset + 15] = 0x4c;
        assert_eq!(hash_master_system(&image).as_deref(), Ok(expected));

        image[offset + 15] = 0x6c;
        assert_eq!(
            hash_master_system(&image),
            Err(CartridgeHashError::UnsupportedFormat)
        );
    }

    let mut headed = vec![0x5a; 512];
    let mut image = vec![0; 0x8000];
    image[0] = 0x37;
    image[0x7ff0..0x7ff8].copy_from_slice(b"TMR SEGA");
    image[0x7fff] = 0x4c;
    headed.extend_from_slice(&image);
    assert_eq!(
        hash_master_system(&headed).as_deref(),
        Ok("d585ab26bf6870e8be94b64b194cd78d")
    );
    assert_eq!(
        hash_master_system(&headed[..headed.len() - 1]),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

#[test]
fn game_gear_accepts_handheld_regions_and_hashes_the_original_bytes() {
    let mut image = vec![0; 0x8000];
    image[0] = 0x37;
    image[0x7ff0..0x7ff8].copy_from_slice(b"TMR SEGA");
    for (region, expected) in [
        (0x5c, "95a0a9c6c74b23006f41d39deb878954"),
        (0x6c, "b41129fe747ad9fbec7e4d3434cf9ba5"),
        (0x7c, "2d7f0156528f465a071df3ac4f86bcd2"),
    ] {
        image[0x7fff] = region;
        assert_eq!(hash_game_gear(&image).as_deref(), Ok(expected));
        assert_eq!(
            hash_master_system(&image),
            Err(CartridgeHashError::UnsupportedFormat)
        );
    }

    let mut prefixed = vec![0x5a; 512];
    prefixed.extend_from_slice(&image);
    assert_eq!(
        hash_game_gear(&prefixed).as_deref(),
        Ok("1a0d90b796aec0a74ed3a8a244222f64")
    );
    image[0x7fff] = 0x4c;
    assert_eq!(
        hash_game_gear(&image),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

#[test]
fn sega32x_requires_a_rom_backed_mars_program_and_hashes_original_bytes() {
    let mut image = vec![0; 8192];
    image[0x3d4..0x3d8].copy_from_slice(&0x800_u32.to_be_bytes());
    image[0x3dc..0x3e0].copy_from_slice(&512_u32.to_be_bytes());
    *image.last_mut().unwrap() = 0x37;
    for (header, expected) in [
        (b"SEGA 32X ", "d5818f4a56dca8adf5db6c7e0f0c892e"),
        (b"SEGA SSF ", "8363d1503fac02110e36e965d2241cfc"),
    ] {
        image[0x100..0x109].copy_from_slice(header);
        assert_eq!(hash_sega32x(&image).as_deref(), Ok(expected));
    }
    assert_eq!(
        hash_sega32x(&image[..0x9fe]),
        Err(CartridgeHashError::MalformedImage)
    );
    image[0x3dc..0x3e0].copy_from_slice(&u32::MAX.to_be_bytes());
    assert_eq!(
        hash_sega32x(&image),
        Err(CartridgeHashError::MalformedImage)
    );
    image[0x100..0x110].copy_from_slice(b"SEGA GENESIS    ");
    assert_eq!(
        hash_sega32x(&image),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

#[test]
fn nes2_hashes_extended_lengths_trainer_and_miscellaneous_roms_unchanged() {
    let prg = 257 * PRG_BANK_BYTES;
    let chr = 257 * CHR_BANK_BYTES;
    let mut image = vec![0x5a; HEADER_BYTES + TRAINER_BYTES + prg + chr + 37];
    image[..HEADER_BYTES].fill(0);
    image[..4].copy_from_slice(b"NES\x1a");
    image[4] = 1;
    image[5] = 1;
    image[6] = 4; // Trainer.
    image[7] = 0x0b; // NES 2.0 with extended console metadata.
    image[8] = 0x10; // Submapper metadata does not change area lengths.
    image[9] = 0x11; // High PRG and CHR size nibbles.
    image[10] = 7;
    image[12] = 2;
    image[13] = 4;
    image[14] = 1; // One miscellaneous ROM occupies the remainder.
    image[15] = 1;
    image[HEADER_BYTES] = 0xa5;
    *image.last_mut().unwrap() = 0x31;
    assert_eq!(
        hash_ines(&image).as_deref(),
        Ok("64f4c460316b7c9aac6f574b0816bfd5")
    );

    image[10..14].fill(0); // Non-length header metadata is excluded upstream.
    assert_eq!(
        hash_ines(&image).as_deref(),
        Ok("64f4c460316b7c9aac6f574b0816bfd5")
    );
}

#[test]
fn nes2_exponent_multiplier_sizes_are_bytes_not_banks() {
    let mut image = nes_image(3 * (1 << 13), 3 * (1 << 12));
    image[4] = (13 << 2) | 1;
    image[5] = (12 << 2) | 1;
    image[7] = 8;
    image[9] = 0xff;
    image[HEADER_BYTES..].fill(0x6b);
    assert_eq!(
        hash_ines(&image).as_deref(),
        Ok("a20981c13b7ef918d78c5847302b9ac6")
    );
    assert_eq!(
        hash_ines(&image[..image.len() - 1]),
        Err(CartridgeHashError::MalformedImage)
    );
}

#[test]
fn nes_area_bounds_reject_truncation_undeclared_data_and_overflow() {
    let mut image = nes_image(PRG_BANK_BYTES, 0);
    image[4] = 1;
    assert_eq!(
        hash_ines(&image).as_deref(),
        Ok("ce338fe6899778aacfc28414f2d9498b")
    );
    image[6] = 4;
    assert_eq!(hash_ines(&image), Err(CartridgeHashError::MalformedImage));
    image[6] = 0;
    image[7] = 8;
    image[14] = 1;
    assert_eq!(hash_ines(&image), Err(CartridgeHashError::MalformedImage));
    image[14] = 0;
    image.push(0);
    assert_eq!(
        hash_ines(&image),
        Err(CartridgeHashError::UnsupportedFormat)
    );
    image[4] = 0xff; // 2^63 * 7 cannot describe this buffer on any supported host.
    image[9] = 0x0f;
    assert_eq!(hash_ines(&image), Err(CartridgeHashError::MalformedImage));
    assert_eq!(
        hash_ines(b"NES\x1a"),
        Err(CartridgeHashError::MalformedImage)
    );
    assert_eq!(
        hash_ines(b"UNIF unrelated representation"),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

fn game_boy(length: usize, color_flag: u8, size_code: u8) -> Vec<u8> {
    let mut image = vec![0; length];
    image[0x143] = color_flag;
    image[0x148] = size_code;
    *image.last_mut().unwrap() = 0x37;
    // Deliberately leave the header checksum stale. It remains hashed input.
    image
}

#[test]
fn game_boy_dual_mode_is_valid_for_both_explicit_systems_without_a_boot_checksum() {
    let image = game_boy(32 * 1024, 0x80, 0);
    assert_eq!(
        hash_game_boy(&image).as_deref(),
        Ok("5d8a818d6af000ade81422c8d98ede66")
    );
    assert_eq!(
        hash_game_boy_color(&image).as_deref(),
        Ok("5d8a818d6af000ade81422c8d98ede66")
    );

    let color_only = game_boy(32 * 1024, 0xc0, 0);
    assert_eq!(
        hash_game_boy(&color_only),
        Err(CartridgeHashError::UnsupportedFormat)
    );
    assert_eq!(
        hash_game_boy_color(&color_only).as_deref(),
        Ok("7bb9d225a8d767aa5f4a1c77a08fc160")
    );
    let monochrome = game_boy(32 * 1024, 0, 0);
    assert_eq!(
        hash_game_boy(&monochrome).as_deref(),
        Ok("7687aee1168a488ffb2fc0e55ff062c7")
    );
    assert_eq!(
        hash_game_boy_color(&monochrome),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

#[test]
fn game_boy_legacy_size_codes_have_explicit_lengths_and_still_reject_truncation() {
    for (code, banks, expected) in [
        (0x52, 72, "97d06668cad13d9efdb00962327180f6"),
        (0x53, 80, "aeb60301dc3c03affe7d3e71b28fc8d2"),
        (0x54, 96, "4006e052067902307741094d29580d72"),
    ] {
        let image = game_boy(banks * 16 * 1024, 0x80, code);
        assert_eq!(hash_game_boy(&image).as_deref(), Ok(expected));
        assert_eq!(hash_game_boy_color(&image).as_deref(), Ok(expected));
        assert_eq!(
            hash_game_boy(&image[..image.len() - 1]),
            Err(CartridgeHashError::MalformedImage)
        );
    }
    let mut image = game_boy(32 * 1024, 0x80, 0);
    image.push(0);
    assert_eq!(
        hash_game_boy(&image),
        Err(CartridgeHashError::UnsupportedFormat)
    );
    image[0x148] = 0xff;
    assert_eq!(
        hash_game_boy_color(&image),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

#[test]
fn gba_hashes_a_complete_32_mib_image_with_unchanged_checksum_metadata() {
    let mut image = vec![0; 32 * 1024 * 1024];
    image[0xb2] = 0x96;
    *image.last_mut().unwrap() = 0x37;
    assert_eq!(
        hash_game_boy_advance(&image).as_deref(),
        Ok("f4100c4d4b16641d534537c74c9cae52")
    );
    assert_eq!(
        hash_game_boy_advance(&image[..0xbd]),
        Err(CartridgeHashError::MalformedImage)
    );
    image[0xb2] = 0;
    assert_eq!(
        hash_game_boy_advance(&image),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

fn snes(length: usize, offset: usize, map_mode: u8) -> Vec<u8> {
    let mut image = vec![0; length];
    image[..3].copy_from_slice(&[0x78, 0x80, 0xfe]);
    image[offset + 0x15] = map_mode;
    image[offset + 0x3c..offset + 0x3e].copy_from_slice(&[0, 0x80]);
    // Zero checksum/complement deliberately does not form a complement pair.
    image
}

#[test]
fn snes_mapped_variants_and_copier_headers_keep_upstream_identity() {
    for (length, offset, mode, expected) in [
        (0x8000, 0x7fc0, 0x23, "7137fb6d36f19669542f25a1ba8860a9"), // SA-1
        (0x10000, 0x7fc0, 0x32, "ae41cf04a040cd83de3de5b0dd696abb"), // S-DD1
        (0x10000, 0xffc0, 0x3a, "3ae357dcd36c7a6389e91a4010c172a1"), // SPC7110
        (
            6 * 1024 * 1024,
            0x40ffc0,
            0x35,
            "728f2b9a260c68a01ee0bdc9025c4a94",
        ), // ExHiROM
        (
            6 * 1024 * 1024,
            0x407fc0,
            0x30,
            "2cc34c5b31833845f9fbd1d956a0414b",
        ), // ExLoROM
    ] {
        let image = snes(length, offset, mode);
        assert_eq!(hash_snes(&image).as_deref(), Ok(expected));
        let mut headered = vec![0xa5; SNES_COPIER_HEADER_BYTES];
        headered.extend_from_slice(&image);
        assert_eq!(hash_snes(&headered).as_deref(), Ok(expected));
    }
}

#[test]
fn snes_rejects_unrecognized_or_incomplete_linear_layouts() {
    let mut image = snes(0x8000, 0x7fc0, 0x21); // HiROM header at a LoROM location.
    assert_eq!(
        hash_snes(&image),
        Err(CartridgeHashError::UnsupportedFormat)
    );
    image[0x7fd5] = 0x20;
    image[0x7ffd] = 0;
    assert_eq!(
        hash_snes(&image),
        Err(CartridgeHashError::UnsupportedFormat)
    );
    image[0x7ffd] = 0x80;
    image.push(0);
    assert_eq!(
        hash_snes(&image),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

#[test]
fn genesis_accepts_a_five_mib_linear_image_without_normalizing_other_formats() {
    let mut image = vec![0; 5 * 1024 * 1024];
    image[0x100..0x110].copy_from_slice(b"SEGA MEGA DRIVE ");
    let end = u32::try_from(image.len() - 1).unwrap();
    image[0x1a4..0x1a8].copy_from_slice(&end.to_be_bytes());
    *image.last_mut().unwrap() = 0x37;
    assert_eq!(
        hash_mega_drive(&image).as_deref(),
        Ok("0582ebd2d14490b8bfb78d2bd7c63b77")
    );
    let mut copier_image = vec![0; 512];
    copier_image.extend_from_slice(&image);
    assert_eq!(
        hash_mega_drive(&copier_image),
        Err(CartridgeHashError::UnsupportedFormat)
    );
    image[0x100..0x110].copy_from_slice(b"SEGA 32X        ");
    assert_eq!(
        hash_mega_drive(&image),
        Err(CartridgeHashError::UnsupportedFormat)
    );
}

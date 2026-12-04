use super::*;
use flate2::{Compression, Crc, GzBuilder};
use std::io::Write;

fn gzip(bytes: &[u8], builder: GzBuilder) -> Vec<u8> {
    let mut encoder = builder.write(Vec::new(), Compression::fast());
    encoder.write_all(bytes).unwrap();
    encoder.finish().unwrap()
}

fn fixture() -> Vec<u8> {
    let mut image = vec![0; 32_768];
    image[0x14d] = 0xe7;
    image[32_767] = 0x37;
    image
}

fn resource(resource: ArchiveResource, limit: u64) -> ArchiveReadError {
    ArchiveReadError::ResourceLimit { resource, limit }
}

#[test]
fn gzip_counts_physical_members_including_empty_members() {
    let image = fixture();
    let split = image.len() / 2;
    let first = gzip(&image[..split], GzBuilder::new());
    let second = gzip(&image[split..], GzBuilder::new());
    let empty = gzip(&[], GzBuilder::new());
    let two = [first.as_slice(), second.as_slice()].concat();
    let three = [two.as_slice(), empty.as_slice()].concat();

    for (compressed, entries) in [(&two, 2), (&three, 3)] {
        let mut limits = ArchiveReadLimits {
            entries: entries - 1,
            decoded_bytes: image.len() as u64,
            ..ArchiveReadLimits::default()
        };
        assert_eq!(
            image_with_limits(CartridgeSystem::GameBoy, compressed, limits),
            Err(resource(ArchiveResource::Entries, u64::from(entries - 1)))
        );
        limits.entries = entries;
        let decoded = image_with_limits(CartridgeSystem::GameBoy, compressed, limits).unwrap();
        assert_eq!(decoded.as_ref(), image);
        assert_eq!(
            CartridgeSystem::GameBoy.hash(&decoded).unwrap(),
            "8145426a211b5f84e9ee23fe2daade70"
        );
    }
}

#[test]
fn gzip_metadata_budget_bounds_names_comments_and_extra_fields() {
    let image = fixture();
    let text = vec![b'x'; 256];
    let mut extra = b"RD\xfc\x00".to_vec();
    extra.extend_from_slice(&text[..252]);
    for (builder, metadata_bytes) in [
        (GzBuilder::new().filename(text.clone()), 18 + 257),
        (GzBuilder::new().comment(text), 18 + 257),
        (GzBuilder::new().extra(extra), 18 + 2 + 256),
    ] {
        let compressed = gzip(&image, builder);
        for budget in [1, metadata_bytes - 1, metadata_bytes] {
            let limits = ArchiveReadLimits {
                metadata_bytes: budget,
                ..ArchiveReadLimits::default()
            };
            let result = image_with_limits(CartridgeSystem::GameBoy, &compressed, limits);
            if budget < metadata_bytes {
                assert_eq!(
                    result,
                    Err(resource(ArchiveResource::MetadataBytes, budget))
                );
            } else {
                assert_eq!(result.unwrap().as_ref(), image);
            }
        }
    }
}

#[test]
fn gzip_metadata_counts_headers_and_trailers_across_members() {
    let image = fixture();
    let first = gzip(&image, GzBuilder::new());
    let second = gzip(&[], GzBuilder::new());
    let compressed = [first.as_slice(), second.as_slice()].concat();
    let mut limits = ArchiveReadLimits {
        metadata_bytes: 35,
        decoded_bytes: image.len() as u64,
        ..ArchiveReadLimits::default()
    };
    assert_eq!(
        image_with_limits(CartridgeSystem::GameBoy, &compressed, limits),
        Err(resource(ArchiveResource::MetadataBytes, 35))
    );
    limits.metadata_bytes = 36;
    assert_eq!(
        image_with_limits(CartridgeSystem::GameBoy, &compressed, limits)
            .unwrap()
            .as_ref(),
        image
    );
    limits.decoded_bytes -= 1;
    assert_eq!(
        image_with_limits(CartridgeSystem::GameBoy, &compressed, limits),
        Err(resource(
            ArchiveResource::DecodedBytes,
            image.len() as u64 - 1
        ))
    );
}

#[test]
fn gzip_optional_header_crc_is_budgeted_and_validated_by_flate2() {
    let image = fixture();
    let mut compressed = gzip(
        &image,
        GzBuilder::new()
            .extra(b"RD\x00\x00".to_vec())
            .filename("fixture.gb")
            .comment("fixture"),
    );
    let header_end = 10 + 2 + 4 + 11 + 8;
    compressed[3] |= 0x02;
    let mut crc = Crc::new();
    crc.update(&compressed[..header_end]);
    compressed.splice(header_end..header_end, (crc.sum() as u16).to_le_bytes());
    let metadata_bytes = (header_end + 2 + 8) as u64;
    let mut limits = ArchiveReadLimits {
        metadata_bytes: metadata_bytes - 1,
        ..ArchiveReadLimits::default()
    };
    assert_eq!(
        image_with_limits(CartridgeSystem::GameBoy, &compressed, limits),
        Err(resource(ArchiveResource::MetadataBytes, metadata_bytes - 1))
    );
    limits.metadata_bytes = metadata_bytes;
    assert_eq!(
        image_with_limits(CartridgeSystem::GameBoy, &compressed, limits)
            .unwrap()
            .as_ref(),
        image
    );
    compressed[header_end] ^= 1;
    assert_eq!(
        image_with_limits(CartridgeSystem::GameBoy, &compressed, limits),
        Err(ArchiveReadError::Corrupt)
    );
}

#[test]
fn gzip_rejects_corrupt_later_trailers_even_after_the_output_budget_is_filled() {
    let image = fixture();
    let first = gzip(&image, GzBuilder::new());
    let empty = gzip(&[], GzBuilder::new());
    let mut bad_crc = empty.clone();
    let mut bad_length = empty.clone();
    bad_crc[empty.len() - 8] ^= 1;
    bad_length[empty.len() - 4] ^= 1;
    let limits = ArchiveReadLimits {
        decoded_bytes: image.len() as u64,
        entries: 2,
        metadata_bytes: 36,
        ..ArchiveReadLimits::default()
    };
    for suffix in [
        bad_crc,
        bad_length,
        empty[..empty.len() - 1].to_vec(),
        vec![0],
    ] {
        let compressed = [first.as_slice(), suffix.as_slice()].concat();
        assert_eq!(
            image_with_limits(CartridgeSystem::GameBoy, &compressed, limits),
            Err(ArchiveReadError::Corrupt)
        );
    }
}

#[test]
fn gzip_header_guards_preserve_corruption_and_codec_failures() {
    let compressed = gzip(&fixture(), GzBuilder::new());
    let fixed = &compressed[..10];
    let mut reserved = compressed.clone();
    reserved[3] = 0x20;
    let mut extra = fixed.to_vec();
    extra[3] = 0x04;
    extra.extend_from_slice(&[8, 0, 1]);
    let mut filename = fixed.to_vec();
    filename[3] = 0x08;
    filename.extend_from_slice(b"unterminated");
    let mut comment = filename.clone();
    comment[3] = 0x10;
    let mut crc = fixed.to_vec();
    crc[3] = 0x02;
    crc.push(0);
    for damaged in [reserved, extra, filename, comment, crc, fixed[..9].to_vec()] {
        assert_eq!(
            image_with_limits(
                CartridgeSystem::GameBoy,
                &damaged,
                ArchiveReadLimits::default()
            ),
            Err(ArchiveReadError::Corrupt)
        );
    }
    let mut codec = compressed;
    codec[2] = 7;
    assert_eq!(
        image_with_limits(
            CartridgeSystem::GameBoy,
            &codec,
            ArchiveReadLimits::default()
        ),
        Err(ArchiveReadError::UnsupportedCodec)
    );
}

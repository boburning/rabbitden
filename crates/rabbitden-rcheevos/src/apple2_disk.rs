use super::{CartridgeHashError, hash_cartridge, rabbitden_hash_apple2_disk};

mod nibble;

const TRACKS: usize = 35;
const SECTORS_PER_TRACK: usize = 16;
const SECTOR_BYTES: usize = 256;
const TRACK_BYTES: usize = SECTORS_PER_TRACK * SECTOR_BYTES;
const CATALOG_TRACK: usize = 17;
const BLOCK_BYTES: usize = 512;
const VOLUME_DIRECTORY: usize = 2;
const SECTOR_IMAGE_BYTES: usize = TRACKS * TRACK_BYTES;
const PRODOS_800K_BYTES: usize = 800 * 1024;
const TWO_IMG_HEADER_BYTES: usize = 64;
const MAX_TWO_IMG_BYTES: usize = 64 * 1024 * 1024;
const TWO_IMG_NIBBLE_FORMAT: usize = 2;

/// Hash the complete stored Apple II sector image, including any 2IMG metadata.
pub fn hash_apple2_disk(image: &[u8]) -> Result<String, CartridgeHashError> {
    apple2_disk_extension(image)?;
    hash_cartridge(image, rabbitden_hash_apple2_disk)
}

/// Choose the canonical extension from the verified container or sector layout.
pub fn apple2_disk_extension(image: &[u8]) -> Result<&'static str, CartridgeHashError> {
    if image.len() == SECTOR_IMAGE_BYTES {
        return sector_disk_extension(image);
    }
    if image.starts_with(b"2IMG") {
        validate_two_img(image)?;
        return Ok("2mg");
    }
    if image.len() == PRODOS_800K_BYTES {
        return sector_disk_extension(image);
    }
    nibble::extension(image)
}

fn validate_two_img(image: &[u8]) -> Result<(), CartridgeHashError> {
    use CartridgeHashError::{MalformedImage, UnsupportedFormat};

    let header = image.get(..TWO_IMG_HEADER_BYTES).ok_or(MalformedImage)?;
    // Pinned rcheevos hashes at most 64 MiB. Require the whole container to fit.
    if image.len() > MAX_TWO_IMG_BYTES
        || read_le_u16(header, 8) != TWO_IMG_HEADER_BYTES
        || read_le_u16(header, 10) != 1
    {
        return Err(UnsupportedFormat);
    }
    let format = two_img_u32(header, 0x0c);
    let declared_payload = two_img_u32(header, 0x1c);
    let (payload_bytes, expected_extension) = match format {
        0 => (SECTOR_IMAGE_BYTES, "dsk"),
        1 if matches!(declared_payload, SECTOR_IMAGE_BYTES | PRODOS_800K_BYTES)
            && two_img_u32(header, 0x14) == declared_payload / BLOCK_BYTES =>
        {
            (declared_payload, "po")
        }
        TWO_IMG_NIBBLE_FORMAT => (nibble::NIB_IMAGE_BYTES, "nib"),
        _ => return Err(UnsupportedFormat),
    };
    if declared_payload != payload_bytes {
        return Err(UnsupportedFormat);
    }
    let data_start = two_img_u32(header, 0x18);
    let mut previous_end = data_start
        .checked_add(payload_bytes)
        .ok_or(MalformedImage)?;
    let disk = image.get(data_start..previous_end).ok_or(MalformedImage)?;
    if data_start < TWO_IMG_HEADER_BYTES || header[0x30..].iter().any(|&byte| byte != 0) {
        return Err(MalformedImage);
    }
    for field in [0x20, 0x28] {
        let offset = two_img_u32(header, field);
        let length = two_img_u32(header, field + 4);
        if offset == 0 && length == 0 {
            continue;
        }
        let end = offset.checked_add(length).ok_or(MalformedImage)?;
        if offset < previous_end || length == 0 || end > image.len() {
            return Err(MalformedImage);
        }
        previous_end = end;
    }
    let detected_extension = if format == TWO_IMG_NIBBLE_FORMAT {
        nibble::extension(disk)?
    } else {
        sector_disk_extension(disk)?
    };
    if detected_extension != expected_extension {
        return Err(MalformedImage);
    }
    Ok(())
}

fn two_img_u32(header: &[u8], offset: usize) -> usize {
    u32::from_le_bytes(header[offset..offset + 4].try_into().unwrap()) as usize
}

fn sector_disk_extension(image: &[u8]) -> Result<&'static str, CartridgeHashError> {
    let root = prodos_block(image, VOLUME_DIRECTORY);
    if image.len() == PRODOS_800K_BYTES {
        return validate_prodos_disk(image, root).map(|()| "po");
    }
    let dos = validate_dos_disk(image);
    if root[4] >> 4 != 0x0f {
        return dos.map(|()| "dsk");
    }
    match (dos, validate_prodos_disk(image, root)) {
        (Ok(()), Ok(())) => Err(CartridgeHashError::UnsupportedFormat),
        (Ok(()), Err(_)) => Ok("dsk"),
        (Err(_), Ok(())) => Ok("po"),
        (Err(_), Err(error)) => Err(error),
    }
}

fn validate_dos_disk(image: &[u8]) -> Result<(), CartridgeHashError> {
    use CartridgeHashError::{MalformedImage, UnsupportedFormat};

    let start = CATALOG_TRACK * TRACK_BYTES;
    let (catalog, _) = image[start..start + TRACK_BYTES].as_chunks::<SECTOR_BYTES>();
    let vtoc = &catalog[0];
    if vtoc[3] != 3 || vtoc[0x27] != 122 || vtoc[0x34..0x38] != [35, 16, 0, 1] {
        return Err(UnsupportedFormat);
    }
    // The standard catalog links sectors 15 through 1 in descending order.
    // Its link positions distinguish DOS order from other sector interleaves.
    if vtoc[1..3] != [CATALOG_TRACK as u8, 15]
        || catalog[1][1] != 0
        || !(2_u8..16)
            .zip(&catalog[2..])
            .all(|(sector, entry)| entry[1..3] == [CATALOG_TRACK as u8, sector - 1])
    {
        return Err(MalformedImage);
    }

    Ok(())
}

fn validate_prodos_disk(image: &[u8], root: &[u8]) -> Result<(), CartridgeHashError> {
    use CartridgeHashError::{MalformedImage, UnsupportedFormat};

    // The header is the first entry, after the volume directory's two block links.
    let header = &root[4..];
    if header[0] >> 4 != 0x0f {
        return Err(UnsupportedFormat);
    }
    let block_count = image.len() / BLOCK_BYTES;
    let name_size = usize::from(header[0] & 0x0f);
    let name = &header[1..1 + name_size];
    let bitmap_block = read_le_u16(header, 0x23);
    let entry_length = usize::from(header[0x1f]);
    let entries_per_block = usize::from(header[0x20]);
    if !name.first().is_some_and(u8::is_ascii_uppercase)
        || !name
            .iter()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || *byte == b'.')
        || read_le_u16(header, 0x25) != block_count
        || !(VOLUME_DIRECTORY + 1..block_count).contains(&bitmap_block)
        || entry_length < 39
        || entries_per_block == 0
        || entry_length * entries_per_block > BLOCK_BYTES - 4
    {
        return Err(MalformedImage);
    }
    let bitmap = prodos_block(image, bitmap_block);
    if [0, 1, bitmap_block]
        .into_iter()
        .any(|block| !prodos_block_in_use(bitmap, block))
    {
        return Err(MalformedImage);
    }

    let mut previous = 0;
    let mut block = VOLUME_DIRECTORY;
    for directory_blocks in 1..=block_count {
        if !(VOLUME_DIRECTORY..block_count).contains(&block)
            || block == bitmap_block
            || !prodos_block_in_use(bitmap, block)
        {
            return Err(MalformedImage);
        }
        let directory = prodos_block(image, block);
        if read_le_u16(directory, 0) != previous {
            return Err(MalformedImage);
        }
        let next = read_le_u16(directory, 2);
        if next == 0 {
            let capacity = directory_blocks * entries_per_block - 1;
            return if read_le_u16(header, 0x21) <= capacity {
                Ok(())
            } else {
                Err(MalformedImage)
            };
        }
        previous = block;
        block = next;
    }
    Err(MalformedImage)
}

fn prodos_block(image: &[u8], block: usize) -> &[u8] {
    &image[block * BLOCK_BYTES..(block + 1) * BLOCK_BYTES]
}

fn read_le_u16(bytes: &[u8], offset: usize) -> usize {
    usize::from(u16::from_le_bytes([bytes[offset], bytes[offset + 1]]))
}

fn prodos_block_in_use(bitmap: &[u8], block: usize) -> bool {
    bitmap[block / 8] & (0x80 >> (block % 8)) == 0
}

use super::{CartridgeHashError, hash_cartridge, rabbitden_hash_apple2_disk};

const TRACKS: usize = 35;
const SECTORS_PER_TRACK: usize = 16;
const SECTOR_BYTES: usize = 256;
const TRACK_BYTES: usize = SECTORS_PER_TRACK * SECTOR_BYTES;
const CATALOG_TRACK: usize = 17;

/// Hash a standard DOS 3.3 sector image in DOS sector order without conversion.
pub fn hash_apple2_dos_disk(image: &[u8]) -> Result<String, CartridgeHashError> {
    use CartridgeHashError::{MalformedImage, UnsupportedFormat};

    if image.len() != TRACKS * TRACK_BYTES {
        return Err(UnsupportedFormat);
    }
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

    hash_cartridge(image, rabbitden_hash_apple2_disk)
}

use super::{CartridgeHashError, hash_cartridge, rabbitden_hash_pc88_disk};

const TRACK_TABLE_START: usize = 0x20;
const SHORT_HEADER_BYTES: usize = 0x2a0;
const HEADER_BYTES: usize = 0x2b0;
const SECTOR_HEADER_BYTES: usize = 16;
// The pinned rcheevos whole-file hash would omit bytes above this limit.
const MAX_HASHED_BYTES: usize = 64 * 1024 * 1024;

/// Hash a D88 image, including all disks in a concatenated image in their stored order.
pub fn hash_pc88_disk(image: &[u8]) -> Result<String, CartridgeHashError> {
    use CartridgeHashError::{MalformedImage, UnsupportedFormat};

    if !(SHORT_HEADER_BYTES..=MAX_HASHED_BYTES).contains(&image.len())
        || !known_disk_type(image[0x1b])
    {
        return Err(UnsupportedFormat);
    }
    let mut remaining = image;
    let mut has_sector_data = false;
    while !remaining.is_empty() {
        let header = remaining.get(..TRACK_TABLE_START).ok_or(MalformedImage)?;
        let disk_bytes =
            u32::from_le_bytes([header[0x1c], header[0x1d], header[0x1e], header[0x1f]]) as usize;
        if disk_bytes < SHORT_HEADER_BYTES || !known_disk_type(header[0x1b]) {
            return Err(MalformedImage);
        }
        let (disk, tail) = remaining
            .split_at_checked(disk_bytes)
            .ok_or(MalformedImage)?;
        has_sector_data |= validate_disk(disk)?;
        remaining = tail;
    }
    if !has_sector_data {
        return Err(MalformedImage);
    }

    hash_cartridge(image, rabbitden_hash_pc88_disk)
}

fn known_disk_type(disk_type: u8) -> bool {
    matches!(disk_type, 0x00 | 0x10 | 0x20 | 0x30 | 0x40)
}

fn track_positions(table: &[u8]) -> impl Iterator<Item = usize> {
    let (entries, _) = table.as_chunks::<4>();
    entries
        .iter()
        .map(|&entry| u32::from_le_bytes(entry) as usize)
        .filter(|&position| position != 0)
}

fn validate_disk(disk: &[u8]) -> Result<bool, CartridgeHashError> {
    use CartridgeHashError::MalformedImage;

    // The first recorded track starts immediately after the 160- or 164-entry table.
    let first_position = track_positions(&disk[TRACK_TABLE_START..SHORT_HEADER_BYTES]).next();
    let header_bytes =
        if first_position == Some(SHORT_HEADER_BYTES) || disk.len() == SHORT_HEADER_BYTES {
            SHORT_HEADER_BYTES
        } else {
            HEADER_BYTES
        };
    let table = disk
        .get(TRACK_TABLE_START..header_bytes)
        .ok_or(MalformedImage)?;
    let mut start = None;
    let mut has_sector_data = false;
    for position in track_positions(table).chain([disk.len()]) {
        if !(header_bytes..=disk.len()).contains(&position) {
            return Err(MalformedImage);
        }
        match start {
            // Some writers fill unused trailing slots with the end of the disk.
            Some(start) if start == disk.len() && start == position => continue,
            Some(start) => {
                has_sector_data |=
                    validate_track(disk.get(start..position).ok_or(MalformedImage)?)?;
            }
            None if position != header_bytes => return Err(MalformedImage),
            None => {}
        }
        start = Some(position);
    }
    Ok(has_sector_data)
}

fn validate_track(mut track: &[u8]) -> Result<bool, CartridgeHashError> {
    use CartridgeHashError::MalformedImage;

    let first_header = track.get(..SECTOR_HEADER_BYTES).ok_or(MalformedImage)?;
    let sector_count = u16::from_le_bytes([first_header[4], first_header[5]]);
    if sector_count == 0 && !track.iter().all(|&byte| byte == 0) {
        return Err(MalformedImage);
    }
    let mut has_data = false;
    for _ in 0..sector_count {
        let header = track.get(..SECTOR_HEADER_BYTES).ok_or(MalformedImage)?;
        if u16::from_le_bytes([header[4], header[5]]) != sector_count {
            return Err(MalformedImage);
        }
        let payload_len = usize::from(u16::from_le_bytes([header[14], header[15]]));
        track = track
            .get(SECTOR_HEADER_BYTES + payload_len..)
            .ok_or(MalformedImage)?;
        has_data |= payload_len != 0;
    }
    Ok(has_data)
}

#[cfg(test)]
mod tests {
    use super::{
        CartridgeHashError, HEADER_BYTES, SECTOR_HEADER_BYTES, SHORT_HEADER_BYTES, hash_pc88_disk,
    };

    fn disk_fixture(header_bytes: usize) -> Vec<u8> {
        let disk_bytes = (header_bytes + SECTOR_HEADER_BYTES + 128) as u32;
        let mut disk = vec![0; disk_bytes as usize];
        disk[..4].copy_from_slice(b"Test");
        disk[0x1c..0x20].copy_from_slice(&disk_bytes.to_le_bytes());
        disk[0x20..0x24].copy_from_slice(&(header_bytes as u32).to_le_bytes());
        disk[header_bytes + 2] = 1;
        disk[header_bytes + 4] = 1;
        disk[header_bytes + 14] = 128;
        *disk.last_mut().unwrap() = 0xa5;
        disk
    }

    #[test]
    fn hashes_all_disks_and_rejects_a_malformed_second_disk() {
        let mut disk = disk_fixture(HEADER_BYTES);
        assert_eq!(
            hash_pc88_disk(&disk).as_deref(),
            Ok("63a8693f48dfa89ff46f77f0e7ff7b31")
        );

        let mut paired = disk.clone();
        disk[0] = b'N';
        paired.extend_from_slice(&disk);
        assert_eq!(
            hash_pc88_disk(&paired).as_deref(),
            Ok("91c7032e1b5582f90cefb0ac9ded4215")
        );
        assert_eq!(
            hash_pc88_disk(&paired[..paired.len() - 1]),
            Err(CartridgeHashError::MalformedImage)
        );
        paired[disk.len() + HEADER_BYTES + 15] = 1;
        assert_eq!(
            hash_pc88_disk(&paired),
            Err(CartridgeHashError::MalformedImage)
        );
    }

    #[test]
    fn accepts_trailing_end_offsets_and_a_header_only_companion_disk() {
        let mut disk = disk_fixture(HEADER_BYTES);
        let disk_bytes = disk.len() as u32;
        disk[0x24..0x28].copy_from_slice(&disk_bytes.to_le_bytes());
        disk[0x28..0x2c].copy_from_slice(&disk_bytes.to_le_bytes());
        let mut blank = vec![0; HEADER_BYTES];
        blank[0x1c..0x20].copy_from_slice(&(HEADER_BYTES as u32).to_le_bytes());
        blank[0x20..0x24].copy_from_slice(&(HEADER_BYTES as u32).to_le_bytes());
        disk.extend(blank);
        assert_eq!(
            hash_pc88_disk(&disk).as_deref(),
            Ok("b57c78e887594b6fab4a68f93bd4c9de")
        );
        disk[0x28..0x2c].copy_from_slice(&(HEADER_BYTES as u32).to_le_bytes());
        assert_eq!(
            hash_pc88_disk(&disk),
            Err(CartridgeHashError::MalformedImage)
        );
    }

    #[test]
    fn accepts_the_short_track_table_without_hashing_a_converted_header() {
        assert_eq!(
            hash_pc88_disk(&disk_fixture(SHORT_HEADER_BYTES)).as_deref(),
            Ok("eaa96150ff2d93e86e099ad13f10dc39")
        );
    }
}

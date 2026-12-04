use super::{CartridgeHashError, hash_cartridge, rabbitden_hash_pc88_disk};

const TRACK_TABLE_START: usize = 0x20;
const HEADER_BYTES: usize = 0x2b0;
const SECTOR_HEADER_BYTES: usize = 16;
// The pinned rcheevos whole-file hash would omit bytes above this limit.
const MAX_HASHED_BYTES: usize = 64 * 1024 * 1024;

/// Hash a D88 image, including all disks in a concatenated image in their stored order.
pub fn hash_pc88_disk(image: &[u8]) -> Result<String, CartridgeHashError> {
    use CartridgeHashError::{MalformedImage, UnsupportedFormat};

    if !(HEADER_BYTES..=MAX_HASHED_BYTES).contains(&image.len()) || !known_disk_type(image[0x1b]) {
        return Err(UnsupportedFormat);
    }
    let mut remaining = image;
    let mut has_sector_data = false;
    while !remaining.is_empty() {
        let header = remaining.get(..HEADER_BYTES).ok_or(MalformedImage)?;
        let disk_bytes =
            u32::from_le_bytes([header[0x1c], header[0x1d], header[0x1e], header[0x1f]]) as usize;
        if disk_bytes < HEADER_BYTES || !known_disk_type(header[0x1b]) {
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

fn validate_disk(disk: &[u8]) -> Result<bool, CartridgeHashError> {
    use CartridgeHashError::MalformedImage;

    let mut start = None;
    let mut has_sector_data = false;
    let (entries, _) = disk[TRACK_TABLE_START..HEADER_BYTES].as_chunks::<4>();
    for position in entries
        .iter()
        .map(|&entry| u32::from_le_bytes(entry) as usize)
        .filter(|&position| position != 0)
        .chain([disk.len()])
    {
        if !(HEADER_BYTES..=disk.len()).contains(&position) {
            return Err(MalformedImage);
        }
        if let Some(start) = start {
            has_sector_data |= validate_track(disk.get(start..position).ok_or(MalformedImage)?)?;
        } else if position != HEADER_BYTES {
            return Err(MalformedImage);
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
    use super::{CartridgeHashError, HEADER_BYTES, SECTOR_HEADER_BYTES, hash_pc88_disk};

    #[test]
    fn hashes_all_disks_and_rejects_a_malformed_second_disk() {
        let disk_bytes = (HEADER_BYTES + SECTOR_HEADER_BYTES + 128) as u32;
        let mut disk = vec![0; disk_bytes as usize];
        disk[..4].copy_from_slice(b"Test");
        disk[0x1c..0x20].copy_from_slice(&disk_bytes.to_le_bytes());
        disk[0x20..0x24].copy_from_slice(&(HEADER_BYTES as u32).to_le_bytes());
        disk[HEADER_BYTES + 2] = 1;
        disk[HEADER_BYTES + 4] = 1;
        disk[HEADER_BYTES + 14] = 128;
        *disk.last_mut().unwrap() = 0xa5;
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
}

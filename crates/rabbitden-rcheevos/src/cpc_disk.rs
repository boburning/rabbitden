use super::{CartridgeHashError, hash_cartridge, rabbitden_hash_cpc_disk};

const HEADER_BYTES: usize = 0x100;
const TRACK_HEADER: &[u8] = b"Track-Info\r\n";
const SECTOR_TABLE_OFFSET: usize = 0x18;
const OFFSET_HEADER: &[u8] = b"Offset-Info\r\n\0\0";

/// Hash a CPCEMU DSK or extended DSK image with complete track and sector data.
pub fn hash_cpc_disk(image: &[u8]) -> Result<String, CartridgeHashError> {
    use CartridgeHashError::{MalformedImage, UnsupportedFormat};

    let extended = if image.starts_with(b"EXTENDED CPC DSK File\r\nDisk-Info\r\n") {
        true
    } else if image.starts_with(b"MV - CPCEMU Disk-File\r\nDisk-Info\r\n") {
        false
    } else {
        return Err(UnsupportedFormat);
    };
    let (header, mut remaining) = image.split_at_checked(HEADER_BYTES).ok_or(MalformedImage)?;
    let tracks = usize::from(header[0x30]);
    // Extended images may request random data errors in the high bit.
    let sides = usize::from(if extended {
        header[0x31] & 0x7f
    } else {
        header[0x31]
    });
    if !(1..=102).contains(&tracks) || !(1..=2).contains(&sides) {
        return Err(MalformedImage);
    }
    let standard_track_bytes = usize::from(u16::from_le_bytes([header[0x32], header[0x33]]));
    let track_count = tracks * sides;
    let mut offset_count = track_count;
    let mut has_sector_data = false;
    for index in 0..track_count {
        let track_bytes = if extended {
            usize::from(header[0x34 + index]) * HEADER_BYTES
        } else {
            standard_track_bytes
        };
        if extended && track_bytes == 0 {
            continue;
        }
        let (track, tail) = remaining
            .split_at_checked(track_bytes)
            .ok_or(MalformedImage)?;
        let (sector_count, sector_bytes) = validate_track(track, extended)?;
        has_sector_data |= sector_bytes != 0;
        offset_count += sector_count;
        remaining = tail;
    }
    // Extended files can end with one position per track and sector,
    // including a position for each unformatted track in the size table.
    if extended && let Some(offsets) = remaining.strip_prefix(OFFSET_HEADER) {
        if offsets.len() != 2 * offset_count {
            return Err(MalformedImage);
        }
        remaining = &[];
    }
    if !has_sector_data || !remaining.is_empty() {
        return Err(MalformedImage);
    }

    hash_cartridge(image, rabbitden_hash_cpc_disk)
}

fn validate_track(track: &[u8], extended: bool) -> Result<(usize, usize), CartridgeHashError> {
    use CartridgeHashError::MalformedImage;

    let fixed_header = track.get(..SECTOR_TABLE_OFFSET).ok_or(MalformedImage)?;
    if !fixed_header.starts_with(TRACK_HEADER) {
        return Err(MalformedImage);
    }
    let sector_count = usize::from(fixed_header[0x15]);
    let table_end = SECTOR_TABLE_OFFSET + 8 * sector_count;
    // SAMdisk extends the sector table past the first page when needed.
    let header_bytes = if extended {
        table_end.next_multiple_of(HEADER_BYTES)
    } else {
        HEADER_BYTES
    };
    let (header, data) = track.split_at_checked(header_bytes).ok_or(MalformedImage)?;
    let sector_table = header
        .get(SECTOR_TABLE_OFFSET..table_end)
        .ok_or(MalformedImage)?;
    let sector_bytes = if extended {
        // Each extended descriptor stores the actual byte count, including
        // repeated copies of weak sectors when present.
        sector_table
            .as_chunks::<8>()
            .0
            .iter()
            .map(|sector| usize::from(u16::from_le_bytes([sector[6], sector[7]])))
            .sum()
    } else {
        let size_code = header[0x14];
        if size_code > 8 {
            return Err(MalformedImage);
        }
        sector_count * (128 << size_code)
    };
    if sector_bytes > data.len() {
        return Err(MalformedImage);
    }
    Ok((sector_count, sector_bytes))
}

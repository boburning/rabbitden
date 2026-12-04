use super::{CartridgeHashError, hash_cartridge, rabbitden_hash_cpc_disk};

const HEADER_BYTES: usize = 0x100;
const TRACK_HEADER: &[u8] = b"Track-Info\r\n";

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
    let mut has_sector_data = false;
    for index in 0..tracks * sides {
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
        has_sector_data |= validate_track(track, extended)?;
        remaining = tail;
    }
    if !has_sector_data || !remaining.is_empty() {
        return Err(MalformedImage);
    }

    hash_cartridge(image, rabbitden_hash_cpc_disk)
}

fn validate_track(track: &[u8], extended: bool) -> Result<bool, CartridgeHashError> {
    use CartridgeHashError::MalformedImage;

    let (header, data) = track.split_at_checked(HEADER_BYTES).ok_or(MalformedImage)?;
    if !header.starts_with(TRACK_HEADER) {
        return Err(MalformedImage);
    }
    let sector_count = usize::from(header[0x15]);
    let sector_table = header
        .get(0x18..0x18 + 8 * sector_count)
        .ok_or(MalformedImage)?;
    let sector_bytes = if extended {
        // Each extended descriptor stores the actual byte count, including
        // repeated copies of weak sectors when present.
        sector_table
            .chunks_exact(8)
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
    Ok(sector_bytes != 0)
}

use super::{CartridgeHashError, TRACKS};

const TRACK_BYTES: usize = 6656;
pub(super) const IMAGE_BYTES: usize = TRACKS * TRACK_BYTES;
const SECTORS: usize = 13;
const ADDRESS_PROLOG: &[u8] = b"\xd5\xaa\xb5";
const DATA_PROLOG: &[u8] = b"\xd5\xaa\xad";
const EPILOG: &[u8] = b"\xde\xaa";
const ADDRESS_FIELD_BYTES: usize = 14;
const GCR_DATA_AND_CHECKSUM_BYTES: usize = 411;

// The values in the DOS 3.2 five-and-three GCR table, in decoded order.
const GCR: [u8; 32] = [
    0xab, 0xad, 0xae, 0xaf, 0xb5, 0xb6, 0xb7, 0xba, 0xbb, 0xbd, 0xbe, 0xbf, 0xd6, 0xd7, 0xda, 0xdb,
    0xdd, 0xde, 0xdf, 0xea, 0xeb, 0xed, 0xee, 0xef, 0xf5, 0xf6, 0xf7, 0xfa, 0xfb, 0xfd, 0xfe, 0xff,
];

pub(super) fn validate(image: &[u8]) -> Result<(), CartridgeHashError> {
    if !image
        .windows(ADDRESS_PROLOG.len())
        .any(|window| window == ADDRESS_PROLOG)
        || image.windows(3).any(|window| window == b"\xd5\xaa\x96")
    {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    // Each track is circular. Include its start when validating a sector that crosses the seam.
    let mut circular = [0; TRACK_BYTES * 2];
    for (track, bytes) in image.chunks_exact(TRACK_BYTES).enumerate() {
        circular[..TRACK_BYTES].copy_from_slice(bytes);
        circular[TRACK_BYTES..].copy_from_slice(bytes);
        if !valid_track(&circular, track as u8) {
            return Err(CartridgeHashError::MalformedImage);
        }
    }
    Ok(())
}

fn valid_track(circular: &[u8], track: u8) -> bool {
    let headers: Vec<_> = circular[..TRACK_BYTES + ADDRESS_PROLOG.len() - 1]
        .windows(ADDRESS_PROLOG.len())
        .enumerate()
        .filter_map(|(offset, bytes)| (bytes == ADDRESS_PROLOG).then_some(offset))
        .take(SECTORS + 1)
        .collect();
    let Ok(headers) = <[usize; SECTORS]>::try_from(headers.as_slice()) else {
        return false;
    };
    let ends = headers[1..]
        .iter()
        .copied()
        .chain([headers[0] + TRACK_BYTES]);
    let mut seen = 0u16;
    for (start, end) in headers.into_iter().zip(ends) {
        let Some(sector) = valid_sector(&circular[start..end], track) else {
            return false;
        };
        let bit = 1u16 << sector;
        if seen & bit != 0 {
            return false;
        }
        seen |= bit;
    }
    true
}

fn valid_sector(bytes: &[u8], track: u8) -> Option<u8> {
    let address: &[u8; 8] = bytes.get(3..11)?.try_into().ok()?;
    let [volume, encoded_track, sector, checksum] = [
        unpack_address_byte(address[0], address[1])?,
        unpack_address_byte(address[2], address[3])?,
        unpack_address_byte(address[4], address[5])?,
        unpack_address_byte(address[6], address[7])?,
    ];
    if encoded_track != track
        || usize::from(sector) >= SECTORS
        || checksum != volume ^ encoded_track ^ sector
        || bytes.get(11..13)? != EPILOG
    {
        return None;
    }
    let sector_data = bytes.get(ADDRESS_FIELD_BYTES..)?;
    let mut fields = sector_data
        .windows(DATA_PROLOG.len())
        .enumerate()
        .filter_map(|(offset, bytes)| (bytes == DATA_PROLOG).then_some(offset));
    let start = fields.next()?;
    if fields.next().is_some() {
        return None;
    }
    let start = start + DATA_PROLOG.len();
    let end = start + GCR_DATA_AND_CHECKSUM_BYTES;
    if sector_data.get(end..end + EPILOG.len())? != EPILOG {
        return None;
    }
    let checksum = sector_data
        .get(start..end)?
        .iter()
        .try_fold(0, |checksum, byte| {
            GCR.binary_search(byte).ok().map(|value| checksum ^ value)
        })?;
    (checksum == 0).then_some(sector)
}

fn unpack_address_byte(high: u8, low: u8) -> Option<u8> {
    let value = ((high << 1) | 1) & low;
    (high == ((value >> 1) | 0xaa) && low == (value | 0xaa)).then_some(value)
}

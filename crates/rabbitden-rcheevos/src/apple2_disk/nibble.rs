use super::{CartridgeHashError, TRACKS};

const NIB_TRACK_BYTES: usize = 6656;
const NB2_TRACK_BYTES: usize = 6384;
pub(super) const NIB_IMAGE_BYTES: usize = TRACKS * NIB_TRACK_BYTES;
const NB2_IMAGE_BYTES: usize = TRACKS * NB2_TRACK_BYTES;
const PROLOG_BYTES: usize = 3;
const DATA_PROLOG: &[u8] = b"\xd5\xaa\xad";
const EPILOG: &[u8] = b"\xde\xaa";
const ADDRESS_FIELD_BYTES: usize = 14;

#[derive(Clone, Copy, PartialEq, Eq)]
struct SectorFormat {
    address_prolog: &'static [u8; PROLOG_BYTES],
    sectors: usize,
    encoded_bytes: usize,
    // The GCR alphabet in decoded order.
    gcr: &'static [u8],
}

const FIVE_AND_THREE: SectorFormat = SectorFormat {
    address_prolog: b"\xd5\xaa\xb5",
    sectors: 13,
    encoded_bytes: 411,
    gcr: &[
        0xab, 0xad, 0xae, 0xaf, 0xb5, 0xb6, 0xb7, 0xba, 0xbb, 0xbd, 0xbe, 0xbf, 0xd6, 0xd7, 0xda,
        0xdb, 0xdd, 0xde, 0xdf, 0xea, 0xeb, 0xed, 0xee, 0xef, 0xf5, 0xf6, 0xf7, 0xfa, 0xfb, 0xfd,
        0xfe, 0xff,
    ],
};

const SIX_AND_TWO: SectorFormat = SectorFormat {
    address_prolog: b"\xd5\xaa\x96",
    sectors: 16,
    encoded_bytes: 343,
    gcr: &[
        0x96, 0x97, 0x9a, 0x9b, 0x9d, 0x9e, 0x9f, 0xa6, 0xa7, 0xab, 0xac, 0xad, 0xae, 0xaf, 0xb2,
        0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb9, 0xba, 0xbb, 0xbc, 0xbd, 0xbe, 0xbf, 0xcb, 0xcd, 0xce,
        0xcf, 0xd3, 0xd6, 0xd7, 0xd9, 0xda, 0xdb, 0xdc, 0xdd, 0xde, 0xdf, 0xe5, 0xe6, 0xe7, 0xe9,
        0xea, 0xeb, 0xec, 0xed, 0xee, 0xef, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf9, 0xfa, 0xfb,
        0xfc, 0xfd, 0xfe, 0xff,
    ],
};

pub(super) fn extension(image: &[u8]) -> Result<&'static str, CartridgeHashError> {
    let (track_bytes, mut expected, extension) = match image.len() {
        NIB_IMAGE_BYTES => (NIB_TRACK_BYTES, None, "nib"),
        NB2_IMAGE_BYTES => (NB2_TRACK_BYTES, Some(SIX_AND_TWO), "nb2"),
        _ => return Err(CartridgeHashError::UnsupportedFormat),
    };
    // Each track is circular. Include its start when validating a sector that crosses the seam.
    let mut circular = [0; NIB_TRACK_BYTES * 2];
    for (track, bytes) in image.chunks_exact(track_bytes).enumerate() {
        // Some emulators pad a gap with zeroes. Encoded fields still require valid nibbles.
        if bytes.iter().any(|&byte| byte != 0 && byte & 0x80 == 0) {
            return Err(CartridgeHashError::MalformedImage);
        }
        let doubled = &mut circular[..track_bytes * 2];
        doubled[..track_bytes].copy_from_slice(bytes);
        doubled[track_bytes..].copy_from_slice(bytes);
        let prologs = track_prologs(doubled, track_bytes);
        let format = match (
            prologs
                .clone()
                .any(|bytes| bytes == FIVE_AND_THREE.address_prolog),
            prologs
                .clone()
                .any(|bytes| bytes == SIX_AND_TWO.address_prolog),
        ) {
            (true, false) => FIVE_AND_THREE,
            (false, true) => SIX_AND_TWO,
            (true, true) => return Err(CartridgeHashError::UnsupportedFormat),
            (false, false) => return Err(CartridgeHashError::MalformedImage),
        };
        if expected.is_some_and(|expected| expected != format) {
            return Err(CartridgeHashError::UnsupportedFormat);
        }
        expected = Some(format);
        if !valid_track(doubled, track_bytes, track as u8, format) {
            return Err(CartridgeHashError::MalformedImage);
        }
    }
    Ok(extension)
}

fn track_prologs(circular: &[u8], track_bytes: usize) -> std::slice::Windows<'_, u8> {
    circular[..track_bytes + PROLOG_BYTES - 1].windows(PROLOG_BYTES)
}

fn valid_track(circular: &[u8], track_bytes: usize, track: u8, format: SectorFormat) -> bool {
    let headers: Vec<_> = track_prologs(circular, track_bytes)
        .enumerate()
        .filter_map(|(offset, bytes)| (bytes == format.address_prolog).then_some(offset))
        .take(format.sectors + 1)
        .collect();
    if headers.len() != format.sectors {
        return false;
    }
    let ends = headers[1..]
        .iter()
        .copied()
        .chain([headers[0] + track_bytes]);
    let mut seen = 0u16;
    for (start, end) in headers.iter().copied().zip(ends) {
        let Some(sector) = valid_sector(&circular[start..end], track, format) else {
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

fn valid_sector(bytes: &[u8], track: u8, format: SectorFormat) -> Option<u8> {
    let address: &[u8; 8] = bytes.get(3..11)?.try_into().ok()?;
    let [volume, encoded_track, sector, checksum] = [
        unpack_address_byte(address[0], address[1])?,
        unpack_address_byte(address[2], address[3])?,
        unpack_address_byte(address[4], address[5])?,
        unpack_address_byte(address[6], address[7])?,
    ];
    if encoded_track != track
        || usize::from(sector) >= format.sectors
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
    let end = start + format.encoded_bytes;
    if sector_data.get(end..end + EPILOG.len())? != EPILOG {
        return None;
    }
    let checksum = sector_data
        .get(start..end)?
        .iter()
        .try_fold(0, |checksum, byte| {
            format
                .gcr
                .binary_search(byte)
                .ok()
                .map(|value| checksum ^ value)
        })?;
    (checksum == 0).then_some(sector)
}

fn unpack_address_byte(high: u8, low: u8) -> Option<u8> {
    let value = ((high << 1) | 1) & low;
    (high == ((value >> 1) | 0xaa) && low == (value | 0xaa)).then_some(value)
}

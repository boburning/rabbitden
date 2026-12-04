use crate::{
    CartridgeHashError, hash_cartridge, rabbitden_hash_arduboy_hex, rabbitden_hash_arduboy_package,
};
use std::io::{Cursor, Write};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

const FLASH_BYTES: u64 = 32 * 1024;
const MAX_RECORD_BYTES: usize = 255 + 5;
// The pinned filename route only buffers the first 64 MiB.
const MAX_HEX_BYTES: usize = 64 * 1024 * 1024;

/// Classify a regular package entry using the pinned ZIP hasher's name filter.
pub fn arduboy_package_member_extension(name: &[u8]) -> Option<&'static str> {
    if name.len() <= 4 {
        return None;
    }
    let suffix = &name[name.len() - 4..];
    if suffix.eq_ignore_ascii_case(b".hex") {
        Some("hex")
    } else if suffix.eq_ignore_ascii_case(b".bin") {
        Some("bin")
    } else {
        None
    }
}

/// Hash the verified program, FX data and optional save records with the pinned
/// package algorithm. Feed the C reader a stored ZIP written from these records.
pub fn hash_arduboy_package(members: &[(&str, &[u8])]) -> Result<String, CartridgeHashError> {
    use CartridgeHashError::{EngineRejected, MalformedImage, UnsupportedFormat};

    if !(1..=3).contains(&members.len()) {
        return Err(UnsupportedFormat);
    }
    let mut programs = 0;
    let total = members.iter().try_fold(22_usize, |size, (name, data)| {
        let extension = arduboy_package_member_extension(name.as_bytes());
        if name.is_empty()
            || name.len() > u16::MAX as usize
            || name.chars().any(char::is_control)
            || name.contains(['\\', ':'])
            || name.split('/').any(|part| matches!(part, "" | "." | ".."))
            || data.is_empty()
            || extension.is_none()
        {
            return Err(MalformedImage);
        }
        if extension == Some("hex") {
            validate_arduboy_hex(data)?;
            programs += 1;
        }
        size.checked_add(data.len())
            .and_then(|size| size.checked_add(2 * name.len() + 128))
            .filter(|size| *size <= MAX_HEX_BYTES)
            .ok_or(UnsupportedFormat)
    })?;
    if programs != 1 {
        return Err(MalformedImage);
    }
    let mut archive = ZipWriter::new(Cursor::new(Vec::with_capacity(total)));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for (name, data) in members {
        archive
            .start_file(*name, options)
            .map_err(|_| EngineRejected)?;
        archive.write_all(data).map_err(|_| EngineRejected)?;
    }
    let package = archive.finish().map_err(|_| EngineRejected)?.into_inner();
    hash_cartridge(&package, rabbitden_hash_arduboy_package)
}

/// Hash a standalone Arduboy Intel HEX program. Preserve the original text for
/// the pinned algorithm, which owns line-ending normalization.
pub fn hash_arduboy_hex(image: &[u8]) -> Result<String, CartridgeHashError> {
    validate_arduboy_hex(image)?;
    hash_cartridge(image, rabbitden_hash_arduboy_hex)
}

fn validate_arduboy_hex(image: &[u8]) -> Result<(), CartridgeHashError> {
    use CartridgeHashError::{MalformedImage, UnsupportedFormat};

    if image.len() > MAX_HEX_BYTES || !image.starts_with(b":") {
        return Err(UnsupportedFormat);
    }

    let mut remaining = image;
    let mut base = 0_u64;
    let mut has_data = false;
    let mut decoded = [0; MAX_RECORD_BYTES];
    while !remaining.is_empty() {
        let (line, tail) = next_line(remaining);
        remaining = tail;
        let record = parse_record(line, &mut decoded).ok_or(MalformedImage)?;
        let [_, hi, lo, kind, data @ .., _checksum] = record else {
            return Err(MalformedImage);
        };
        let address = u64::from(u16::from_be_bytes([*hi, *lo]));
        match kind {
            0 => {
                if base + address + data.len() as u64 > FLASH_BYTES {
                    return Err(UnsupportedFormat);
                }
                has_data |= !data.is_empty();
            }
            1 if address == 0 && data.is_empty() && has_data && remaining.is_empty() => {
                return Ok(());
            }
            2 | 4 if address == 0 => {
                let extended: &[u8; 2] = data.try_into().map_err(|_| MalformedImage)?;
                let shift = if *kind == 2 { 4 } else { 16 };
                base = u64::from(u16::from_be_bytes(*extended)) << shift;
            }
            3 | 5 if address == 0 && data.len() == 4 => {}
            _ => return Err(MalformedImage),
        }
    }
    Err(MalformedImage)
}

fn next_line(bytes: &[u8]) -> (&[u8], &[u8]) {
    let Some(index) = bytes.iter().position(|byte| matches!(byte, b'\r' | b'\n')) else {
        return (bytes, &[]);
    };
    let (line, ending) = bytes.split_at(index);
    let ending_bytes = if ending.starts_with(b"\r\n") { 2 } else { 1 };
    (line, &ending[ending_bytes..])
}

fn parse_record<'a>(line: &[u8], buffer: &'a mut [u8; MAX_RECORD_BYTES]) -> Option<&'a [u8]> {
    let digits = line.strip_prefix(b":")?;
    let (pairs, remainder) = digits.as_chunks::<2>();
    if !remainder.is_empty() || !(5..=buffer.len()).contains(&pairs.len()) {
        return None;
    }
    let record = &mut buffer[..pairs.len()];
    for (&[hi, lo], decoded) in pairs.iter().zip(record.iter_mut()) {
        let hi = char::from(hi).to_digit(16)?;
        let lo = char::from(lo).to_digit(16)?;
        *decoded = ((hi << 4) | lo) as u8;
    }
    if usize::from(record[0]) + 5 != record.len()
        || record.iter().copied().fold(0_u8, u8::wrapping_add) != 0
    {
        return None;
    }
    Some(record)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arduboy_hashes_original_text_with_upstream_newline_rules() {
        let expected = "3fc711420a7380c5b4fe29627d90df6e";
        for image in [
            b":040000000C9400005C\n:00000001FF\n".as_slice(),
            b":040000000C9400005C\r\n:00000001FF\r\n",
            b":040000000C9400005C\r:00000001FF",
        ] {
            assert_eq!(hash_arduboy_hex(image).as_deref(), Ok(expected));
        }
        let lower_case = b":040000000c9400005c\n:00000001ff\n";
        assert_ne!(hash_arduboy_hex(lower_case).unwrap(), expected);
    }

    #[test]
    fn arduboy_requires_complete_records_in_the_device_flash_range() {
        use CartridgeHashError::{MalformedImage, UnsupportedFormat};

        for image in [
            b":040000000C9400005D\n:00000001FF".as_slice(),
            b":040000000C94005C\n:00000001FF",
            b":040000000C9400005C",
            b":00000001FF",
            b":040000000C9400005C\n:00000001FF\n:00000001FF",
        ] {
            assert_eq!(hash_arduboy_hex(image), Err(MalformedImage));
        }
        assert!(hash_arduboy_hex(b":017FFF000081\n:00000001FF").is_ok());
        assert_eq!(
            hash_arduboy_hex(b":01800000007F\n:00000001FF"),
            Err(UnsupportedFormat)
        );
        assert_eq!(
            hash_arduboy_hex(b":020000040001F9\n:040000000C9400005C\n:00000001FF"),
            Err(UnsupportedFormat)
        );
    }

    #[test]
    fn arduboy_refuses_text_beyond_the_pinned_file_hash_limit() {
        let oversized = vec![b':'; MAX_HEX_BYTES + 1];
        assert_eq!(
            hash_arduboy_hex(&oversized),
            Err(CartridgeHashError::UnsupportedFormat)
        );
    }
}

//! Resource-only preflight for ordinary 7z encoded headers.
//!
//! sevenz-rust2 0.27 has no separate decoded-header/metadata count budget:
//! its single memory argument also caps LZMA dictionaries, and ExtractLimits
//! runs after metadata allocation. A 128 KiB dictionary cap rejects normal
//! compressed headers. This guard reads only size declarations before letting
//! the library parse the unchanged archive and verify every relevant CRC.
//! Qualified encoded headers have one packed stream/block with a simple
//! single-input/single-output coder chain. Other layouts remain explicit.

use super::super::{read_at, read_error};
use super::{ArchiveReadError, ArchiveResource, check_limit};
use flate2::Crc;
use sevenz_rust2::EncoderMethod;
use std::io::{Read, Seek, SeekFrom};

pub(super) fn check(
    source: &mut (impl Read + Seek),
    length: u64,
    max_header: u64,
) -> Result<(), ArchiveReadError> {
    let start = read_at::<32>(source, 0)?;
    if start[6] != 0 {
        return Err(ArchiveReadError::UnsupportedLayout);
    }
    // Preserve corruption classification before interpreting an unsupported
    // layout or a resource declaration. Reuse the installed CRC implementation.
    let expected_start = u32::from_le_bytes(
        start[8..12]
            .try_into()
            .map_err(|_| ArchiveReadError::Corrupt)?,
    );
    check_crc(&start[12..32], expected_start)?;
    let offset = u64::from_le_bytes(
        start[12..20]
            .try_into()
            .map_err(|_| ArchiveReadError::Corrupt)?,
    );
    let size = u64::from_le_bytes(
        start[20..28]
            .try_into()
            .map_err(|_| ArchiveReadError::Corrupt)?,
    );
    check_limit(size, max_header, ArchiveResource::MetadataBytes)?;
    let offset = 32_u64
        .checked_add(offset)
        .ok_or(ArchiveReadError::Corrupt)?;
    let end = offset.checked_add(size).ok_or(ArchiveReadError::Corrupt)?;
    if end > length {
        return Err(ArchiveReadError::Corrupt);
    }
    source.seek(SeekFrom::Start(offset)).map_err(read_error)?;
    let mut header = Vec::new();
    source
        .take(size)
        .read_to_end(&mut header)
        .map_err(read_error)?;
    if header.len() as u64 != size {
        return Err(ArchiveReadError::Corrupt);
    }
    let expected_header = u32::from_le_bytes(
        start[28..32]
            .try_into()
            .map_err(|_| ArchiveReadError::Corrupt)?,
    );
    check_crc(&header, expected_header)?;
    let mut input = Header(&header);
    match input.byte()? {
        0x01 => return Ok(()), // Raw header is already bounded by its physical size.
        0x17 => {}
        _ => return Err(ArchiveReadError::Corrupt),
    }

    input.expect(0x06)?; // PackInfo.
    input.number()?; // Pack position; upstream checks the physical range.
    if input.number()? != 1 {
        return Err(ArchiveReadError::UnsupportedLayout);
    }
    input.expect(0x09)?;
    input.number()?; // Packed length; bounded input is handled by upstream.
    input.optional_crc_end()?; // PackInfo end.

    input.expect(0x07)?; // UnpackInfo.
    input.expect(0x0b)?; // Folder.
    if input.number()? != 1 || input.byte()? != 0 {
        return Err(ArchiveReadError::UnsupportedLayout);
    }
    let coders = input.number()?;
    if !(1..=4).contains(&coders) {
        return Err(ArchiveReadError::UnsupportedLayout);
    }
    let mut compression_stages = 0;
    for _ in 0..coders {
        let flags = input.byte()?;
        if flags & 0xc0 != 0 || flags & 0x0f == 0 {
            return Err(ArchiveReadError::UnsupportedLayout);
        }
        let method = input.take(usize::from(flags & 0x0f))?;
        if method == EncoderMethod::ID_AES256_SHA256 {
            return Err(ArchiveReadError::Encrypted);
        }
        if matches!(method, EncoderMethod::ID_LZMA | EncoderMethod::ID_LZMA2) {
            compression_stages += 1;
        }
        if flags & 0x10 != 0 && (input.number()? != 1 || input.number()? != 1) {
            return Err(ArchiveReadError::UnsupportedLayout);
        }
        if flags & 0x20 != 0 {
            let properties =
                usize::try_from(input.number()?).map_err(|_| ArchiveReadError::Corrupt)?;
            input.take(properties)?;
        }
    }
    if compression_stages > 1 {
        return Err(ArchiveReadError::UnsupportedLayout);
    }
    for _ in 1..coders {
        // Bind pairs. All coders are 1-in/1-out, so there is one packed input.
        if input.number()? >= coders || input.number()? >= coders {
            return Err(ArchiveReadError::Corrupt);
        }
    }
    input.expect(0x0c)?;
    for _ in 0..coders {
        check_limit(input.number()?, max_header, ArchiveResource::MetadataBytes)?;
    }
    let has_block_crc = input.optional_crc_end()?;
    let mut next = input.byte()?;
    if next == 0x08 {
        // Optional SubStreamsInfo for this one header stream.
        next = input.byte()?;
        if next == 0x0d {
            if input.number()? != 1 {
                return Err(ArchiveReadError::UnsupportedLayout);
            }
            next = input.byte()?;
        }
        if next == 0x09 {
            // With one substream the size comes from the folder.
            next = input.byte()?;
        }
        if next == 0x0a {
            if !has_block_crc {
                input.crc()?;
            }
            next = input.byte()?;
        }
        if next != 0 {
            return Err(ArchiveReadError::UnsupportedLayout);
        }
        next = input.byte()?;
    }
    if next != 0 || !input.0.is_empty() {
        return Err(ArchiveReadError::UnsupportedLayout);
    }
    Ok(())
}

struct Header<'a>(&'a [u8]);

fn check_crc(bytes: &[u8], expected: u32) -> Result<(), ArchiveReadError> {
    let mut crc = Crc::new();
    crc.update(bytes);
    if crc.sum() == expected {
        Ok(())
    } else {
        Err(ArchiveReadError::Corrupt)
    }
}

impl<'a> Header<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], ArchiveReadError> {
        let result = self.0.get(..count).ok_or(ArchiveReadError::Corrupt)?;
        self.0 = self.0.get(count..).ok_or(ArchiveReadError::Corrupt)?;
        Ok(result)
    }

    fn byte(&mut self) -> Result<u8, ArchiveReadError> {
        Ok(self.take(1)?[0])
    }

    fn expect(&mut self, wanted: u8) -> Result<(), ArchiveReadError> {
        if self.byte()? == wanted {
            Ok(())
        } else {
            Err(ArchiveReadError::UnsupportedLayout)
        }
    }

    fn number(&mut self) -> Result<u64, ArchiveReadError> {
        let first = self.byte()?;
        let mut mask = 0x80;
        let mut value = 0_u64;
        for shift in 0..8 {
            if first & mask == 0 {
                return Ok(value | (u64::from(first & (mask - 1)) << (8 * shift)));
            }
            value |= u64::from(self.byte()?) << (8 * shift);
            mask >>= 1;
        }
        Ok(value)
    }

    fn crc(&mut self) -> Result<bool, ArchiveReadError> {
        let all = self.byte()?;
        let defined = all != 0 || self.byte()? & 0x80 != 0;
        if defined {
            self.take(4)?;
        }
        Ok(defined)
    }

    fn optional_crc_end(&mut self) -> Result<bool, ArchiveReadError> {
        let mut next = self.byte()?;
        let mut defined = false;
        if next == 0x0a {
            defined = self.crc()?;
            next = self.byte()?;
        }
        if next != 0 {
            return Err(ArchiveReadError::UnsupportedLayout);
        }
        Ok(defined)
    }
}

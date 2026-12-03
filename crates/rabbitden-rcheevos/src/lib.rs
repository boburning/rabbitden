//! Safe entry point for the pinned rcheevos NES ROM algorithm.

use std::ffi::c_int;

pub const VERSION: &str = "12.5.0";

const HEADER_BYTES: usize = 16;
const TRAINER_BYTES: usize = 512;
const PRG_BANK_BYTES: usize = 16 * 1024;
const CHR_BANK_BYTES: usize = 8 * 1024;
pub const MAX_INES_BYTES: usize =
    HEADER_BYTES + TRAINER_BYTES + u8::MAX as usize * (PRG_BANK_BYTES + CHR_BANK_BYTES);

#[derive(Debug, PartialEq, Eq)]
pub enum NesHashError {
    UnsupportedFormat,
    MalformedImage,
    EngineRejected,
}

#[allow(unsafe_code, reason = "One entry point into the pinned C hash library")]
unsafe extern "C" {
    fn rabbitden_hash_nes(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
}

/// Calculate the official hash for a conventional iNES image.
/// A hash alone does not establish a match in the RetroAchievements catalog.
#[allow(
    unsafe_code,
    reason = "The validated slices stay live for the synchronous C call"
)]
pub fn hash_ines(image: &[u8]) -> Result<String, NesHashError> {
    if !image.starts_with(b"NES\x1a") {
        return Err(NesHashError::UnsupportedFormat);
    }
    let header = image
        .get(..HEADER_BYTES)
        .ok_or(NesHashError::MalformedImage)?;
    if header[7] & 0x0f != 0 {
        // NES 2.0 and nonstandard console types have different length rules.
        return Err(NesHashError::UnsupportedFormat);
    }
    let trainer = usize::from(header[6] & 4 != 0) * TRAINER_BYTES;
    let prg = usize::from(header[4]) * PRG_BANK_BYTES;
    let chr = usize::from(header[5]) * CHR_BANK_BYTES;
    let expected = HEADER_BYTES + trainer + prg + chr;
    if prg == 0 || image.len() < expected {
        return Err(NesHashError::MalformedImage);
    }
    if image.len() > expected {
        return Err(NesHashError::UnsupportedFormat);
    }
    let mut hash = [0_u8; 33];
    // SAFETY: input is a complete nonempty iNES buffer. C writes at most 33
    // bytes and neither retains these pointers nor opens a pathname.
    let result = unsafe { rabbitden_hash_nes(image.as_ptr(), image.len(), hash.as_mut_ptr()) };
    if result == 0
        || hash[32] != 0
        || !hash[..32]
            .iter()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err(NesHashError::EngineRejected);
    }
    String::from_utf8(hash[..32].to_vec()).map_err(|_| NesHashError::EngineRejected)
}

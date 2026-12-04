//! Safe entry point for the pinned rcheevos cartridge algorithms.

use std::{ffi::c_int, sync::Mutex};

pub const VERSION: &str = "12.5.0";

const HEADER_BYTES: usize = 16;
const TRAINER_BYTES: usize = 512;
const PRG_BANK_BYTES: usize = 16 * 1024;
const CHR_BANK_BYTES: usize = 8 * 1024;
pub const MAX_INES_BYTES: usize =
    HEADER_BYTES + TRAINER_BYTES + u8::MAX as usize * (PRG_BANK_BYTES + CHR_BANK_BYTES);

const GAME_BOY_BASE_BYTES: usize = 32 * 1024;
pub const MAX_GAME_BOY_BYTES: usize = GAME_BOY_BASE_BYTES << 8;
pub const MAX_GAME_BOY_ADVANCE_BYTES: usize = 32 * 1024 * 1024;
const SNES_COPIER_HEADER_BYTES: usize = 512;
const SNES_HASH_ALIGNMENT_BYTES: usize = 8192;
pub const MAX_SNES_BYTES: usize = 8 * 1024 * 1024 + SNES_COPIER_HEADER_BYTES;
pub const MAX_MEGA_DRIVE_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_NINTENDO64_BYTES: usize = 64 * 1024 * 1024;
const NINTENDO64_BOOT_END: usize = 0x1000;
const SGDK_ROM_ALIGNMENT_BYTES: usize = 128 * 1024;
const SGDK_STANDARD_ROM_END: u32 = 0x000f_ffff;

#[derive(Debug, PartialEq, Eq)]
pub enum CartridgeHashError {
    UnsupportedFormat,
    MalformedImage,
    EngineRejected,
}

#[allow(
    unsafe_code,
    reason = "Cartridge entry points into the pinned C hash library"
)]
unsafe extern "C" {
    fn rabbitden_hash_nes(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_game_boy(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_game_boy_color(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_game_boy_advance(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_snes(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_mega_drive(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_nintendo64(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
}

/// Calculate the official hash for a conventional iNES image.
/// A hash alone does not establish a match in the RetroAchievements catalog.
pub fn hash_ines(image: &[u8]) -> Result<String, CartridgeHashError> {
    if !image.starts_with(b"NES\x1a") {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    let header = image
        .get(..HEADER_BYTES)
        .ok_or(CartridgeHashError::MalformedImage)?;
    if header[7] & 0x0f != 0 {
        // NES 2.0 and nonstandard console types have different length rules.
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    let trainer = usize::from(header[6] & 4 != 0) * TRAINER_BYTES;
    let prg = usize::from(header[4]) * PRG_BANK_BYTES;
    let chr = usize::from(header[5]) * CHR_BANK_BYTES;
    let expected = HEADER_BYTES + trainer + prg + chr;
    if prg == 0 || image.len() < expected {
        return Err(CartridgeHashError::MalformedImage);
    }
    if image.len() > expected {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    hash_cartridge(image, rabbitden_hash_nes)
}

/// Hash a Game Boy image after checking its header checksum, CGB flag, and declared ROM length.
pub fn hash_game_boy(image: &[u8]) -> Result<String, CartridgeHashError> {
    validate_game_boy_image(image, false)?;
    hash_cartridge(image, rabbitden_hash_game_boy)
}

/// Hash a dual-mode or Game Boy Color-only image with the Game Boy Color system.
pub fn hash_game_boy_color(image: &[u8]) -> Result<String, CartridgeHashError> {
    validate_game_boy_image(image, true)?;
    hash_cartridge(image, rabbitden_hash_game_boy_color)
}

/// Hash a Game Boy Advance image with the fixed header byte and valid complement checksum.
pub fn hash_game_boy_advance(image: &[u8]) -> Result<String, CartridgeHashError> {
    if image.get(0xb2) != Some(&0x96) || image.len() > MAX_GAME_BOY_ADVANCE_BYTES {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    let header = image
        .get(..0xc0)
        .ok_or(CartridgeHashError::MalformedImage)?;
    let checksum = header[0xa0..0xbd]
        .iter()
        .fold(0_u8.wrapping_sub(0x19), |sum, &byte| sum.wrapping_sub(byte));
    if header[0xbd] != checksum {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    hash_cartridge(image, rabbitden_hash_game_boy_advance)
}

/// Hash a conventional LoROM or HiROM image, with an optional 512-byte copier header.
pub fn hash_snes(image: &[u8]) -> Result<String, CartridgeHashError> {
    if image.len() > MAX_SNES_BYTES {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    let payload = match image.len() % SNES_HASH_ALIGNMENT_BYTES {
        0 => image,
        SNES_COPIER_HEADER_BYTES => &image[SNES_COPIER_HEADER_BYTES..],
        _ => return Err(CartridgeHashError::UnsupportedFormat),
    };
    if !has_snes_header(payload, 0x7fc0, [0x20, 0x30])
        && !has_snes_header(payload, 0xffc0, [0x21, 0x31])
    {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    // rcheevos owns copier-header handling, so pass the original image buffer.
    hash_cartridge(image, rabbitden_hash_snes)
}

fn has_snes_header(payload: &[u8], offset: usize, map_modes: [u8; 2]) -> bool {
    payload.get(offset..offset + 0x40).is_some_and(|header| {
        let complement = u16::from_le_bytes([header[0x1c], header[0x1d]]);
        let checksum = u16::from_le_bytes([header[0x1e], header[0x1f]]);
        let reset_vector = u16::from_le_bytes([header[0x3c], header[0x3d]]);
        map_modes.contains(&header[0x15])
            && complement ^ checksum == u16::MAX
            && reset_vector >= 0x8000
    })
}

/// Hash an unheadered, linear Mega Drive or Genesis cartridge image.
pub fn hash_mega_drive(image: &[u8]) -> Result<String, CartridgeHashError> {
    if image.len() > MAX_MEGA_DRIVE_BYTES || !image.len().is_multiple_of(2) {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    let Some(header) = image.get(0x100..0x200) else {
        return Err(CartridgeHashError::UnsupportedFormat);
    };
    if !matches!(&header[..16], b"SEGA MEGA DRIVE " | b"SEGA GENESIS    ") {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    let [0, 0, 0, 0, end_a, end_b, end_c, end_d] = header[0xa0..0xa8] else {
        return Err(CartridgeHashError::UnsupportedFormat);
    };
    let declared_end = u32::from_be_bytes([end_a, end_b, end_c, end_d]);
    let actual_end = (image.len() - 1) as u32;
    // SGDK can retain a template address range while padding the file to 128 KiB.
    let sgdk_range = declared_end == SGDK_STANDARD_ROM_END
        && declared_end > actual_end
        && image.len().is_multiple_of(SGDK_ROM_ALIGNMENT_BYTES);
    if declared_end != actual_end && !sgdk_range {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    hash_cartridge(image, rabbitden_hash_mega_drive)
}

fn validate_game_boy_image(image: &[u8], color: bool) -> Result<(), CartridgeHashError> {
    let Some(header) = image.get(0x134..=0x14d) else {
        return Err(CartridgeHashError::UnsupportedFormat);
    };
    let checksum = header[..25]
        .iter()
        .fold(0_u8, |sum, &byte| sum.wrapping_sub(byte).wrapping_sub(1));
    let color_flag = image[0x143];
    let supports_system = if color {
        matches!(color_flag, 0x80 | 0xc0)
    } else {
        color_flag & 0x80 == 0
    };
    if header[25] != checksum || !supports_system || image[0x148] > 8 {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    let expected = GAME_BOY_BASE_BYTES << image[0x148];
    if image.len() < expected {
        return Err(CartridgeHashError::MalformedImage);
    }
    if image.len() > expected {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    Ok(())
}

/// Hash a conventional big-endian Nintendo 64 cartridge image.
pub fn hash_nintendo64(image: &[u8]) -> Result<String, CartridgeHashError> {
    if !image.starts_with(&[0x80, 0x37, 0x12, 0x40])
        || image.len() > MAX_NINTENDO64_BYTES
        || !image.len().is_multiple_of(4)
    {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    if image.len() < NINTENDO64_BOOT_END {
        return Err(CartridgeHashError::MalformedImage);
    }
    // rcheevos v12.5.0 uses a shared input slot when its file hasher reads
    // from a buffer. Keep the slot exclusive until it no longer reads the image.
    static BUFFER_LOCK: Mutex<()> = Mutex::new(());
    let _guard = BUFFER_LOCK
        .lock()
        .map_err(|_| CartridgeHashError::EngineRejected)?;
    hash_cartridge(image, rabbitden_hash_nintendo64)
}

#[allow(
    unsafe_code,
    reason = "The validated slices stay live for the synchronous C call"
)]
fn hash_cartridge(
    image: &[u8],
    generate: unsafe extern "C" fn(*const u8, usize, *mut u8) -> c_int,
) -> Result<String, CartridgeHashError> {
    let mut hash = [0_u8; 33];
    // SAFETY: input is a complete nonempty cartridge buffer. C writes at most 33
    // bytes and neither retains these pointers nor opens a pathname.
    let result = unsafe { generate(image.as_ptr(), image.len(), hash.as_mut_ptr()) };
    if result == 0
        || hash[32] != 0
        || !hash[..32]
            .iter()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err(CartridgeHashError::EngineRejected);
    }
    String::from_utf8(hash[..32].to_vec()).map_err(|_| CartridgeHashError::EngineRejected)
}

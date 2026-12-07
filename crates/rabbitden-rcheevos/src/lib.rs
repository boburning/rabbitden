//! Safe entry point for the pinned rcheevos cartridge algorithms.

use std::{ffi::c_int, ops::RangeInclusive};

mod apple2_disk;
mod arduboy;
mod cpc_disk;
mod nintendo_ds;
mod pc88_disk;
#[cfg(feature = "retroarch-login")]
mod retroarch_login;
pub use apple2_disk::{apple2_disk_extension, hash_apple2_disk};
pub use arduboy::{arduboy_package_member_extension, hash_arduboy_hex, hash_arduboy_package};
pub use cpc_disk::hash_cpc_disk;
pub use nintendo_ds::{NintendoDsHashError, hash_nintendo_ds};
pub use pc88_disk::hash_pc88_disk;
#[cfg(feature = "retroarch-login")]
pub use retroarch_login::{LOGIN_PASSWORD_MAX_BYTES, encode_retroarch_login};

pub const VERSION: &str = "12.5.0";
/// Revision of RAbbitDen's representation checks, separate from the hash engine.
pub const VALIDATOR_REVISION: &str = "2";

const HEADER_BYTES: usize = 16;
const TRAINER_BYTES: usize = 512;
const PRG_BANK_BYTES: usize = 16 * 1024;
const CHR_BANK_BYTES: usize = 8 * 1024;
const GAME_BOY_BASE_BYTES: usize = 32 * 1024;
const SNES_COPIER_HEADER_BYTES: usize = 512;
const SNES_HASH_ALIGNMENT_BYTES: usize = 8192;
// Preserve the existing Nintendo 64 qualification boundary independently of
// the core's configurable source and decoder resource budgets.
const MAX_NINTENDO64_BYTES: usize = 64 * 1024 * 1024;
const NINTENDO64_BOOT_END: usize = 0x1000;
const PC_ENGINE_BANK_BYTES: usize = 8 * 1024;
const PC_ENGINE_COPIER_HEADER_BYTES: usize = 512;
const SEGA_8_BIT_BANK_BYTES: usize = 8 * 1024;
const SEGA_8_BIT_COPIER_PREFIX_BYTES: usize = 512;
const MAX_SEGA32X_BYTES: usize = 64 * 1024 * 1024;
const A78_HEADER_BYTES: usize = 128;
const LYNX_HEADER_BYTES: usize = 64;
const LYNX_PAGES_PER_BANK: usize = 256;
const MSX_CAS_MARKER: &[u8; 8] = b"\x1f\xa6\xde\xba\xcc\x13\x7d\x74";
const MSX_CAS_BINARY_TYPE: &[u8; 10] = &[0xd0; 10];
const MSX_CAS_ASCII_TYPE: &[u8; 10] = &[0xea; 10];
const MSX_CAS_ASCII_RECORD_BYTES: usize = 256;
const MSX_CAS_ASCII_TRAILER: &[u8; 8] = b"\xfe\0\0\0\0\0\0\0";
const MAX_MSX_CAS_BYTES: usize = 64 * 1024 * 1024;
const MSX_CAS_FILE_HEADER_BYTES: usize = 16;
const MSX_HEADER_BYTES: usize = 16;
const MSX_CART_BASE: usize = 0x4000;
const MAX_MSX_LINEAR_BYTES: usize = 32 * 1024;
const NEO_GEO_HEADER_BYTES: usize = 4096;
const NEO_GEO_POCKET_HEADER_BYTES: usize = 64;
const MAX_NEO_GEO_POCKET_BYTES: usize = 4 * 1024 * 1024;
const MAX_VECTREX_BYTES: usize = 64 * 1024;
const COLECOVISION_HEADER_BYTES: usize = 0x24;
const COLECOVISION_ROM_START: usize = 0x8000;
const MAX_MEGA_DUCK_CARTRIDGE_BYTES: usize = 128 * 1024;
const MAX_CHANNEL_F_LINEAR_BYTES: usize = 0x1_0000 - 0x0800;
const MAX_INTELLIVISION_ROM_BYTES: usize = 64 * 1024 * 1024;
const MAX_WASM4_RELEASE_CART_BYTES: usize = 64 * 1024;
const MAX_ARCADIA_2001_ROM_BYTES: usize = 31 * 1024;
const MAX_INTERTON_VC4000_ROM_BYTES: usize = 6 * 1024;
const ELEKTOR_ADDRESS_SPACE_BYTES: usize = 32 * 1024;
const FDS_HEADER_BYTES: usize = 16;
const FDS_SIDE_BYTES: usize = 65_500;
const MAX_FDS_IMAGE_BYTES: usize = 64 * 1024 * 1024;
const JAGUAR_CART_VECTOR_OFFSET: usize = 0x400;
const JAGUAR_CART_MARKER: [u8; 4] = [4; 4];
const JAGUAR_CART_BASE: usize = 0x80_0000;
const JAGUAR_CART_WINDOW_BYTES: usize = 0x5f_ff00;
const JAGUAR_COPIER_HEADER_BYTES: usize = 512;
const MAX_JAGUAR_CART_BYTES: usize = 16 * 1024 * 1024;
const UZE_HEADER_BYTES: usize = 512;
const MAX_UZE_PROGRAM_BYTES: u32 = 60 * 1024;
const MAX_UZE_FILE_BYTES: usize = 64 * 1024 * 1024;
const SUPERVISION_ROM_BANK_BYTES: usize = 16 * 1024;
const POKEMON_MINI_HEADER_END: usize = 0x21d0;
const MAX_POKEMON_MINI_BYTES: usize = 2 * 1024 * 1024;
const MAX_COLECOVISION_LINEAR_BYTES: usize = 32 * 1024;
const WONDERSWAN_FOOTER_BYTES: usize = 16;
const WONDERSWAN_ROM_BANK_BYTES: usize = 64 * 1024;
const WONDERSWAN_ROM_BANKS_BY_SIZE_CODE: [usize; 10] = [2, 4, 8, 16, 32, 48, 64, 96, 128, 256];
const MAX_A78_PAYLOAD_BYTES: usize = 64 * 1024 * 1024;
const MARS_HEADER_END: u64 = 0x3f0;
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
    fn rabbitden_hash_cpc_disk(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_apple2_disk(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_pc88_disk(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_famicom_disk(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_game_boy(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_game_boy_color(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_game_boy_advance(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_snes(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_mega_drive(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_nintendo64(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_pc_engine(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_atari2600(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_atari7800(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_lynx(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_virtual_boy(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_sg1000(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_msx_media(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_neo_geo_cartridge(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_neo_geo_pocket(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_vectrex(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_wonderswan(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_mega_duck(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_odyssey2(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_channel_f(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_intellivision(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_wasm4(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_arduboy_hex(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_arduboy_package(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_uzebox(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_arcadia_2001(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_interton_vc4000(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_elektor_tvc(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_atari_jaguar(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_supervision(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_pokemon_mini(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_colecovision(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_master_system(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_game_gear(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
    fn rabbitden_hash_sega32x(bytes: *const u8, length: usize, hash: *mut u8) -> c_int;
}

/// Calculate the official hash for an iNES or NES 2.0 image.
/// Validate its declared areas without changing trainer or miscellaneous data;
/// upstream alone owns the bytes included in the hash.
/// A hash alone does not establish a match in the RetroAchievements catalog.
pub fn hash_ines(image: &[u8]) -> Result<String, CartridgeHashError> {
    if !image.starts_with(b"NES\x1a") {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    let header = image
        .get(..HEADER_BYTES)
        .ok_or(CartridgeHashError::MalformedImage)?;
    let trainer = usize::from(header[6] & 4 != 0) * TRAINER_BYTES;
    let (prg, chr, miscellaneous) = match header[7] & 0x0c {
        0 => (
            usize::from(header[4]) * PRG_BANK_BYTES,
            usize::from(header[5]) * CHR_BANK_BYTES,
            false,
        ),
        8 => (
            nes2_rom_bytes(header[4], header[9] & 0x0f, PRG_BANK_BYTES)?,
            nes2_rom_bytes(header[5], header[9] >> 4, CHR_BANK_BYTES)?,
            header[14] & 3 != 0,
        ),
        _ => return Err(CartridgeHashError::UnsupportedFormat),
    };
    let expected = HEADER_BYTES
        .checked_add(trainer)
        .and_then(|size| size.checked_add(prg))
        .and_then(|size| size.checked_add(chr))
        .ok_or(CartridgeHashError::MalformedImage)?;
    if prg == 0 || image.len() < expected {
        return Err(CartridgeHashError::MalformedImage);
    }
    if miscellaneous && image.len() == expected {
        return Err(CartridgeHashError::MalformedImage);
    }
    if !miscellaneous && image.len() > expected {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    hash_cartridge(image, rabbitden_hash_nes)
}

fn nes2_rom_bytes(lsb: u8, msb: u8, bank_bytes: usize) -> Result<usize, CartridgeHashError> {
    if msb != 0x0f {
        return Ok(((usize::from(msb) << 8) | usize::from(lsb)) * bank_bytes);
    }
    // NES 2.0 exponent/multiplier sizes are in bytes, not PRG/CHR banks.
    1_usize
        .checked_shl(u32::from(lsb >> 2))
        .and_then(|size| size.checked_mul(usize::from(lsb & 3) * 2 + 1))
        .ok_or(CartridgeHashError::MalformedImage)
}

/// Hash a Game Boy or dual-mode image with a supported declared ROM length.
/// Header checksums are boot metadata, not a prerequisite for RA identity.
pub fn hash_game_boy(image: &[u8]) -> Result<String, CartridgeHashError> {
    validate_game_boy_image(image, false)?;
    hash_cartridge(image, rabbitden_hash_game_boy)
}

/// Hash a dual-mode or Game Boy Color-only image with the Game Boy Color system.
pub fn hash_game_boy_color(image: &[u8]) -> Result<String, CartridgeHashError> {
    validate_game_boy_image(image, true)?;
    hash_cartridge(image, rabbitden_hash_game_boy_color)
}

/// Hash a Game Boy Advance image with its fixed marker and complete header.
/// Preserve the complement checksum as input even when it is not boot-valid.
pub fn hash_game_boy_advance(image: &[u8]) -> Result<String, CartridgeHashError> {
    if image.get(0xb2) != Some(&0x96) {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    image
        .get(..0xc0)
        .ok_or(CartridgeHashError::MalformedImage)?;
    hash_cartridge(image, rabbitden_hash_game_boy_advance)
}

/// Hash a recognized linear SNES mapping, with an optional copier header.
/// Mapping and reset-vector checks identify this representation; a checksum
/// mismatch does not prevent hashing a hack or homebrew image unchanged.
pub fn hash_snes(image: &[u8]) -> Result<String, CartridgeHashError> {
    let payload = match image.len() % SNES_HASH_ALIGNMENT_BYTES {
        0 => image,
        SNES_COPIER_HEADER_BYTES => &image[SNES_COPIER_HEADER_BYTES..],
        _ => return Err(CartridgeHashError::UnsupportedFormat),
    };
    if !has_snes_header(payload, 0x7fc0, &[0x20, 0x30, 0x22, 0x32, 0x23])
        && !has_snes_header(payload, 0xffc0, &[0x21, 0x31, 0x3a])
        && !has_snes_header(payload, 0x407fc0, &[0x20, 0x30, 0x22, 0x32])
        && !has_snes_header(payload, 0x40ffc0, &[0x25, 0x35])
    {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    // rcheevos owns copier-header handling, so pass the original image buffer.
    hash_cartridge(image, rabbitden_hash_snes)
}

fn has_snes_header(payload: &[u8], offset: usize, map_modes: &[u8]) -> bool {
    payload.get(offset..offset + 0x40).is_some_and(|header| {
        let reset_vector = u16::from_le_bytes([header[0x3c], header[0x3d]]);
        map_modes.contains(&header[0x15]) && reset_vector >= 0x8000
    })
}

/// Hash an unheadered, linear Mega Drive or Genesis cartridge image.
pub fn hash_mega_drive(image: &[u8]) -> Result<String, CartridgeHashError> {
    if !image.len().is_multiple_of(2) {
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
    let actual_end =
        u32::try_from(image.len() - 1).map_err(|_| CartridgeHashError::UnsupportedFormat)?;
    // SGDK can retain a template address range while padding the file to 128 KiB.
    let sgdk_range = declared_end == SGDK_STANDARD_ROM_END
        && declared_end > actual_end
        && image.len().is_multiple_of(SGDK_ROM_ALIGNMENT_BYTES);
    if declared_end != actual_end && !sgdk_range {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    hash_cartridge(image, rabbitden_hash_mega_drive)
}

/// Hash a linear 32X cartridge with a complete ROM-backed MARS program.
pub fn hash_sega32x(image: &[u8]) -> Result<String, CartridgeHashError> {
    if !image.len().is_multiple_of(2)
        || image.len() > MAX_SEGA32X_BYTES
        || !image
            .get(0x100..0x109)
            .is_some_and(|name| matches!(name, b"SEGA 32X " | b"SEGA SSF "))
    {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    let Some(&[a, b, c, d, _, _, _, _, e, f, g, h]) = image.get(0x3d4..0x3e0) else {
        return Err(CartridgeHashError::MalformedImage);
    };
    let program_start = u64::from(u32::from_be_bytes([a, b, c, d]));
    let program_bytes = u64::from(u32::from_be_bytes([e, f, g, h]));
    if program_start < MARS_HEADER_END
        || program_bytes == 0
        || program_start + program_bytes > image.len() as u64
    {
        return Err(CartridgeHashError::MalformedImage);
    }
    hash_cartridge(image, rabbitden_hash_sega32x)
}

fn validate_game_boy_image(image: &[u8], color: bool) -> Result<(), CartridgeHashError> {
    if image.get(..0x150).is_none() {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    let color_flag = image[0x143];
    let supports_system = if color {
        matches!(color_flag, 0x80 | 0xc0)
    } else {
        color_flag & 0x80 == 0 || color_flag == 0x80
    };
    if !supports_system {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    let expected = match image[0x148] {
        size @ 0..=8 => GAME_BOY_BASE_BYTES << size,
        // Legacy size codes documented by Pan Docs; do not treat them as shift counts.
        0x52 => 72 * 16 * 1024,
        0x53 => 80 * 16 * 1024,
        0x54 => 96 * 16 * 1024,
        _ => return Err(CartridgeHashError::UnsupportedFormat),
    };
    if image.len() < expected {
        return Err(CartridgeHashError::MalformedImage);
    }
    if image.len() > expected {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    Ok(())
}

/// Identify the filename extension for a conventional Nintendo 64 cartridge byte order.
pub fn nintendo64_cartridge_extension(image: &[u8]) -> Option<&'static str> {
    match image.get(..4)? {
        [0x80, 0x37, 0x12, 0x40] => Some("z64"),
        [0x37, 0x80, 0x40, 0x12] => Some("v64"),
        [0x40, 0x12, 0x37, 0x80] => Some("n64"),
        _ => None,
    }
}

/// Hash a conventional HuCard dump, leaving copier-header handling to rcheevos.
pub fn hash_pc_engine(image: &[u8]) -> Result<String, CartridgeHashError> {
    if image.len() < PC_ENGINE_BANK_BYTES {
        return Err(CartridgeHashError::MalformedImage);
    }
    if !matches!(
        image.len() % PC_ENGINE_BANK_BYTES,
        0 | PC_ENGINE_COPIER_HEADER_BYTES
    ) {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    hash_cartridge(image, rabbitden_hash_pc_engine)
}

/// Hash a conventional 2, 4, 8, 16, or 32 KiB Atari 2600 cartridge dump.
pub fn hash_atari2600(image: &[u8]) -> Result<String, CartridgeHashError> {
    if !matches!(image.len(), 2048 | 4096 | 8192 | 16_384 | 32_768) {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    hash_cartridge(image, rabbitden_hash_atari2600)
}

/// Validate an A78 container and let pinned rcheevos skip its header.
pub fn hash_atari7800(image: &[u8]) -> Result<String, CartridgeHashError> {
    if image.get(1..10) != Some(b"ATARI7800") {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    let Some(header) = image.get(..A78_HEADER_BYTES) else {
        return Err(CartridgeHashError::MalformedImage);
    };
    let declared_bytes = u32::from_be_bytes([header[49], header[50], header[51], header[52]]);
    let payload_bytes = image.len() - A78_HEADER_BYTES;
    if payload_bytes == 0 || payload_bytes as u64 != u64::from(declared_bytes) {
        return Err(CartridgeHashError::MalformedImage);
    }
    if payload_bytes > MAX_A78_PAYLOAD_BYTES {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    hash_cartridge(image, rabbitden_hash_atari7800)
}

/// Hash the stored payload of a version 1, single-bank LNX cartridge.
pub fn hash_lynx(image: &[u8]) -> Result<String, CartridgeHashError> {
    if !image.starts_with(b"LYNX") {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    let Some(header) = image.get(..LYNX_HEADER_BYTES) else {
        return Err(CartridgeHashError::MalformedImage);
    };
    let page_bytes = u16::from_le_bytes([header[4], header[5]]);
    let second_bank = u16::from_le_bytes([header[6], header[7]]);
    let version = u16::from_le_bytes([header[8], header[9]]);
    let audin_banking = header[59] & 1 != 0;
    // These page sizes also keep the fifth byte zero for rcheevos's LYNX signature check.
    if version != 1
        || second_bank != 0
        || audin_banking
        || !matches!(page_bytes, 0x100 | 0x200 | 0x400 | 0x800)
    {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    let payload_bytes = image.len() - LYNX_HEADER_BYTES;
    let capacity = usize::from(page_bytes) * LYNX_PAGES_PER_BANK;
    if payload_bytes == 0 || payload_bytes > capacity {
        return Err(CartridgeHashError::MalformedImage);
    }
    hash_cartridge(image, rabbitden_hash_lynx)
}

/// Hash an unmodified Virtual Boy ROM within the Beetle VB image bounds.
pub fn hash_virtual_boy(image: &[u8]) -> Result<String, CartridgeHashError> {
    if !image.len().is_power_of_two() || !(256..=16 * 1024 * 1024).contains(&image.len()) {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    hash_cartridge(image, rabbitden_hash_virtual_boy)
}

/// Hash a conventional linear SG-1000 cartridge image unchanged.
pub fn hash_sg1000(image: &[u8]) -> Result<String, CartridgeHashError> {
    if !(8 * 1024..=48 * 1024).contains(&image.len()) || !image.len().is_multiple_of(8 * 1024) {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    hash_cartridge(image, rabbitden_hash_sg1000)
}

/// Hash a linear MSX cartridge with its header at the start of page 1.
pub fn hash_msx_cartridge(image: &[u8]) -> Result<String, CartridgeHashError> {
    use CartridgeHashError::{MalformedImage, UnsupportedFormat};

    if !image.starts_with(b"AB") || image.len() > MAX_MSX_LINEAR_BYTES {
        return Err(UnsupportedFormat);
    }
    let header = image.get(..MSX_HEADER_BYTES).ok_or(MalformedImage)?;
    let init = usize::from(u16::from_le_bytes([header[2], header[3]]));
    if !(MSX_CART_BASE..MSX_CART_BASE + MAX_MSX_LINEAR_BYTES).contains(&init) {
        return Err(UnsupportedFormat);
    }
    if !(MSX_HEADER_BYTES..image.len()).contains(&(init - MSX_CART_BASE)) {
        return Err(MalformedImage);
    }

    hash_cartridge(image, rabbitden_hash_msx_media)
}

/// Identify the MSX CAS block marker for format dispatch.
pub fn msx_cassette_signature(image: &[u8]) -> bool {
    image.starts_with(MSX_CAS_MARKER)
}

/// Hash an MSX CAS image containing a complete binary program or complete ASCII files.
pub fn hash_msx_cassette(image: &[u8]) -> Result<String, CartridgeHashError> {
    use CartridgeHashError::UnsupportedFormat;

    if !msx_cassette_signature(image) || image.len() > MAX_MSX_CAS_BYTES {
        return Err(UnsupportedFormat);
    }
    let (file_header, body) = msx_cassette_file(image)?;
    if file_header.starts_with(MSX_CAS_BINARY_TYPE) {
        validate_msx_binary_cassette(body)?;
    } else if file_header.starts_with(MSX_CAS_ASCII_TYPE) {
        validate_msx_ascii_cassette(body)?;
    } else {
        return Err(UnsupportedFormat);
    }
    hash_cartridge(image, rabbitden_hash_msx_media)
}

fn msx_cassette_file(image: &[u8]) -> Result<(&[u8], &[u8]), CartridgeHashError> {
    let malformed = CartridgeHashError::MalformedImage;
    image
        .strip_prefix(MSX_CAS_MARKER)
        .and_then(|file| file.split_at_checked(MSX_CAS_FILE_HEADER_BYTES))
        .ok_or(malformed)
}

fn validate_msx_binary_cassette(body: &[u8]) -> Result<(), CartridgeHashError> {
    use CartridgeHashError::{MalformedImage, UnsupportedFormat};

    let binary = body.strip_prefix(MSX_CAS_MARKER).ok_or(MalformedImage)?;
    let ([start_lo, start_hi, end_lo, end_hi, run_lo, run_hi], program) =
        binary.split_first_chunk::<6>().ok_or(MalformedImage)?;
    let start = u16::from_le_bytes([*start_lo, *start_hi]);
    let end = u16::from_le_bytes([*end_lo, *end_hi]);
    let run = u16::from_le_bytes([*run_lo, *run_hi]);
    let expected_size = usize::from(end.checked_sub(start).ok_or(MalformedImage)?) + 1;
    let (_, trailing) = program
        .split_at_checked(expected_size)
        .ok_or(MalformedImage)?;
    if !(start..=end).contains(&run) {
        return Err(MalformedImage);
    }
    if trailing.starts_with(MSX_CAS_MARKER) {
        return Err(UnsupportedFormat);
    }
    if !trailing.is_empty() {
        return Err(MalformedImage);
    }
    if binary
        .windows(MSX_CAS_MARKER.len())
        .any(|bytes| bytes == MSX_CAS_MARKER)
    {
        return Err(UnsupportedFormat);
    }

    Ok(())
}

fn validate_msx_ascii_cassette(mut body: &[u8]) -> Result<(), CartridgeHashError> {
    loop {
        let remaining = msx_ascii_file_records(body)?;
        if remaining.is_empty() {
            return Ok(());
        }
        let (file_header, rest) = msx_cassette_file(remaining)?;
        if !file_header.starts_with(MSX_CAS_ASCII_TYPE) {
            return Err(CartridgeHashError::UnsupportedFormat);
        }
        body = rest;
    }
}

fn msx_ascii_file_records(mut body: &[u8]) -> Result<&[u8], CartridgeHashError> {
    use CartridgeHashError::MalformedImage;

    // openMSX's published kanji test tape has this trailer on file headers
    // and final records. Keep it as part of the original CAS bytes.
    body = body.strip_prefix(MSX_CAS_ASCII_TRAILER).unwrap_or(body);
    loop {
        let (record, rest) = body
            .strip_prefix(MSX_CAS_MARKER)
            .and_then(|block| block.split_at_checked(MSX_CAS_ASCII_RECORD_BYTES))
            .ok_or(MalformedImage)?;
        if record
            .windows(MSX_CAS_MARKER.len())
            .any(|window| window == MSX_CAS_MARKER)
        {
            return Err(MalformedImage);
        }
        if let Some(eof) = record.iter().position(|byte| *byte == 0x1a) {
            if !record[eof..].iter().all(|byte| *byte == 0x1a) {
                return Err(MalformedImage);
            }
            return Ok(rest.strip_prefix(MSX_CAS_ASCII_TRAILER).unwrap_or(rest));
        }
        body = rest;
    }
}

/// Hash a consolidated Neo Geo cartridge through the pinned Arcade content route.
pub fn hash_neo_geo_cartridge(image: &[u8]) -> Result<String, CartridgeHashError> {
    use CartridgeHashError::{MalformedImage, UnsupportedFormat};

    if !image.starts_with(b"NEO\x01") {
        return Err(UnsupportedFormat);
    }
    let payload = image.get(NEO_GEO_HEADER_BYTES..).ok_or(MalformedImage)?;
    let (section_lengths, _) = image[4..28].as_chunks::<4>();
    let mut lengths = section_lengths.iter().copied().map(u32::from_le_bytes);
    let program_bytes = lengths.next().ok_or(MalformedImage)?;
    let declared_bytes = u64::from(program_bytes) + lengths.map(u64::from).sum::<u64>();
    if program_bytes == 0 || declared_bytes != payload.len() as u64 {
        return Err(MalformedImage);
    }

    hash_cartridge(image, rabbitden_hash_neo_geo_cartridge)
}

/// Hash the complete stored Neo Geo Pocket or Pocket Color cartridge image.
pub fn hash_neo_geo_pocket(image: &[u8]) -> Result<String, CartridgeHashError> {
    if !image.starts_with(b"COPYRIGHT BY SNK CORPORATION")
        && !image.starts_with(b" LICENSED BY SNK CORPORATION")
    {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    let Some(header) = image.get(..NEO_GEO_POCKET_HEADER_BYTES) else {
        return Err(CartridgeHashError::MalformedImage);
    };
    if image.len() > MAX_NEO_GEO_POCKET_BYTES
        || neo_geo_pocket_cartridge_extension(header).is_none()
    {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    // The CPU uses the low 24 bits of the header's stored start address.
    let start_address = u32::from_le_bytes([header[0x1c], header[0x1d], header[0x1e], 0]);
    // The second 2 MiB of the image maps at 0x800000, after the first bank at 0x200000.
    let start_offset = match start_address {
        0x20_0000..=0x3f_ffff => start_address - 0x20_0000,
        0x80_0000..=0x9f_ffff => start_address - 0x60_0000,
        _ => return Err(CartridgeHashError::MalformedImage),
    };
    if !(NEO_GEO_POCKET_HEADER_BYTES..image.len()).contains(&(start_offset as usize)) {
        return Err(CartridgeHashError::MalformedImage);
    }
    hash_cartridge(image, rabbitden_hash_neo_geo_pocket)
}

/// Select the canonical cartridge extension according to its declared display mode.
pub fn neo_geo_pocket_cartridge_extension(image: &[u8]) -> Option<&'static str> {
    match image.get(0x23)? {
        0x00 => Some("ngp"),
        0x10 => Some("ngc"),
        _ => None,
    }
}

/// Hash the complete stored Vectrex cartridge, including its boot header.
pub fn hash_vectrex(image: &[u8]) -> Result<String, CartridgeHashError> {
    if !image.starts_with(b"g GCE ") || image.len() > MAX_VECTREX_BYTES {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    // The BIOS checks the 11-byte copyright field. A two-byte music pointer follows.
    let mut title = image.get(13..).ok_or(CartridgeHashError::MalformedImage)?;
    if image[10] != 0x80 {
        return Err(CartridgeHashError::MalformedImage);
    }
    // Each title line begins with four size and position bytes. A zero height ends the list.
    while title.first().is_some_and(|height| *height != 0) {
        title = title
            .get(4..)
            .and_then(after_vectrex_title)
            .ok_or(CartridgeHashError::MalformedImage)?;
    }
    if title.len() < 2 {
        return Err(CartridgeHashError::MalformedImage);
    }
    hash_cartridge(image, rabbitden_hash_vectrex)
}

fn after_vectrex_title(bytes: &[u8]) -> Option<&[u8]> {
    let end = bytes.iter().position(|byte| *byte & 0x80 != 0)?;
    Some(&bytes[end + 1..])
}

/// Hash a conventional WonderSwan cartridge, including its reset vector and footer.
pub fn hash_wonderswan(image: &[u8]) -> Result<String, CartridgeHashError> {
    let footer = image
        .last_chunk::<WONDERSWAN_FOOTER_BYTES>()
        .ok_or(CartridgeHashError::MalformedImage)?;
    if footer[0] != 0xea || wonderswan_cartridge_extension(image).is_none() {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    let banks = WONDERSWAN_ROM_BANKS_BY_SIZE_CODE
        .get(usize::from(footer[10]))
        .ok_or(CartridgeHashError::UnsupportedFormat)?;
    if image.len() != banks * WONDERSWAN_ROM_BANK_BYTES {
        return Err(CartridgeHashError::MalformedImage);
    }
    hash_cartridge(image, rabbitden_hash_wonderswan)
}

/// Choose the canonical WonderSwan extension from the cartridge's declared mode.
pub fn wonderswan_cartridge_extension(image: &[u8]) -> Option<&'static str> {
    match image.last_chunk::<WONDERSWAN_FOOTER_BYTES>()?[7] {
        0 => Some("ws"),
        1 => Some("wsc"),
        _ => None,
    }
}

/// Hash all stored bytes of a conventional linear ColecoVision cartridge.
pub fn hash_colecovision(image: &[u8]) -> Result<String, CartridgeHashError> {
    if !matches!(image.get(..2), Some([0xaa, 0x55] | [0x55, 0xaa]))
        || image.len() > MAX_COLECOVISION_LINEAR_BYTES
    {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    let header = image
        .get(..COLECOVISION_HEADER_BYTES)
        .ok_or(CartridgeHashError::MalformedImage)?;
    let entry = usize::from(u16::from_le_bytes([header[10], header[11]]));
    if !(COLECOVISION_ROM_START..COLECOVISION_ROM_START + image.len()).contains(&entry) {
        return Err(CartridgeHashError::MalformedImage);
    }
    hash_cartridge(image, rabbitden_hash_colecovision)
}

/// Hash the entire stored Pokémon Mini cartridge, including its header.
pub fn hash_pokemon_mini(image: &[u8]) -> Result<String, CartridgeHashError> {
    if image.get(0x21a4..0x21ac) != Some(b"NINTENDO") || image.len() > MAX_POKEMON_MINI_BYTES {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    if image.len() <= POKEMON_MINI_HEADER_END {
        return Err(CartridgeHashError::MalformedImage);
    }
    hash_cartridge(image, rabbitden_hash_pokemon_mini)
}

/// Hash the stored Supervision image, including the reset vector.
pub fn hash_supervision(image: &[u8]) -> Result<String, CartridgeHashError> {
    let banks = image.len() / SUPERVISION_ROM_BANK_BYTES;
    if !image.len().is_multiple_of(SUPERVISION_ROM_BANK_BYTES) || !matches!(banks, 1..=8 | 16 | 32)
    {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    // The last bank maps at $c000, placing the CPU reset vector at $fffc.
    let end = image.len();
    let reset = u16::from_le_bytes([image[end - 4], image[end - 3]]);
    if reset < 0x8000 {
        return Err(CartridgeHashError::MalformedImage);
    }
    hash_cartridge(image, rabbitden_hash_supervision)
}

/// Hash a handheld Mega Duck ROM without adding bank padding.
pub fn hash_mega_duck(image: &[u8]) -> Result<String, CartridgeHashError> {
    if image.is_empty() {
        return Err(CartridgeHashError::MalformedImage);
    }
    if image.len() > MAX_MEGA_DUCK_CARTRIDGE_BYTES {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    hash_cartridge(image, rabbitden_hash_mega_duck)
}

/// Hash an Odyssey2 / Videopac+ cartridge, including MegaCART ROMs.
pub fn hash_odyssey2(image: &[u8]) -> Result<String, CartridgeHashError> {
    let length_kib = image.len() / 1024;
    if !image.len().is_multiple_of(1024)
        || !matches!(
            length_kib,
            2 | 3 | 4 | 6 | 8 | 12 | 16 | 24 | 32 | 64 | 128 | 256 | 512 | 1024
        )
    {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    hash_cartridge(image, rabbitden_hash_odyssey2)
}

/// Hash a linear Fairchild Channel F cartridge with its BIOS boot marker.
pub fn hash_channel_f(image: &[u8]) -> Result<String, CartridgeHashError> {
    if image.len() > MAX_CHANNEL_F_LINEAR_BYTES {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    // The BIOS checks the marker at $0800 and starts executing at $0802.
    if !matches!(image, [0x55, _, _, ..]) {
        return Err(CartridgeHashError::MalformedImage);
    }
    hash_cartridge(image, rabbitden_hash_channel_f)
}

/// Hash a self-contained Intellivision ROM container, retaining its mapping data.
pub fn hash_intellivision(image: &[u8]) -> Result<String, CartridgeHashError> {
    if image.len() > MAX_INTELLIVISION_ROM_BYTES {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    let [
        0xa8 | 0x41 | 0x61,
        segment_count,
        complement,
        remaining @ ..,
    ] = image
    else {
        return Err(CartridgeHashError::UnsupportedFormat);
    };
    if *segment_count == 0 || *segment_count != !*complement {
        return Err(CartridgeHashError::MalformedImage);
    }
    let mut remaining = remaining;
    for _ in 0..*segment_count {
        let [first, last, segment @ ..] = remaining else {
            return Err(CartridgeHashError::MalformedImage);
        };
        let pages = last
            .checked_sub(*first)
            .map(|span| usize::from(span) + 1)
            .ok_or(CartridgeHashError::MalformedImage)?;
        // Each page contains 256 16-bit words. A two-byte CRC follows the data.
        remaining = segment
            .get(pages * 512 + 2..)
            .ok_or(CartridgeHashError::MalformedImage)?;
    }
    // The 48-byte enable table and its CRC precede any trailing tags.
    if remaining.len() < 50 {
        return Err(CartridgeHashError::MalformedImage);
    }
    hash_cartridge(image, rabbitden_hash_intellivision)
}

/// Hash a release-sized WASM-4 cartridge while retaining its custom sections.
pub fn hash_wasm4(image: &[u8]) -> Result<String, CartridgeHashError> {
    if image.len() > MAX_WASM4_RELEASE_CART_BYTES {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    let mut remaining = image
        .strip_prefix(b"\0asm\x01\0\0\0")
        .ok_or(CartridgeHashError::UnsupportedFormat)?;
    while let Some((_, section)) = remaining.split_first() {
        let (length, payload) =
            wasm_section_size(section).ok_or(CartridgeHashError::MalformedImage)?;
        remaining = payload
            .get(length..)
            .ok_or(CartridgeHashError::MalformedImage)?;
    }
    hash_cartridge(image, rabbitden_hash_wasm4)
}

fn wasm_section_size(mut bytes: &[u8]) -> Option<(usize, &[u8])> {
    let mut length = 0_u32;
    for shift in (0..32).step_by(7) {
        let (&byte, rest) = bytes.split_first()?;
        if shift == 28 && byte > 0x0f {
            return None;
        }
        length |= u32::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Some((usize::try_from(length).ok()?, rest));
        }
        bytes = rest;
    }
    None
}

/// Hash a complete version 1 ATmega644 Uzebox package.
pub fn hash_uzebox(image: &[u8]) -> Result<String, CartridgeHashError> {
    if !image.starts_with(b"UZEBOX") || image.len() > MAX_UZE_FILE_BYTES {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    let header = image
        .first_chunk::<UZE_HEADER_BYTES>()
        .ok_or(CartridgeHashError::MalformedImage)?;
    if header[6..8] != [1, 0] {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    let program_bytes = u32::from_le_bytes([header[8], header[9], header[10], header[11]]);
    if !(1..=MAX_UZE_PROGRAM_BYTES).contains(&program_bytes) {
        return Err(CartridgeHashError::MalformedImage);
    }
    let dependency_bytes =
        u32::from_le_bytes([header[0x195], header[0x196], header[0x197], header[0x198]]);
    // packrom pads the program area to 60 KiB when it appends a dependency.
    let stored_program_bytes = if dependency_bytes == 0 {
        program_bytes
    } else {
        MAX_UZE_PROGRAM_BYTES
    };
    let body_bytes = u64::from(stored_program_bytes) + u64::from(dependency_bytes);
    if usize::try_from(body_bytes).ok() != Some(image.len() - UZE_HEADER_BYTES) {
        return Err(CartridgeHashError::MalformedImage);
    }
    hash_cartridge(image, rabbitden_hash_uzebox)
}

/// Hash an Arcadia 2001 cartridge as stored, including unpadded homebrew.
pub fn hash_arcadia_2001(image: &[u8]) -> Result<String, CartridgeHashError> {
    if image.is_empty() {
        return Err(CartridgeHashError::MalformedImage);
    }
    if image.len() > MAX_ARCADIA_2001_ROM_BYTES {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    hash_cartridge(image, rabbitden_hash_arcadia_2001)
}

/// Hash an Interton VC 4000 cartridge without altering its stored length.
pub fn hash_interton_vc4000(image: &[u8]) -> Result<String, CartridgeHashError> {
    if image.is_empty() {
        return Err(CartridgeHashError::MalformedImage);
    }
    if image.len() > MAX_INTERTON_VC4000_ROM_BYTES {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    hash_cartridge(image, rabbitden_hash_interton_vc4000)
}

/// Hash an Elektor TVC program, including its original load and entry addresses.
pub fn hash_elektor_tvc(image: &[u8]) -> Result<String, CartridgeHashError> {
    let [0x02, header @ ..] = image else {
        return Err(CartridgeHashError::UnsupportedFormat);
    };
    let [load_hi, load_lo, entry_hi, entry_lo, program @ ..] = header else {
        return Err(CartridgeHashError::MalformedImage);
    };
    let load = usize::from(u16::from_be_bytes([*load_hi, *load_lo]));
    let entry = usize::from(u16::from_be_bytes([*entry_hi, *entry_lo]));
    if program.is_empty()
        || program.len() > ELEKTOR_ADDRESS_SPACE_BYTES.saturating_sub(load)
        || entry >= ELEKTOR_ADDRESS_SPACE_BYTES
    {
        return Err(CartridgeHashError::MalformedImage);
    }
    hash_cartridge(image, rabbitden_hash_elektor_tvc)
}

/// Hash a native Jaguar cartridge with a universal header and an entry in its ROM.
pub fn hash_atari_jaguar(image: &[u8]) -> Result<String, CartridgeHashError> {
    if image.len() > MAX_JAGUAR_CART_BYTES
        || matches!(image, [0x60, 0x1a | 0x1b, ..] | [0x01, 0x50, ..])
    {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    let Some(entry) = image
        .get(JAGUAR_CART_VECTOR_OFFSET..)
        .and_then(|vector| vector.strip_prefix(&JAGUAR_CART_MARKER))
    else {
        return Err(CartridgeHashError::UnsupportedFormat);
    };
    // In a whole-MiB copier dump the shifted marker takes precedence, even
    // when unrelated bytes at the native offset resemble a second marker.
    let shifted_marker = JAGUAR_COPIER_HEADER_BYTES + JAGUAR_CART_VECTOR_OFFSET;
    if image.len() % (1024 * 1024) == JAGUAR_COPIER_HEADER_BYTES
        && image
            .get(shifted_marker..)
            .is_some_and(|prefix| prefix.starts_with(&JAGUAR_CART_MARKER))
    {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    let entry = entry
        .first_chunk::<4>()
        .ok_or(CartridgeHashError::MalformedImage)?;
    // The 68000 fetches an aligned instruction through the 24-bit cart window.
    let address = (u32::from_be_bytes(*entry) & 0x00ff_ffff) as usize;
    let last_byte = JAGUAR_CART_BASE + image.len().min(JAGUAR_CART_WINDOW_BYTES) - 1;
    if !address.is_multiple_of(2) || !(JAGUAR_CART_BASE..last_byte).contains(&address) {
        return Err(CartridgeHashError::MalformedImage);
    }
    hash_cartridge(image, rabbitden_hash_atari_jaguar)
}

/// Hash standard FDS sides in their stored order. rcheevos omits the optional header.
pub fn hash_famicom_disk(image: &[u8]) -> Result<String, CartridgeHashError> {
    if image.len() > MAX_FDS_IMAGE_BYTES {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    let sides = if image.starts_with(b"FDS\x1a") {
        let sides = image
            .get(FDS_HEADER_BYTES..)
            .ok_or(CartridgeHashError::MalformedImage)?;
        if sides.len() != usize::from(image[4]) * FDS_SIDE_BYTES {
            return Err(CartridgeHashError::MalformedImage);
        }
        sides
    } else {
        image
    };
    let (sides, remainder) = sides.as_chunks::<FDS_SIDE_BYTES>();
    if sides.is_empty()
        || !remainder.is_empty()
        || sides
            .iter()
            .any(|side| !side.starts_with(b"\x01*NINTENDO-HVC*"))
    {
        return Err(CartridgeHashError::MalformedImage);
    }
    hash_cartridge(image, rabbitden_hash_famicom_disk)
}

/// Hash a conventional linear Master System cartridge, including any copier prefix.
pub fn hash_master_system(image: &[u8]) -> Result<String, CartridgeHashError> {
    hash_sega_8_bit_cartridge(image, 3..=4, rabbitden_hash_master_system)
}

/// Hash a conventional linear Game Gear cartridge, including any copier prefix.
pub fn hash_game_gear(image: &[u8]) -> Result<String, CartridgeHashError> {
    hash_sega_8_bit_cartridge(image, 5..=7, rabbitden_hash_game_gear)
}

fn hash_sega_8_bit_cartridge(
    image: &[u8],
    regions: RangeInclusive<u8>,
    generate: unsafe extern "C" fn(*const u8, usize, *mut u8) -> c_int,
) -> Result<String, CartridgeHashError> {
    let prefix_bytes = image.len() % SEGA_8_BIT_BANK_BYTES;
    if !matches!(prefix_bytes, 0 | SEGA_8_BIT_COPIER_PREFIX_BYTES) {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    let cartridge = &image[prefix_bytes..];
    let valid_header = [0x1ff0, 0x3ff0, 0x7ff0].into_iter().any(|offset| {
        cartridge.get(offset..offset + 16).is_some_and(|header| {
            header.starts_with(b"TMR SEGA") && regions.contains(&(header[15] >> 4))
        })
    });
    if !valid_header {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    hash_cartridge(image, generate)
}

/// Hash a conventional Nintendo 64 cartridge using the upstream byte-order handling.
pub fn hash_nintendo64(image: &[u8]) -> Result<String, CartridgeHashError> {
    if nintendo64_cartridge_extension(image).is_none()
        || image.len() > MAX_NINTENDO64_BYTES
        || !image.len().is_multiple_of(4)
    {
        return Err(CartridgeHashError::UnsupportedFormat);
    }
    if image.len() < NINTENDO64_BOOT_END {
        return Err(CartridgeHashError::MalformedImage);
    }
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
    decode_hash(result, hash)
}

fn decode_hash(result: c_int, hash: [u8; 33]) -> Result<String, CartridgeHashError> {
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

#[cfg(test)]
mod tests;

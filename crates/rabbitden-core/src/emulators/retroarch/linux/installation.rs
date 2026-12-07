use super::super::{CartridgeProfile, file_error};
use crate::{
    Error, Result, RetroArchSystem, emulators::retroarch_session::RetroArchBinaryFingerprints,
    fingerprint::fingerprint_copy, paths::open_no_follow,
};
use std::{
    fs::{self, OpenOptions},
    io,
    os::unix::fs::OpenOptionsExt as _,
    path::{Path, PathBuf},
};

pub(in crate::emulators::retroarch) const VERSION: &str = "1.20.0";
// Debian amd64 retroarch 1.20.0+dfsg-2+b1.
pub(super) const EXECUTABLE_SHA256: &str =
    "dd5c711d9cbd4b3cbe5495d1d902d3b3bda2d91490a9f195c7be9000a5f6d8f9";
const EXECUTABLE_SIZE: u64 = 21_956_304;

// Debian amd64 libretro-gambatte 0.5.0+git20160522+dfsg1-3.
pub(super) const GAME_BOY_CORE_SHA256: &str =
    "8ac3c44125fc1fe44ec47a5521013af2a06532ae735bb57715981870102a6d26";

struct Core {
    file_name: &'static str,
    size: u64,
    sha256: &'static str,
    unqualified_message: &'static str,
}

const GAME_BOY: Core = Core {
    file_name: "gambatte_libretro.so",
    size: 342_448,
    sha256: GAME_BOY_CORE_SHA256,
    unqualified_message: "This Linux Game Boy setup requires the verified Debian RetroArch and Gambatte builds",
};

// FCEUmm from the official Linux x64 RetroArch 1.20.0 cores archive.
pub(super) const NES_CORE_SHA256: &str =
    "74d5a6af56fcec31d03b3af86d46132d5f90ceece740152e1432e46af8e32425";
const NES: Core = Core {
    file_name: "fceumm_libretro.so",
    size: 4_012_552,
    sha256: NES_CORE_SHA256,
    unqualified_message: "This Linux NES setup requires the verified Debian RetroArch and Libretro FCEUmm builds",
};

// Snes9x from the official Linux x64 RetroArch 1.20.0 cores archive.
pub(in crate::emulators::retroarch) const SNES_CORE_NAME: &str = "snes9x_libretro.so";
const SNES: Core = Core {
    file_name: SNES_CORE_NAME,
    size: 2_157_312,
    sha256: "da0bbdf1f01f9dd1d1bc07808dbce2e2c4d3eeb59aec02c827403928a47ef970",
    unqualified_message: "This Linux Super Nintendo setup requires the verified Debian RetroArch and Libretro Snes9x builds",
};

// mGBA from the official Linux x64 RetroArch 1.20.0 cores archive.
pub(in crate::emulators::retroarch) const GBA_CORE_NAME: &str = "mgba_libretro.so";
const GAME_BOY_ADVANCE_CORE_SHA256: &str =
    "549b94ed59e685eae0948b249aebc32879490aeafedb8890e8343a40f9e4bce4";
const GBA: Core = Core {
    file_name: GBA_CORE_NAME,
    size: 3_166_280,
    sha256: GAME_BOY_ADVANCE_CORE_SHA256,
    unqualified_message: "This Linux Game Boy Advance setup requires the verified Debian RetroArch and Libretro mGBA builds",
};

fn profile_for(cartridge: CartridgeProfile) -> Core {
    match cartridge {
        CartridgeProfile::Standard(RetroArchSystem::GameBoy) => GAME_BOY,
        CartridgeProfile::Standard(RetroArchSystem::NesFamicom) => NES,
        CartridgeProfile::SuperNintendo => SNES,
        CartridgeProfile::GameBoyAdvance => GBA,
    }
}

pub(in crate::emulators::retroarch) fn fingerprints(
    cartridge: CartridgeProfile,
) -> RetroArchBinaryFingerprints {
    RetroArchBinaryFingerprints {
        executable_sha256: EXECUTABLE_SHA256.into(),
        core_sha256: profile_for(cartridge).sha256.into(),
    }
}

pub(in crate::emulators::retroarch) struct StagedInstallation {
    pub(in crate::emulators::retroarch) executable: PathBuf,
    pub(in crate::emulators::retroarch) core: PathBuf,
}

pub(in crate::emulators::retroarch) async fn stage(
    directory: &Path,
    executable: &str,
    core: &str,
    cartridge: CartridgeProfile,
) -> Result<StagedInstallation> {
    let profile = profile_for(cartridge);
    let executable = PathBuf::from(executable);
    let core = PathBuf::from(core);
    let staged = StagedInstallation {
        executable: directory.join("retroarch"),
        core: directory.join(profile.file_name),
    };
    tokio::task::spawn_blocking(move || {
        stage_binary(
            &executable,
            &staged.executable,
            EXECUTABLE_SIZE,
            EXECUTABLE_SHA256,
            0o700,
            profile.unqualified_message,
        )?;
        stage_binary(
            &core,
            &staged.core,
            profile.size,
            profile.sha256,
            0o600,
            profile.unqualified_message,
        )?;
        Ok(staged)
    })
    .await?
}

pub(in crate::emulators::retroarch) fn setup_mismatch(
    executable: &Path,
    core: &Path,
    cartridge: CartridgeProfile,
) -> Result<Option<&'static str>> {
    let profile = profile_for(cartridge);
    let executable_matches = binary_matches(
        executable,
        io::sink(),
        executable,
        EXECUTABLE_SIZE,
        EXECUTABLE_SHA256,
        profile.unqualified_message,
    )?;
    let core_matches = binary_matches(
        core,
        io::sink(),
        core,
        profile.size,
        profile.sha256,
        profile.unqualified_message,
    )?;
    Ok((!executable_matches || !core_matches).then_some(profile.unqualified_message))
}

pub(in crate::emulators::retroarch) fn stage_raw_checkpoint_info(
    directory: &Path,
    cartridge: CartridgeProfile,
) -> Result<&'static str> {
    let core_name = match cartridge {
        CartridgeProfile::SuperNintendo => SNES_CORE_NAME,
        CartridgeProfile::GameBoyAdvance => GBA_CORE_NAME,
        CartridgeProfile::Standard(_) => return Ok(""),
    };
    // RetroArch reads this metadata before enabling automatic checkpoints.
    // The pinned Snes9x and mGBA profiles both support deterministic save states.
    let path = directory.join(Path::new(core_name).with_extension("info"));
    fs::write(
        &path,
        "savestate = \"true\"\nsavestate_features = \"deterministic\"\n",
    )
    .map_err(|error| file_error(&path, error))?;
    Ok("\nlibretro_directory = \".\"\nlibretro_info_path = \".\"\n")
}

fn stage_binary(
    source: &Path,
    staged: &Path,
    size: u64,
    sha256: &str,
    mode: u32,
    unqualified_message: &'static str,
) -> Result<()> {
    let output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(staged)
        .map_err(|error| file_error(staged, error))?;
    if binary_matches(source, output, staged, size, sha256, unqualified_message)? {
        Ok(())
    } else {
        Err(Error::InvalidEmulatorInstallation(unqualified_message))
    }
}

fn binary_matches(
    source: &Path,
    output: impl io::Write,
    copy_error_path: &Path,
    size: u64,
    sha256: &str,
    unqualified_message: &'static str,
) -> Result<bool> {
    let input = open_no_follow(source).map_err(|error| file_error(source, error))?;
    let metadata = input
        .metadata()
        .map_err(|error| file_error(source, error))?;
    if !metadata.is_file()
        || metadata.len() == 0
        || metadata.len() > crate::emulators::MAX_BINARY_BYTES
    {
        return Err(Error::InvalidEmulatorInstallation(unqualified_message));
    }
    if metadata.len() != size {
        return Ok(false);
    }
    let fingerprint = fingerprint_copy(input, output, size, || Ok(()))
        .map_err(|error| file_error(copy_error_path, io::Error::other(error)))?;
    Ok(fingerprint.sha256 == sha256)
}

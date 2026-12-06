use super::RetroArchFiles;
#[cfg(target_os = "linux")]
use super::RetroArchSetup;
use super::RetroArchSystem;
#[cfg(any(windows, target_os = "linux"))]
use super::retroarch::CartridgeProfile;
#[cfg(target_os = "linux")]
mod linux;
use crate::{Channel, Error, Result, paths::open_no_follow};
#[cfg(target_os = "linux")]
use linux::hold_emulator_config;
use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
};

const MAX_PREFERENCES_BYTES: u64 = 512 * 1024;
#[cfg(windows)]
const PPSSPP_ARCHIVE_FILE: &str = "ppsspp-windows-portable.json";

#[cfg(windows)]
fn retroarch_filename(profile: CartridgeProfile) -> &'static str {
    match profile {
        CartridgeProfile::Standard(RetroArchSystem::NesFamicom) => "retroarch.json",
        CartridgeProfile::Standard(RetroArchSystem::GameBoy) => "retroarch-game-boy.json",
        #[cfg(target_arch = "x86_64")]
        CartridgeProfile::SuperNintendo => "retroarch-super-nintendo.json",
    }
}

#[cfg(windows)]
pub(super) fn read_retroarch(
    channel: Channel,
    profile: CartridgeProfile,
) -> Result<Option<RetroArchFiles>> {
    read(
        channel,
        retroarch_filename(profile),
        validate_retroarch_paths,
    )
}

#[cfg(windows)]
pub(super) fn save_retroarch(
    channel: Channel,
    profile: CartridgeProfile,
    files: &RetroArchFiles,
) -> Result<()> {
    save(
        channel,
        retroarch_filename(profile),
        files,
        &[&files.executable, &files.core],
    )
}

#[cfg(windows)]
pub(super) fn read_ppsspp_archive(channel: Channel) -> Result<Option<String>> {
    read(channel, PPSSPP_ARCHIVE_FILE, |archive: &String| {
        validate_ppsspp_path(archive)
    })
}

#[cfg(windows)]
pub(super) fn save_ppsspp_archive(channel: Channel, archive: &str) -> Result<()> {
    validate_ppsspp_path(archive)
        .map_err(|_| Error::InvalidEmulatorInstallation("Choose a full path to the PPSSPP ZIP"))?;
    super::ppsspp::inspect_ppsspp_portable(Path::new(archive))?;
    save(channel, PPSSPP_ARCHIVE_FILE, archive, &[archive])
}

#[cfg(target_os = "linux")]
fn linux_retroarch_filename(profile: CartridgeProfile) -> &'static str {
    match profile {
        CartridgeProfile::Standard(RetroArchSystem::GameBoy) => "retroarch-linux-game-boy.json",
        CartridgeProfile::Standard(RetroArchSystem::NesFamicom) => "retroarch-linux-nes.json",
        #[cfg(target_arch = "x86_64")]
        CartridgeProfile::SuperNintendo => "retroarch-linux-super-nintendo.json",
        #[cfg(target_arch = "x86_64")]
        CartridgeProfile::GameBoyAdvance => "retroarch-linux-game-boy-advance.json",
    }
}

#[cfg(target_os = "linux")]
pub(super) fn read_linux_retroarch(
    channel: Channel,
    profile: CartridgeProfile,
) -> Result<Option<RetroArchFiles>> {
    read(
        channel,
        linux_retroarch_filename(profile),
        validate_retroarch_paths,
    )
}

#[cfg(target_os = "linux")]
pub(super) fn save_linux_retroarch(
    channel: Channel,
    profile: CartridgeProfile,
    files: &RetroArchFiles,
) -> Result<RetroArchSetup> {
    let filename = linux_retroarch_filename(profile);
    validate_retroarch_paths(files).map_err(|_| {
        Error::InvalidEmulatorInstallation("Choose full paths to the RetroArch files")
    })?;
    let qualified = super::retroarch::check_linux_setup(
        Path::new(&files.executable),
        Path::new(&files.core),
        profile,
    )?;
    save(channel, filename, files, &[&files.executable, &files.core])?;
    Ok(qualified)
}

#[cfg(target_os = "linux")]
const PPSSPP_APPIMAGE_FILE: &str = "ppsspp-linux-appimage.json";

#[cfg(target_os = "linux")]
pub(super) fn read_ppsspp_appimage(channel: Channel) -> Result<Option<String>> {
    read(channel, PPSSPP_APPIMAGE_FILE, |appimage: &String| {
        if Path::new(appimage).is_absolute() {
            Ok(())
        } else {
            Err(io::Error::other(
                "Choose a full path to the PPSSPP AppImage",
            ))
        }
    })
}

#[cfg(target_os = "linux")]
pub(super) fn save_ppsspp_appimage(
    channel: Channel,
    appimage: std::path::PathBuf,
) -> Result<String> {
    let absolute = std::path::absolute(&appimage).map_err(|error| file_error(&appimage, error))?;
    let selected = absolute.to_str().ok_or(Error::InvalidEmulatorInstallation(
        "Choose a PPSSPP AppImage with a valid Unicode path",
    ))?;
    super::ppsspp::inspect_ppsspp_appimage(&absolute)?;
    save(channel, PPSSPP_APPIMAGE_FILE, selected, &[selected])?;
    Ok(selected.to_owned())
}

fn read<T: DeserializeOwned>(
    channel: Channel,
    filename: &str,
    validate: impl FnOnce(&T) -> io::Result<()>,
) -> Result<Option<T>> {
    #[cfg(windows)]
    let held = channel.hold_emulator_config(false)?;
    #[cfg(target_os = "linux")]
    let held = hold_emulator_config(channel, false)?;
    let Some(directory) = held else {
        return Ok(None);
    };
    let path = directory.path.join(filename);
    let read = || -> io::Result<T> {
        let file = open_no_follow(&path)?;
        if !file.metadata()?.is_file() {
            return Err(io::Error::other("Choose a regular emulator setup file"));
        }
        let mut bytes = Vec::new();
        file.take(MAX_PREFERENCES_BYTES + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_PREFERENCES_BYTES {
            return Err(io::Error::other("The emulator setup file is too large"));
        }
        let files = serde_json::from_slice(&bytes).map_err(io::Error::other)?;
        validate(&files)?;
        Ok(files)
    };
    match read() {
        Ok(files) => Ok(Some(files)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => {
            #[cfg(target_os = "linux")]
            let path = directory.display_path.join(filename);
            Err(file_error(&path, error))
        }
    }
}

fn save(
    channel: Channel,
    filename: &str,
    selection: &(impl Serialize + ?Sized),
    selected_paths: &[&str],
) -> Result<()> {
    let bytes = serde_json::to_vec(selection)
        .map_err(|_| Error::InvalidEmulatorInstallation("Could not encode the emulator setup"))?;
    if bytes.len() as u64 > MAX_PREFERENCES_BYTES {
        return Err(Error::InvalidEmulatorInstallation(
            "The emulator file paths are too long",
        ));
    }
    #[cfg(windows)]
    let held = channel.hold_emulator_config(true)?;
    #[cfg(target_os = "linux")]
    let held = hold_emulator_config(channel, true)?;
    let directory = held.ok_or(Error::DataDirectoryUnavailable)?;
    let path = directory.path.join(filename);
    let save = || -> io::Result<()> {
        match fs::symlink_metadata(&path) {
            Ok(metadata) if !metadata.is_file() => {
                return Err(io::Error::other("Choose a regular emulator setup file"));
            }
            Ok(_) => {
                for selected in selected_paths {
                    if same_file::is_same_file(&path, selected)? {
                        return Err(io::Error::other(
                            "Choose emulator files outside the saved setup file",
                        ));
                    }
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        let mut pending = tempfile::NamedTempFile::new_in(&directory.path)?;
        pending.write_all(&bytes)?;
        pending.as_file().sync_all()?;
        pending.persist(&path).map_err(|error| error.error)?;
        Ok(())
    };
    let result = save();
    #[cfg(target_os = "linux")]
    let path = directory.display_path.join(filename);
    result.map_err(|error| file_error(&path, error))
}

pub(super) fn validate_retroarch_paths(files: &RetroArchFiles) -> io::Result<()> {
    if [files.executable.as_str(), files.core.as_str()]
        .into_iter()
        .all(|path| Path::new(path).is_absolute())
    {
        Ok(())
    } else {
        Err(io::Error::other("Choose full paths to the RetroArch files"))
    }
}

#[cfg(windows)]
fn validate_ppsspp_path(archive: &str) -> io::Result<()> {
    if Path::new(archive).is_absolute() {
        Ok(())
    } else {
        Err(io::Error::other("Choose a full path to the PPSSPP ZIP"))
    }
}

fn file_error(path: &Path, source: io::Error) -> Error {
    Error::Io {
        path: path.into(),
        source,
    }
}

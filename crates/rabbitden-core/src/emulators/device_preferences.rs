use super::{RetroArchFiles, RetroArchSystem};
use crate::{Channel, Error, Result, paths::open_no_follow};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
};

const MAX_PREFERENCES_BYTES: u64 = 512 * 1024;
const PPSSPP_ARCHIVE_FILE: &str = "ppsspp-windows-portable.json";

fn retroarch_filename(system: RetroArchSystem) -> &'static str {
    match system {
        RetroArchSystem::NesFamicom => "retroarch.json",
        RetroArchSystem::GameBoy => "retroarch-game-boy.json",
    }
}

pub(super) fn read_retroarch(
    channel: Channel,
    system: RetroArchSystem,
) -> Result<Option<RetroArchFiles>> {
    read(
        channel,
        retroarch_filename(system),
        validate_retroarch_paths,
    )
}

pub(super) fn save_retroarch(
    channel: Channel,
    system: RetroArchSystem,
    files: &RetroArchFiles,
) -> Result<()> {
    save(
        channel,
        retroarch_filename(system),
        files,
        &[&files.executable, &files.core],
    )
}

pub(super) fn read_ppsspp_archive(channel: Channel) -> Result<Option<String>> {
    read(channel, PPSSPP_ARCHIVE_FILE, |archive: &String| {
        validate_ppsspp_path(archive)
    })
}

pub(super) fn save_ppsspp_archive(channel: Channel, archive: &str) -> Result<()> {
    validate_ppsspp_path(archive)
        .map_err(|_| Error::InvalidEmulatorInstallation("Choose a full path to the PPSSPP ZIP"))?;
    super::ppsspp::inspect_ppsspp_portable(Path::new(archive))?;
    save(channel, PPSSPP_ARCHIVE_FILE, archive, &[archive])
}

fn read<T: DeserializeOwned>(
    channel: Channel,
    filename: &str,
    validate: impl FnOnce(&T) -> io::Result<()>,
) -> Result<Option<T>> {
    let Some(directory) = channel.hold_emulator_config(false)? else {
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
        Err(error) => Err(file_error(&path, error)),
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
    let directory = channel
        .hold_emulator_config(true)?
        .ok_or(Error::DataDirectoryUnavailable)?;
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
    save().map_err(|error| file_error(&path, error))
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

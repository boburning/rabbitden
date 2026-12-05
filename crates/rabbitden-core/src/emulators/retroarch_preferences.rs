use super::{RetroArchFiles, RetroArchSystem};
use crate::{Channel, Error, Result, paths::open_no_follow};
use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
};

const MAX_PREFERENCES_BYTES: u64 = 512 * 1024;

fn filename(system: RetroArchSystem) -> &'static str {
    match system {
        RetroArchSystem::NesFamicom => "retroarch.json",
        RetroArchSystem::GameBoy => "retroarch-game-boy.json",
    }
}

pub(super) fn read(channel: Channel, system: RetroArchSystem) -> Result<Option<RetroArchFiles>> {
    let Some(directory) = channel.hold_emulator_config(false)? else {
        return Ok(None);
    };
    let path = directory.path.join(filename(system));
    let read = || -> io::Result<RetroArchFiles> {
        let file = open_no_follow(&path)?;
        if !file.metadata()?.is_file() {
            return Err(io::Error::other("Choose a regular RetroArch setup file"));
        }
        let mut bytes = Vec::new();
        file.take(MAX_PREFERENCES_BYTES + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_PREFERENCES_BYTES {
            return Err(io::Error::other("The RetroArch setup file is too large"));
        }
        let files = serde_json::from_slice(&bytes).map_err(io::Error::other)?;
        validate_paths(&files)?;
        Ok(files)
    };
    match read() {
        Ok(files) => Ok(Some(files)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(file_error(&path, error)),
    }
}

pub(super) fn save(
    channel: Channel,
    system: RetroArchSystem,
    files: &RetroArchFiles,
) -> Result<()> {
    let bytes = serde_json::to_vec(files)
        .map_err(|_| Error::InvalidEmulatorInstallation("Could not encode the RetroArch setup"))?;
    if bytes.len() as u64 > MAX_PREFERENCES_BYTES {
        return Err(Error::InvalidEmulatorInstallation(
            "The RetroArch file paths are too long",
        ));
    }
    let directory = channel
        .hold_emulator_config(true)?
        .ok_or(Error::DataDirectoryUnavailable)?;
    let path = directory.path.join(filename(system));
    let save = || -> io::Result<()> {
        match fs::symlink_metadata(&path) {
            Ok(metadata) if !metadata.is_file() => {
                return Err(io::Error::other("Choose a regular RetroArch setup file"));
            }
            Ok(_) => {
                for selected in [&files.executable, &files.core] {
                    if same_file::is_same_file(&path, selected)? {
                        return Err(io::Error::other(
                            "Choose RetroArch files outside the saved setup file",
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

pub(super) fn validate_paths(files: &RetroArchFiles) -> io::Result<()> {
    if [files.executable.as_str(), files.core.as_str()]
        .into_iter()
        .all(|path| Path::new(path).is_absolute())
    {
        Ok(())
    } else {
        Err(io::Error::other("Choose full paths to the RetroArch files"))
    }
}

fn file_error(path: &Path, source: io::Error) -> Error {
    Error::Io {
        path: path.into(),
        source,
    }
}

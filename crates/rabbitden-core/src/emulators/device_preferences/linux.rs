use super::file_error;
use crate::{Channel, Error, Result};
use cap_fs_ext::DirExt as _;
use cap_std::{ambient_authority, fs::Dir};
use std::{
    fs, io,
    os::fd::AsRawFd as _,
    path::{Path, PathBuf},
};

pub(super) struct EmulatorConfig {
    pub path: PathBuf,
    pub display_path: PathBuf,
    _directory: Dir,
}

pub(super) fn hold_emulator_config(
    channel: Channel,
    create: bool,
) -> Result<Option<EmulatorConfig>> {
    let directories = channel
        .directories()
        .ok_or(Error::DataDirectoryUnavailable)?;
    let display_path = directories.config;
    let root = display_path
        .parent()
        .and_then(Path::parent)
        .ok_or(Error::DataDirectoryUnavailable)?;
    let open = || -> io::Result<Dir> {
        if create {
            fs::create_dir_all(root)?;
        }
        let mut directory = Dir::open_ambient_dir(root, ambient_authority())?;
        for part in [channel.application_id(), "config"] {
            if create {
                match directory.create_dir(part) {
                    Ok(()) => (),
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => (),
                    Err(error) => return Err(error),
                }
            }
            directory = directory.open_dir_nofollow(part)?;
        }
        Ok(directory)
    };
    match open() {
        Ok(directory) => Ok(Some(EmulatorConfig {
            // Keep the opened directory as the authority for the shared atomic file writer.
            path: PathBuf::from(format!("/proc/self/fd/{}", directory.as_raw_fd())),
            display_path,
            _directory: directory,
        })),
        Err(error) if !create && error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(file_error(&display_path, error)),
    }
}

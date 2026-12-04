use super::{CORE_NAME, file_error};
use crate::{Error, Result, emulators::stage_emulator_binary};
use serde::Serialize;
use std::{env, io, path::Path};
use tokio::process::Command;

const EXECUTABLE_NAME: &str = "retroarch.exe";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct StagedInstallation {
    executable_sha256: String,
    core_sha256: String,
}

impl StagedInstallation {
    pub(super) fn require_temporary_play_profile(&self) -> Result<()> {
        // Official Windows x64 RetroArch 1.22.2 and the FCEUmm build used
        // for the protected windowed session. The probe accepts other builds.
        if self.executable_sha256
            != "81c11b6f24932bf7918f05eee8928035bff3887335fd2a081507c75e9d94d06a"
            || self.core_sha256
                != "88daadbb6f277144b97f363d489c4a91337c674d1393e5ab0955591cc21f3750"
        {
            return Err(Error::InvalidEmulatorInstallation(
                "Temporary play requires the verified Windows x64 RetroArch 1.22.2 and FCEUmm builds",
            ));
        }
        Ok(())
    }
}

pub(super) async fn prepare_command(
    directory: &Path,
    executable: &str,
    core: &str,
) -> Result<(Command, StagedInstallation)> {
    let original = Path::new(executable);
    let install_directory = original
        .parent()
        .filter(|_| {
            original
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case(EXECUTABLE_NAME))
        })
        .ok_or_else(|| {
            file_error(
                original,
                io::Error::new(io::ErrorKind::InvalidInput, "Choose retroarch.exe"),
            )
        })?;
    let dll_search = env::join_paths([install_directory]).map_err(|error| {
        file_error(
            install_directory,
            io::Error::new(io::ErrorKind::InvalidInput, error),
        )
    })?;

    // The Windows frontend uses its executable directory for default data paths.
    // Keep the selected installation as a DLL lookup directory and run from scratch.
    let staged_executable = directory.join(EXECUTABLE_NAME);
    let staged_core = directory.join(CORE_NAME);
    let mut command = Command::new(&staged_executable);
    let original = original.to_owned();
    let core = Path::new(core).to_owned();
    let staged = tokio::task::spawn_blocking(move || {
        Ok::<_, Error>(StagedInstallation {
            executable_sha256: stage_emulator_binary(&original, &staged_executable)?,
            core_sha256: stage_emulator_binary(&core, &staged_core)?,
        })
    })
    .await??;

    command.env_clear().env("PATH", dll_search);
    for key in ["SystemRoot", "windir", "SystemDrive"] {
        if let Some(value) = env::var_os(key) {
            command.env(key, value);
        }
    }
    for key in [
        "HOME",
        "USERPROFILE",
        "APPDATA",
        "LOCALAPPDATA",
        "TMP",
        "TEMP",
    ] {
        command.env(key, directory);
    }
    Ok((command, staged))
}

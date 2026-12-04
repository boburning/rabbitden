use super::{CORE_NAME, RetroArchSession, emulator_arguments, file_error};
use crate::{
    Error, Result,
    emulators::{emulator_capture_pipe, stage_emulator_binary},
};
use rabbitden_windows_process::SessionProcess;
use serde::Serialize;
use std::{
    collections::BTreeMap,
    env,
    ffi::{OsStr, OsString},
    io,
    path::Path,
    process::ExitStatus,
};
use tokio::io::AsyncRead;

mod workspace;
pub(super) use workspace::SessionWorkspace;

pub(super) struct SessionChild(SessionProcess);

impl SessionChild {
    pub(super) async fn wait(&mut self) -> io::Result<ExitStatus> {
        let process = self.0.waiter();
        tokio::task::spawn_blocking(move || process.wait()).await?
    }

    pub(super) async fn kill(&mut self) -> io::Result<()> {
        self.0.terminate()?;
        self.wait().await.map(|_| ())
    }
}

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

pub(super) async fn prepare_installation(
    directory: &Path,
    executable: &str,
    core: &str,
) -> Result<(OsString, StagedInstallation)> {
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
    let original = original.to_owned();
    let core = Path::new(core).to_owned();
    let staged = tokio::task::spawn_blocking(move || {
        Ok::<_, Error>(StagedInstallation {
            executable_sha256: stage_emulator_binary(&original, &staged_executable)?,
            core_sha256: stage_emulator_binary(&core, &staged_core)?,
        })
    })
    .await??;

    Ok((dll_search, staged))
}

pub(super) async fn start_session(
    directory: &Path,
    dll_search: &OsStr,
    session: RetroArchSession,
) -> io::Result<(SessionChild, impl AsyncRead + Unpin + use<>)> {
    let (stderr, writer) = emulator_capture_pipe().await?;
    let executable = directory.join(EXECUTABLE_NAME);
    // The session passes only fixed ASCII filenames and arguments. Windows
    // receives the actual executable and directory as separate wide paths.
    let command_line = std::iter::once(EXECUTABLE_NAME)
        .chain(emulator_arguments(session, CORE_NAME))
        .collect::<Vec<_>>()
        .join(" ");
    let child = SessionProcess::spawn(
        &executable,
        directory,
        OsStr::new(&command_line),
        &child_environment(directory, dll_search),
        writer,
    )?;
    Ok((SessionChild(child), stderr))
}

fn child_environment(directory: &Path, dll_search: &OsStr) -> BTreeMap<&'static str, OsString> {
    let mut variables = BTreeMap::from([("PATH", dll_search.to_owned())]);
    for key in ["SYSTEMROOT", "WINDIR", "SYSTEMDRIVE"] {
        if let Some(value) = env::var_os(key) {
            variables.insert(key, value);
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
        variables.insert(key, directory.as_os_str().to_owned());
    }

    variables
}

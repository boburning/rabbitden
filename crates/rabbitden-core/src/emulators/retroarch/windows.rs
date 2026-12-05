use super::{RetroArchSession, RetroArchSystem, emulator_arguments, file_error};
use crate::emulators::retroarch_session::RetroArchBinaryFingerprints;
use crate::{
    Error, Result,
    emulators::{RetroArchSetup, emulator_capture_pipe, stage_emulator_binary},
};
use rabbitden_windows_process::SessionProcess;
use std::{
    collections::BTreeMap,
    env,
    ffi::{OsStr, OsString},
    io,
    path::Path,
    process::ExitStatus,
};
use tokio::io::AsyncRead;

#[cfg(target_arch = "x86_64")]
pub(super) mod checkpoint;
pub(super) struct SessionChild(SessionProcess);

impl SessionChild {
    #[cfg(target_arch = "x86_64")]
    pub(super) fn window(&self) -> rabbitden_windows_process::ProcessWindow {
        self.0.window()
    }

    pub(super) async fn wait(&mut self) -> io::Result<ExitStatus> {
        let process = self.0.waiter();
        tokio::task::spawn_blocking(move || process.wait()).await?
    }

    pub(super) async fn kill(&mut self) -> io::Result<()> {
        self.0.terminate()?;
        self.wait().await.map(|_| ())
    }
}

// Official Windows x64 executable and cores from the verified portable release.
const RETROARCH_VERSION: &str = "1.22.2";
const RETROARCH_SHA256: &str = "81c11b6f24932bf7918f05eee8928035bff3887335fd2a081507c75e9d94d06a";
const FCEUMM_SHA256: &str = "88daadbb6f277144b97f363d489c4a91337c674d1393e5ab0955591cc21f3750";
const GAMBATTE_SHA256: &str = "c5ff161df48f2905140d06d3e70bd22a9dbc3b01c6cafa9df2364a7a1bd41abd";

const EXECUTABLE_NAME: &str = "retroarch.exe";
#[cfg(target_arch = "x86_64")]
pub(super) const CARTRIDGE_SAVE: &str = "cartridge.srm";

#[cfg(target_arch = "x86_64")]
pub(crate) fn known_save_context(
    context: &crate::RetroArchSaveContext,
    page_game_id: u32,
    ra_hash: &str,
) -> bool {
    let system = match context.system_id {
        super::NES_FAMICOM_SYSTEM_ID => RetroArchSystem::NesFamicom,
        super::GAME_BOY_SYSTEM_ID => RetroArchSystem::GameBoy,
        _ => return false,
    };
    known_session_context(context, page_game_id, ra_hash, system) && context.format == "srm"
}

#[cfg(target_arch = "x86_64")]
fn known_session_context(
    context: &crate::RetroArchSaveContext,
    page_game_id: u32,
    ra_hash: &str,
    system: RetroArchSystem,
) -> bool {
    let (system_id, _, _) = system.as_cartridge();
    context.system_id == system_id
        && context.page_game_id == page_game_id
        && context.ra_hash == ra_hash
        && context.retroarch_version == RETROARCH_VERSION
        && context.executable_sha256 == RETROARCH_SHA256
        && context.core_sha256 == qualified_core_sha256(system)
        && context.account_observed.is_none()
        && context.mode_observed.is_none()
}

fn qualified_core_sha256(system: RetroArchSystem) -> &'static str {
    match system {
        RetroArchSystem::NesFamicom => FCEUMM_SHA256,
        RetroArchSystem::GameBoy => GAMBATTE_SHA256,
    }
}

impl RetroArchBinaryFingerprints {
    fn setup(&self, system: RetroArchSystem) -> RetroArchSetup {
        let executable_matches = self.executable_sha256 == RETROARCH_SHA256;
        let core_matches = self.core_sha256 == qualified_core_sha256(system);
        if executable_matches && core_matches {
            RetroArchSetup::Qualified {
                retroarch_version: RETROARCH_VERSION,
            }
        } else {
            RetroArchSetup::UnqualifiedBuild {
                retroarch_version: RETROARCH_VERSION,
                executable_matches,
                core_matches,
            }
        }
    }

    pub(super) fn require_windowed_play_profile(&self, system: RetroArchSystem) -> Result<()> {
        match self.setup(system) {
            RetroArchSetup::Qualified { .. } => Ok(()),
            _ => Err(Error::InvalidEmulatorInstallation(match system {
                RetroArchSystem::NesFamicom => {
                    "Temporary play requires the verified Windows x64 RetroArch 1.22.2 and FCEUmm builds"
                }
                RetroArchSystem::GameBoy => {
                    "Game Boy play requires the verified Windows x64 RetroArch 1.22.2 and Gambatte builds"
                }
            })),
        }
    }
}

#[cfg(target_arch = "x86_64")]
pub(super) async fn require_game_boy_save(cartridge: &Path) -> Result<()> {
    use tokio::io::{AsyncReadExt, AsyncSeekExt};

    let check = async {
        let mut file = tokio::fs::File::open(cartridge).await?;
        let mut header = [0; 3];
        file.seek(io::SeekFrom::Start(0x147)).await?;
        file.read_exact(&mut header).await?;
        Ok::<_, io::Error>(header)
    };
    let header = check()
        .await
        .map_err(|error| file_error(&cartridge, error))?;
    // Only MBC1 battery-backed RAM is qualified for one-file SRAM capture.
    if !matches!(header, [0x03, _, 0x02 | 0x03]) {
        return Err(Error::InvalidSaveSnapshot(
            "This Game Boy cartridge cannot keep a save in RAbbitDen. Clear Keep a new cartridge save to play temporarily.",
        ));
    }
    Ok(())
}

#[cfg(target_arch = "x86_64")]
pub(super) fn save_context(
    copy: &crate::RaPreparedCopy,
    fingerprints: &RetroArchBinaryFingerprints,
    input_snapshot_id: Option<&str>,
    format: &str,
) -> crate::RetroArchSaveContext {
    crate::RetroArchSaveContext {
        system_id: copy.system_id,
        page_game_id: copy.listing.page_game_id,
        ra_hash: copy.ra_hash.clone(),
        listing_capture_sha256: copy.listing.capture_sha256.clone(),
        content_sha256: copy.output_sha256.clone(),
        retroarch_version: RETROARCH_VERSION.into(),
        executable_sha256: fingerprints.executable_sha256.clone(),
        core_sha256: fingerprints.core_sha256.clone(),
        format: format.into(),
        account_observed: None,
        mode_observed: None,
        input_snapshot_id: input_snapshot_id.map(str::to_owned),
    }
}

#[cfg(target_arch = "x86_64")]
pub(super) async fn capture_save(
    library: &crate::Library,
    channel: crate::Channel,
    directory: &Path,
    receipt: &crate::RetroArchSessionReceipt,
    log: &[u8],
    context: crate::RetroArchSaveContext,
) -> crate::RetroArchSaveCapture {
    use crate::RetroArchSaveCapture;

    if !receipt.completed() {
        return RetroArchSaveCapture::IncompleteSession;
    }
    let save_reported = log.split(|byte| *byte == b'\n').any(|line| {
        line.strip_suffix(b"\r").unwrap_or(line)
            == br#"[INFO] [SRAM] Saved successfully to ".\cartridge.srm"."#
    });
    if !save_reported {
        return RetroArchSaveCapture::NoSaveReported;
    }
    let save = directory.join(CARTRIDGE_SAVE);
    match library
        .snapshot_retroarch_save(
            channel,
            &receipt.copy_id,
            &receipt.source_sha256,
            &save,
            context,
            None,
        )
        .await
    {
        Ok(outcome) => outcome,
        Err(error) => RetroArchSaveCapture::Failed {
            code: error.code(),
            message: error.to_string(),
            retained_file: None,
        },
    }
}

fn selected_install_directory(original: &Path) -> Result<&Path> {
    original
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
        })
}

#[cfg(target_arch = "x86_64")]
pub(in crate::emulators::retroarch) async fn check_setup(
    executable: std::path::PathBuf,
    core: std::path::PathBuf,
    system: RetroArchSystem,
) -> Result<RetroArchSetup> {
    use crate::emulators::{MAX_BINARY_BYTES, SelectedFile};

    tokio::task::spawn_blocking(move || {
        let executable = SelectedFile::open(&executable, MAX_BINARY_BYTES)?;
        selected_install_directory(&executable.path)?;
        let core = SelectedFile::open(&core, MAX_BINARY_BYTES)?;
        let observed = RetroArchBinaryFingerprints {
            executable_sha256: executable.fingerprint()?,
            core_sha256: core.fingerprint()?,
        };
        executable.confirm()?;
        core.confirm()?;
        Ok(observed.setup(system))
    })
    .await?
}

pub(super) async fn prepare_installation(
    directory: &Path,
    executable: &str,
    core: &str,
    system: RetroArchSystem,
) -> Result<(OsString, RetroArchBinaryFingerprints)> {
    let (_, _, core_name) = system.as_cartridge();
    let original = Path::new(executable);
    let install_directory = selected_install_directory(original)?;
    let dll_search = env::join_paths([install_directory]).map_err(|error| {
        file_error(
            install_directory,
            io::Error::new(io::ErrorKind::InvalidInput, error),
        )
    })?;

    // The Windows frontend uses its executable directory for default data paths.
    // Keep the selected installation as a DLL lookup directory and run from scratch.
    let staged_executable = directory.join(EXECUTABLE_NAME);
    let staged_core = directory.join(core_name);
    let original = original.to_owned();
    let core = Path::new(core).to_owned();
    let staged = tokio::task::spawn_blocking(move || {
        Ok::<_, Error>(RetroArchBinaryFingerprints {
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
    system: RetroArchSystem,
    use_snapshot: bool,
) -> io::Result<(SessionChild, impl AsyncRead + Unpin + use<>)> {
    let (_, cartridge_name, core_name) = system.as_cartridge();
    let (stderr, writer) = emulator_capture_pipe().await?;
    let executable = directory.join(EXECUTABLE_NAME);
    // The session passes only fixed ASCII filenames and arguments. Windows
    // receives the actual executable and directory as separate wide paths.
    let command_line = std::iter::once(EXECUTABLE_NAME)
        .chain(emulator_arguments(
            session,
            core_name,
            cartridge_name,
            use_snapshot,
        ))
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

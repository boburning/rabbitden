use super::{CartridgeProfile, RetroArchSession, RetroArchSystem, emulator_arguments, file_error};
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
pub(super) const RETROARCH_VERSION: &str = "1.22.2";
const RETROARCH_SHA256: &str = "81c11b6f24932bf7918f05eee8928035bff3887335fd2a081507c75e9d94d06a";
const FCEUMM_SHA256: &str = "88daadbb6f277144b97f363d489c4a91337c674d1393e5ab0955591cc21f3750";
const GAMBATTE_SHA256: &str = "c5ff161df48f2905140d06d3e70bd22a9dbc3b01c6cafa9df2364a7a1bd41abd";
#[cfg(target_arch = "x86_64")]
const SNES9X_SHA256: &str = "d0ed1140957a30d893c5eaa573f9edb2ded7515a6a8c92e08c21e02c10432793";
#[cfg(target_arch = "x86_64")]
pub(super) const SNES_CORE_NAME: &str = "snes9x_libretro.dll";
#[cfg(target_arch = "x86_64")]
const MGBA_SHA256: &str = "0209adf404a8e0525f66a5dbc9cbc62be2733ce48d0a113a25b94df91118e8eb";
#[cfg(target_arch = "x86_64")]
pub(super) const GBA_CORE_NAME: &str = "mgba_libretro.dll";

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
        super::GAME_BOY_SYSTEM_ID | crate::store::GAME_BOY_COLOR_SYSTEM_ID => {
            RetroArchSystem::GameBoy
        }
        _ => return false,
    };
    known_session_context(
        context,
        page_game_id,
        ra_hash,
        CartridgeProfile::Standard(system),
    ) && context.format == "srm"
}

#[cfg(target_arch = "x86_64")]
fn known_session_context(
    context: &crate::RetroArchSaveContext,
    page_game_id: u32,
    ra_hash: &str,
    profile: CartridgeProfile,
) -> bool {
    context.page_game_id == page_game_id
        && context.ra_hash == ra_hash
        && context.retroarch_version == RETROARCH_VERSION
        && context.executable_sha256 == RETROARCH_SHA256
        && context.core_sha256 == qualified_core_sha256(profile)
        && context.account_observed.is_none()
        && context.mode_observed.is_none()
}

#[cfg(all(test, target_arch = "x86_64"))]
#[test]
fn game_boy_color_save_requires_the_qualified_gambatte_context() {
    let mut context = crate::RetroArchSaveContext {
        system_id: crate::store::GAME_BOY_COLOR_SYSTEM_ID,
        page_game_id: 7,
        ra_hash: "color hash".into(),
        listing_capture_sha256: "listing fingerprint".into(),
        content_sha256: "cartridge fingerprint".into(),
        retroarch_version: RETROARCH_VERSION.into(),
        executable_sha256: RETROARCH_SHA256.into(),
        core_sha256: GAMBATTE_SHA256.into(),
        format: "srm".into(),
        account_observed: None,
        mode_observed: None,
        input_snapshot_id: None,
    };
    assert!(known_save_context(&context, 7, "color hash"));
    assert!(!known_save_context(&context, 8, "color hash"));
    context.core_sha256 = FCEUMM_SHA256.into();
    assert!(!known_save_context(&context, 7, "color hash"));
    context.core_sha256 = GAMBATTE_SHA256.into();
    context.format = super::super::retroarch_session::CHECKPOINT_FORMAT.into();
    assert!(!known_save_context(&context, 7, "color hash"));
    assert!(checkpoint::known_game_boy_color_checkpoint_context(
        &context,
        7,
        "color hash",
    ));
    assert!(!checkpoint::known_checkpoint_context(
        &context,
        7,
        "color hash",
        RetroArchSystem::GameBoy,
    ));
}

#[cfg(all(test, target_arch = "x86_64"))]
#[test]
fn raw_cartridge_play_requires_its_pinned_core() {
    let observed = |core: &str| RetroArchBinaryFingerprints {
        executable_sha256: RETROARCH_SHA256.into(),
        core_sha256: core.into(),
    };
    let profiles = [
        (
            CartridgeProfile::SuperNintendo,
            SNES9X_SHA256,
            SNES_CORE_NAME,
            true,
        ),
        (
            CartridgeProfile::GameBoyAdvance,
            MGBA_SHA256,
            GBA_CORE_NAME,
            false,
        ),
    ];
    for (profile, pinned, core_name, records_recent_play) in profiles {
        assert!(
            observed(pinned)
                .require_windowed_play_profile(profile)
                .is_ok()
        );
        for other in [SNES9X_SHA256, MGBA_SHA256, GAMBATTE_SHA256, FCEUMM_SHA256] {
            if other != pinned {
                assert!(
                    observed(other)
                        .require_windowed_play_profile(profile)
                        .is_err()
                );
            }
        }
        assert!(
            observed(pinned)
                .require_windowed_play_profile(CartridgeProfile::Standard(RetroArchSystem::GameBoy))
                .is_err()
        );
        assert_eq!(profile.as_cartridge().2, core_name);
        assert_eq!(profile.records_recent_play(), records_recent_play);
    }
}

fn qualified_core_sha256(profile: CartridgeProfile) -> &'static str {
    match profile {
        CartridgeProfile::Standard(RetroArchSystem::NesFamicom) => FCEUMM_SHA256,
        CartridgeProfile::Standard(RetroArchSystem::GameBoy) => GAMBATTE_SHA256,
        #[cfg(target_arch = "x86_64")]
        CartridgeProfile::SuperNintendo => SNES9X_SHA256,
        #[cfg(target_arch = "x86_64")]
        CartridgeProfile::GameBoyAdvance => MGBA_SHA256,
    }
}

impl RetroArchBinaryFingerprints {
    fn setup(&self, profile: CartridgeProfile) -> RetroArchSetup {
        let executable_matches = self.executable_sha256 == RETROARCH_SHA256;
        let core_matches = self.core_sha256 == qualified_core_sha256(profile);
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

    pub(super) fn require_windowed_play_profile(&self, profile: CartridgeProfile) -> Result<()> {
        match self.setup(profile) {
            RetroArchSetup::Qualified { .. } => Ok(()),
            _ => Err(Error::InvalidEmulatorInstallation(match profile {
                CartridgeProfile::Standard(RetroArchSystem::NesFamicom) => {
                    "Temporary play requires the verified Windows x64 RetroArch 1.22.2 and FCEUmm builds"
                }
                CartridgeProfile::Standard(RetroArchSystem::GameBoy) => {
                    "Game Boy play requires the verified Windows x64 RetroArch 1.22.2 and Gambatte builds"
                }
                #[cfg(target_arch = "x86_64")]
                CartridgeProfile::SuperNintendo => {
                    "Super Nintendo play requires the verified Windows x64 RetroArch 1.22.2 and Snes9x builds"
                }
                #[cfg(target_arch = "x86_64")]
                CartridgeProfile::GameBoyAdvance => {
                    "Game Boy Advance play requires the verified Windows x64 RetroArch 1.22.2 and mGBA builds"
                }
            })),
        }
    }
}

#[cfg(target_arch = "x86_64")]
pub(super) async fn capture_save(
    library: &crate::Library,
    channel: Option<crate::Channel>,
    receipt: &crate::RetroArchSessionReceipt,
    log: &[u8],
    context: crate::RetroArchSaveContext,
    file: crate::emulators::retroarch_session::RetroArchSaveFile<'_>,
    order: Option<i64>,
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
    match library
        .snapshot_retroarch_save(
            channel,
            &receipt.copy_id,
            &receipt.source_sha256,
            file,
            context,
            order,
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
    profile: CartridgeProfile,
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
        Ok(observed.setup(profile))
    })
    .await?
}

pub(super) async fn prepare_installation(
    directory: &Path,
    executable: &str,
    core: &str,
    profile: CartridgeProfile,
) -> Result<(OsString, RetroArchBinaryFingerprints)> {
    let (_, _, core_name) = profile.as_cartridge();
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
    profile: CartridgeProfile,
    cartridge_name: &'static str,
    use_snapshot: bool,
) -> io::Result<(SessionChild, impl AsyncRead + Unpin + use<>)> {
    let (_, _, core_name) = profile.as_cartridge();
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

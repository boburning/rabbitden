use super::RetroArchSystem;
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
use super::{device_preferences, retroarch::CartridgeProfile};
use crate::{Channel, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RetroArchSetupSystem {
    NesFamicom,
    GameBoy,
    SuperNintendo,
    GameBoyAdvance,
}

impl RetroArchSetupSystem {
    pub fn standard(self) -> Option<RetroArchSystem> {
        match self {
            Self::NesFamicom => Some(RetroArchSystem::NesFamicom),
            Self::GameBoy => Some(RetroArchSystem::GameBoy),
            Self::SuperNintendo | Self::GameBoyAdvance => None,
        }
    }

    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    pub fn raw(self) -> Option<super::retroarch::RawCartridge> {
        match self {
            Self::SuperNintendo => Some(super::retroarch::RawCartridge::SuperNintendo),
            Self::GameBoyAdvance => Some(super::retroarch::RawCartridge::GameBoyAdvance),
            Self::NesFamicom | Self::GameBoy => None,
        }
    }

    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    fn profile(self) -> CartridgeProfile {
        match self {
            Self::NesFamicom => CartridgeProfile::Standard(RetroArchSystem::NesFamicom),
            Self::GameBoy => CartridgeProfile::Standard(RetroArchSystem::GameBoy),
            Self::SuperNintendo => CartridgeProfile::SuperNintendo,
            Self::GameBoyAdvance => CartridgeProfile::GameBoyAdvance,
        }
    }
}

impl From<RetroArchSystem> for RetroArchSetupSystem {
    fn from(system: RetroArchSystem) -> Self {
        match system {
            RetroArchSystem::NesFamicom => Self::NesFamicom,
            RetroArchSystem::GameBoy => Self::GameBoy,
        }
    }
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
impl From<super::retroarch::RawCartridge> for RetroArchSetupSystem {
    fn from(cartridge: super::retroarch::RawCartridge) -> Self {
        match cartridge {
            super::retroarch::RawCartridge::SuperNintendo => Self::SuperNintendo,
            super::retroarch::RawCartridge::GameBoyAdvance => Self::GameBoyAdvance,
        }
    }
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RetroArchSetup {
    UnsupportedPlatform,
    Rejected {
        reason: String,
    },
    UnqualifiedBuild {
        retroarch_version: String,
        executable_matches: bool,
        core_matches: bool,
    },
    Qualified {
        retroarch_version: String,
    },
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RetroArchSetupCheck {
    pub result: RetroArchSetup,
    pub observed_at: Option<String>,
}

impl RetroArchSetupCheck {
    pub fn unsupported() -> Self {
        Self {
            result: RetroArchSetup::UnsupportedPlatform,
            observed_at: None,
        }
    }

    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    fn observed(result: RetroArchSetup) -> Self {
        Self {
            result,
            observed_at: Some(jiff::Timestamp::now().to_string()),
        }
    }
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RetroArchFiles {
    pub executable: String,
    pub core: String,
}

/// A device choice and the file observation made when it was saved.
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SavedRetroArchSetup {
    pub executable: String,
    pub core: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_check: Option<RetroArchSetupCheck>,
}

impl SavedRetroArchSetup {
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    pub(super) fn matches_launch_files(&self, reviewed: &RetroArchFiles) -> bool {
        self.executable == reviewed.executable && self.core == reviewed.core
    }
}

impl From<SavedRetroArchSetup> for RetroArchFiles {
    fn from(setup: SavedRetroArchSetup) -> Self {
        Self {
            executable: setup.executable,
            core: setup.core,
        }
    }
}

/// Read device choices and their saved observation without inspecting the emulator files.
pub async fn read_retroarch_setup(
    channel: Channel,
    system: RetroArchSetupSystem,
) -> Result<Option<SavedRetroArchSetup>> {
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    {
        tokio::task::spawn_blocking(move || {
            device_preferences::read_retroarch(channel, system.profile())
        })
        .await?
    }
    #[cfg(not(all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    {
        let _ = (channel, system);
        Ok(None)
    }
}

/// Check the currently selected bytes without running the emulator.
pub async fn check_retroarch_setup(
    executable: PathBuf,
    core: PathBuf,
    system: RetroArchSetupSystem,
) -> Result<RetroArchSetupCheck> {
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    {
        let result = inspect_files(executable, core, system.profile(), false).await?;
        Ok(RetroArchSetupCheck::observed(result))
    }
    #[cfg(not(all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    {
        let _ = (executable, core, system);
        Ok(RetroArchSetupCheck::unsupported())
    }
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub(super) enum SetupInspection {
    Complete(RetroArchSetup),
    Mismatch(&'static str),
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
async fn inspect_files(
    executable: PathBuf,
    core: PathBuf,
    profile: CartridgeProfile,
    for_save: bool,
) -> Result<RetroArchSetup> {
    #[cfg(windows)]
    {
        let _ = for_save;
        super::retroarch::check_setup(executable, core, profile).await
    }
    #[cfg(target_os = "linux")]
    {
        let inspected = tokio::task::spawn_blocking(move || {
            super::retroarch::check_linux_setup(&executable, &core, profile)
        })
        .await??;
        match inspected {
            SetupInspection::Complete(result) => Ok(result),
            SetupInspection::Mismatch(reason) if for_save => {
                Err(crate::Error::InvalidEmulatorInstallation(reason))
            }
            SetupInspection::Mismatch(reason) => Ok(RetroArchSetup::Rejected {
                reason: reason.to_owned(),
            }),
        }
    }
}

/// Publish the selected paths and their qualification observation together.
pub async fn save_retroarch_setup(
    channel: Channel,
    files: RetroArchFiles,
    system: RetroArchSetupSystem,
) -> Result<RetroArchSetupCheck> {
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    {
        device_preferences::validate_retroarch_paths(&files.executable, &files.core).map_err(
            |_| {
                crate::Error::InvalidEmulatorInstallation(
                    "Choose full paths to the RetroArch files",
                )
            },
        )?;
        let profile = system.profile();
        let result = inspect_files(
            files.executable.as_str().into(),
            files.core.as_str().into(),
            profile,
            true,
        )
        .await?;
        let check = RetroArchSetupCheck::observed(result);
        if matches!(check.result, RetroArchSetup::Qualified { .. }) {
            let setup = SavedRetroArchSetup {
                executable: files.executable,
                core: files.core,
                last_check: Some(check.clone()),
            };
            tokio::task::spawn_blocking(move || {
                device_preferences::save_retroarch(channel, profile, &setup)
            })
            .await??;
        }
        Ok(check)
    }
    #[cfg(not(all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    {
        let _ = (channel, files, system);
        Ok(RetroArchSetupCheck::unsupported())
    }
}

#[cfg(all(test, windows, target_arch = "x86_64"))]
mod tests {
    use super::*;
    use std::fs;

    #[tokio::test]
    async fn checked_windows_files_report_the_observed_mismatch_and_time() {
        let fixture = tempfile::tempdir().unwrap();
        let executable = fixture.path().join("retroarch.exe");
        let core = fixture.path().join("snes9x_libretro.dll");
        fs::write(&executable, b"synthetic executable bytes").unwrap();
        fs::write(&core, b"synthetic core bytes").unwrap();

        let before = jiff::Timestamp::now();
        let checked = check_retroarch_setup(
            executable.clone(),
            core.clone(),
            RetroArchSetupSystem::SuperNintendo,
        )
        .await
        .unwrap();
        assert!(matches!(
            checked.result,
            RetroArchSetup::UnqualifiedBuild {
                executable_matches: false,
                core_matches: false,
                ..
            }
        ));
        let observed: jiff::Timestamp = checked.observed_at.unwrap().parse().unwrap();
        assert!((before..=jiff::Timestamp::now()).contains(&observed));

        fs::write(&executable, []).unwrap();
        let unusable =
            check_retroarch_setup(executable, core, RetroArchSetupSystem::SuperNintendo).await;
        assert!(matches!(
            unusable,
            Err(crate::Error::InvalidEmulatorInstallation(_))
        ));
    }
}

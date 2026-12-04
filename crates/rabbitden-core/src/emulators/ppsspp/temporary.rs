use super::PpssppBuildProfile;
use crate::{
    Error, PspHomebrewInspection, Result,
    backup::{StagedOutput, file_error},
    fingerprint::{fingerprint_copy, fingerprint_reader},
    paths::open_no_follow,
};
use serde::Serialize;
use std::{path::Path, process::ExitStatus};

pub(super) const MAX_LOG_BYTES: usize = 128 * 1024;
pub(super) const SETTINGS: &str = "[General]\nEnable Logging = True\nCheckForNewVersion = False\nLoadPlugins = False\n[Achievements]\nAchievementsEnable = False\nAchievementsEnableRAIntegration = False\n[Network]\nEnableWlan = False\n";

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum PpssppSessionResult {
    ProcessExited { receipt: Box<PpssppPlayReceipt> },
    Interrupted,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PpssppPlayReceipt {
    pub build: PpssppBuildProfile,
    pub content: PspHomebrewInspection,
    pub exit_code: Option<i32>,
    exit_success: bool,
    pub selected_content_boot_reported: bool,
    different_content_boot_reported: bool,
    boot_failed_reported: bool,
    log_complete: bool,
    pub cleanup_warning: Option<String>,
}

impl PpssppSessionResult {
    pub fn completed(&self) -> bool {
        matches!(self, Self::ProcessExited { receipt }
            if receipt.exit_success
                && receipt.selected_content_boot_reported
                && !receipt.different_content_boot_reported
                && !receipt.boot_failed_reported
                && receipt.log_complete)
    }
}

pub(super) fn stage_content(
    path: &Path,
    bytes: &[u8],
    content: &PspHomebrewInspection,
) -> Result<()> {
    let directory = path.parent().ok_or(Error::LibraryChanged)?;
    let length = content.size_bytes;
    let staging = StagedOutput::new(directory)?;
    fingerprint_copy(bytes, staging.file(), length, || Ok(()))
        .map_err(|error| file_error(staging.path(), std::io::Error::other(error)))?;
    let staged =
        open_no_follow(staging.path()).map_err(|error| file_error(staging.path(), error))?;
    let verified = fingerprint_reader(staged, Some(length), || Ok(()))
        .map_err(|error| file_error(staging.path(), std::io::Error::other(error)))?;
    if verified.sha256 != content.sha256 {
        return Err(Error::LibraryChanged);
    }
    staging.publish(path)
}

pub(super) struct BootEvidence<'a> {
    pub(super) log: &'a [u8],
    pub(super) complete: bool,
    pub(super) expected_path: &'a str,
    pub(super) source_file: &'a str,
}

impl BootEvidence<'_> {
    fn reports(&self) -> (bool, bool, bool) {
        let success = format!(" N[BOOT]: {}:391 Booted ", self.source_file);
        let failure = format!(" E[BOOT]: {}:259 Boot failed:", self.source_file);
        let mut selected = false;
        let mut different = false;
        let mut failed = false;
        for line in self.log.split(|byte| *byte == b'\n') {
            let Ok(line) = str::from_utf8(line) else {
                continue;
            };
            let line = line.strip_suffix('\r').unwrap_or(line);
            if let Some((prefix, report)) = line.split_once(&success)
                && is_native_log_prefix(prefix)
            {
                if report.strip_suffix("...") == Some(self.expected_path) {
                    selected = true;
                } else {
                    different = true;
                }
            }
            if let Some((prefix, _)) = line.split_once(&failure)
                && is_native_log_prefix(prefix)
            {
                failed = true;
            }
        }
        (selected, different, failed)
    }
}

pub(super) fn exited(
    build: PpssppBuildProfile,
    content: PspHomebrewInspection,
    exit: ExitStatus,
    evidence: BootEvidence<'_>,
    cleanup_warning: Option<String>,
) -> PpssppSessionResult {
    let (selected_content_boot_reported, different_content_boot_reported, boot_failed_reported) =
        evidence.reports();
    PpssppSessionResult::ProcessExited {
        receipt: Box::new(PpssppPlayReceipt {
            build,
            content,
            exit_code: exit.code(),
            exit_success: exit.success(),
            selected_content_boot_reported,
            different_content_boot_reported,
            boot_failed_reported,
            log_complete: evidence.complete && evidence.log.len() <= MAX_LOG_BYTES,
            cleanup_warning,
        }),
    }
}

fn is_native_log_prefix(prefix: &str) -> bool {
    let Some((time, thread)) = prefix.split_once(' ') else {
        return false;
    };
    let time = time.as_bytes();
    if time.len() != 9
        || !time.iter().enumerate().all(|(index, byte)| match index {
            2 | 5 => *byte == b':',
            _ => byte.is_ascii_digit(),
        })
    {
        return false;
    }
    let thread = thread.trim();
    !thread.is_empty()
        && thread.len() <= 32
        && thread
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b" _-.".contains(&byte))
}

#[cfg(test)]
mod tests {
    use super::BootEvidence;

    fn reports(log: &[u8]) -> (bool, bool, bool) {
        BootEvidence {
            log,
            complete: true,
            expected_path: "C:/Private Session/EBOOT.PBP",
            source_file: r"UI\EmuScreen.cpp",
        }
        .reports()
    }

    #[test]
    fn a_window_start_or_homebrew_printf_does_not_confirm_boot() {
        let startup_only = b"49:01:837 UI/NativeApp.cpp:728 I[SYSTEM]: Launching EmuScreen";
        assert_eq!(reports(startup_only), (false, false, false));
        let game_text = br"49:01:919 user_main    I[PRINTF]: text N[BOOT]: UI\EmuScreen.cpp:391 Booted C:/Private Session/EBOOT.PBP...";
        assert_eq!(reports(game_text), (false, false, false));
    }

    #[test]
    fn windows_boot_evidence_requires_the_exact_absolute_path_and_retains_failures() {
        let selected = b"49:01:919 idle0        N[BOOT]: UI\\EmuScreen.cpp:391 Booted C:/Private Session/EBOOT.PBP...\r\n";
        let other =
            b"49:01:919 idle0        N[BOOT]: UI\\EmuScreen.cpp:391 Booted EBOOT.PBP...\r\n";
        let failed = b"49:01:919 EmuThread    E[BOOT]: UI\\EmuScreen.cpp:259 Boot failed: Could not find executable\r\n";
        assert_eq!(reports(selected), (true, false, false));
        assert_eq!(
            reports(&[selected.as_slice(), other.as_slice(), failed.as_slice()].concat()),
            (true, true, true)
        );
    }

    #[test]
    fn linux_sandbox_paths_still_confirm_the_staged_file() {
        let selected =
            b"49:01:919 idle0        N[BOOT]: UI/EmuScreen.cpp:391 Booted /run/raden-game.pbp...\n";
        assert_eq!(
            BootEvidence {
                log: selected,
                complete: true,
                expected_path: "/run/raden-game.pbp",
                source_file: "UI/EmuScreen.cpp",
            }
            .reports(),
            (true, false, false)
        );
    }
}

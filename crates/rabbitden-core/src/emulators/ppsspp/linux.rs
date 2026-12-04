use super::{PpssppBuildProfile, RELEASE_URL, VERSION};
use crate::{
    Error, Library, PspHomebrewInspection, Result,
    backup::{StagedOutput, file_error},
    emulators::{session_output::collect_exit, stage_emulator_binary},
    fingerprint::{fingerprint_copy, fingerprint_reader},
    paths::open_no_follow,
};
use sandbox::{LocalDisplay, SANDBOX, start};
use serde::Serialize;
use std::{env, fs, os::unix::fs::PermissionsExt as _, path::Path};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

mod sandbox;

const APPIMAGE_SHA256: &str = "661c098e6b7f7610171a57b7c533ce8bba6f2312b71e76d61e850461973eba21";
const CONTENT: &str = "/run/raden-game.pbp";
const PROGRAM: &str = "/run/raden-ppsspp.AppImage";
const BOOT_REPORT: &str = " N[BOOT]: UI/EmuScreen.cpp:391 Booted ";
const MAX_LOG_BYTES: usize = 128 * 1024;
const SETTINGS: &str = "[General]\nCheckForNewVersion = False\n[Achievements]\nAchievementsEnable = False\nAchievementsEnableRAIntegration = False\n";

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
    log_complete: bool,
    pub cleanup_warning: Option<String>,
}

impl PpssppSessionResult {
    pub fn completed(&self) -> bool {
        matches!(self, Self::ProcessExited { receipt }
            if receipt.exit_success
                && receipt.selected_content_boot_reported
                && !receipt.different_content_boot_reported
                && receipt.log_complete)
    }
}

/// Run the verified homebrew and pinned AppImage in a temporary Linux X11 session.
pub async fn play_ppsspp_homebrew(
    library: &Library,
    copy_id: &str,
    appimage: &Path,
    cancelled: impl Future<Output = ()>,
) -> Result<PpssppSessionResult> {
    let display = LocalDisplay::read()?;
    if !Path::new(SANDBOX).is_file() {
        return Err(Error::InvalidEmulatorInstallation(
            "Temporary PPSSPP play requires Bubblewrap",
        ));
    }
    let (content, bytes) = library.read_psp_homebrew(copy_id).await?;
    let appimage = appimage.to_owned();
    let expected_size = content.size_bytes;
    let expected_sha256 = content.sha256.clone();
    let (workspace, checked_binary) = tokio::task::spawn_blocking(move || {
        let workspace = tempfile::Builder::new()
            .prefix("raden-ppsspp-")
            .permissions(fs::Permissions::from_mode(0o700))
            .tempdir()
            .map_err(|error| file_error(&env::temp_dir(), error))?;
        let program = workspace.path().join("PPSSPP.AppImage");
        let binary = stage_emulator_binary(&appimage, &program)?;
        if binary != APPIMAGE_SHA256 {
            return Err(Error::InvalidEmulatorInstallation(
                "Choose the official PPSSPP 1.20.4 Linux x64 AppImage",
            ));
        }
        stage_content(workspace.path(), &bytes, expected_size, &expected_sha256)?;
        let state = workspace.path().join("state");
        let config = state.join("config/ppsspp/PSP/SYSTEM");
        for directory in [
            config.as_path(),
            &state.join("profile"),
            &state.join("data"),
            &state.join("cache"),
        ] {
            fs::create_dir_all(directory).map_err(|error| file_error(directory, error))?;
        }
        let settings = config.join("ppsspp.ini");
        fs::write(&settings, SETTINGS).map_err(|error| file_error(&settings, error))?;
        Ok::<_, Error>((workspace, binary))
    })
    .await??;
    tokio::pin!(cancelled);
    tokio::select! {
        biased;
        () = &mut cancelled => return Ok(PpssppSessionResult::Interrupted),
        () = std::future::ready(()) => {},
    }

    let mut child = start(&display, workspace.path())
        .spawn()
        .map_err(|error| file_error(Path::new(SANDBOX), error))?;
    let stderr = child.stderr.take().ok_or_else(|| {
        file_error(
            Path::new(SANDBOX),
            std::io::Error::other("Missing PPSSPP output"),
        )
    })?;
    let mut control = child.stdin.take().ok_or_else(|| {
        file_error(
            Path::new(SANDBOX),
            std::io::Error::other("Missing PPSSPP control pipe"),
        )
    })?;
    let mut readiness = child.stdout.take().ok_or_else(|| {
        file_error(
            Path::new(SANDBOX),
            std::io::Error::other("Missing PPSSPP setup pipe"),
        )
    })?;
    let mut log = Vec::new();
    let (exit, output_complete) = tokio::select! {
        biased;
        () = &mut cancelled => {
            // Closing the pipe also stops a sandbox that has not finished setup.
            drop(control);
            child.wait().await.map_err(|error| file_error(Path::new(SANDBOX), error))?;
            return Ok(PpssppSessionResult::Interrupted);
        }
        outcome = async {
            let mut marker = [0; b"ready\n".len()];
            readiness.read_exact(&mut marker).await?;
            if &marker != b"ready\n" {
                return Err(std::io::Error::other("PPSSPP sandbox setup did not confirm readiness"));
            }
            control.write_all(b"play\n").await?;
            collect_exit(child.wait(), stderr, &mut log, MAX_LOG_BYTES).await
        } => {
            outcome.map_err(|error| file_error(Path::new(SANDBOX), error))?
        }
    };
    let (selected_content_boot_reported, different_content_boot_reported) = read_boot_reports(&log);
    let cleanup_warning = workspace.close().err().map(|error| error.to_string());
    Ok(PpssppSessionResult::ProcessExited {
        receipt: Box::new(PpssppPlayReceipt {
            build: PpssppBuildProfile {
                version: VERSION,
                channel: "stable_portable",
                platform: "linux",
                architecture: "x86_64",
                release_url: RELEASE_URL,
                bundle_sha256: APPIMAGE_SHA256,
                executable_sha256: checked_binary,
            },
            content,
            exit_code: exit.code(),
            exit_success: exit.success(),
            selected_content_boot_reported,
            different_content_boot_reported,
            log_complete: output_complete && log.len() <= MAX_LOG_BYTES,
            cleanup_warning,
        }),
    })
}

fn stage_content(directory: &Path, bytes: &[u8], length: u64, sha256: &str) -> Result<()> {
    let staging = StagedOutput::new(directory)?;
    fingerprint_copy(bytes, staging.file(), length, || Ok(()))
        .map_err(|error| file_error(staging.path(), std::io::Error::other(error)))?;
    let staged =
        open_no_follow(staging.path()).map_err(|error| file_error(staging.path(), error))?;
    let verified = fingerprint_reader(staged, Some(length), || Ok(()))
        .map_err(|error| file_error(staging.path(), std::io::Error::other(error)))?;
    if verified.sha256 != sha256 {
        return Err(Error::LibraryChanged);
    }
    staging.publish(&directory.join("game.pbp"))
}

fn read_boot_reports(log: &[u8]) -> (bool, bool) {
    let mut selected = false;
    let mut different = false;
    for line in log.split(|byte| *byte == b'\n') {
        let Ok(line) = str::from_utf8(line) else {
            continue;
        };
        let Some((prefix, report)) = line.split_once(BOOT_REPORT) else {
            continue;
        };
        if !is_native_log_prefix(prefix) {
            continue;
        }
        if report.strip_suffix("...") == Some(CONTENT) {
            selected = true;
        } else {
            different = true;
        }
    }
    (selected, different)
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
    use super::read_boot_reports;

    #[test]
    fn different_boot_report_remains_visible_after_a_matching_report() {
        let startup_only = b"49:01:837 UI/NativeApp.cpp:728 I[SYSTEM]: Launching EmuScreen";
        assert_eq!(read_boot_reports(startup_only), (false, false));
        let non_boot_record = b"49:01:919 user_main    I[PRINTF]: text N[BOOT]: UI/EmuScreen.cpp:391 Booted /run/raden-game.pbp...\n";
        assert_eq!(read_boot_reports(non_boot_record), (false, false));
        let selected =
            b"49:01:919 idle0        N[BOOT]: UI/EmuScreen.cpp:391 Booted /run/raden-game.pbp...
";
        assert_eq!(read_boot_reports(selected), (true, false));
        let other = b"49:01:919 idle0        N[BOOT]: UI/EmuScreen.cpp:391 Booted /run/other.pbp...
";
        assert_eq!(
            read_boot_reports(&[selected.as_slice(), other.as_slice()].concat()),
            (true, true)
        );
    }
}

//! Isolated execution of a verified cartridge in desktop RetroArch.

use crate::{Channel, Error, Library, RaPreparation, Result};
use serde::Serialize;
use std::{
    fs,
    future::ready,
    io,
    path::{Path, PathBuf},
    process::ExitStatus,
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt as _},
    time::timeout,
};

#[cfg(target_os = "linux")]
use std::{os::unix::fs::PermissionsExt as _, process::Stdio};
#[cfg(target_os = "linux")]
use tokio::process::{Child, Command};
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows::SessionChild as Child;

#[cfg(target_os = "linux")]
const CORE_NAME: &str = "fceumm_libretro.so";
#[cfg(windows)]
const CORE_NAME: &str = "fceumm_libretro.dll";

const CARTRIDGE: &str = "cartridge.nes";
const CONFIG: &str = "retroarch.cfg";
const MAX_LOG_BYTES: usize = 128 * 1024;
const TIMEOUT: Duration = Duration::from_secs(15);
const LOG_CLOSE_TIMEOUT: Duration = Duration::from_secs(2);
const HEADLESS_SETTINGS: &str = r#"
video_driver = "null"
audio_driver = "null"
input_driver = "null"
menu_driver = "rgui"
"#;
#[cfg(windows)]
const WINDOWED_SETTINGS: &str = r#"
video_driver = "gdi"
video_fullscreen = "false"
audio_driver = "wasapi"
input_driver = "dinput"
menu_driver = "null"
desktop_menu_enable = "false"
ui_menubar_enable = "false"
libretro_directory = "cores"
libretro_info_path = "cores"
input_menu_toggle = "nul"
input_menu_toggle_gamepad_combo = "0"
auto_overrides_enable = "false"
auto_remaps_enable = "false"
auto_shaders_enable = "false"
savefile_directory = "."
savestate_directory = "."
system_directory = "."
"#;
const ISOLATION_SETTINGS: &str = r#"
config_save_on_exit = "false"
content_history_enable = "false"
savestate_auto_load = "false"
savestate_auto_save = "false"
apply_cheats_after_load = "false"
cheevos_enable = "false"
"#;

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RetroArchSession {
    HeadlessProbe,
    #[cfg(windows)]
    TemporaryPlay,
}

impl RetroArchSession {
    fn settings(self) -> &'static str {
        match self {
            Self::HeadlessProbe => HEADLESS_SETTINGS,
            #[cfg(windows)]
            Self::TemporaryPlay => WINDOWED_SETTINGS,
        }
    }
}

#[derive(Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RetroArchSessionResult {
    PreparationRefused {
        preparation: Box<RaPreparation>,
    },
    ProcessExited {
        receipt: Box<RetroArchSessionReceipt>,
    },
    TimedOut,
    Interrupted,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RetroArchSessionReceipt {
    session: RetroArchSession,
    copy_id: String,
    page_game_id: u32,
    source_sha256: String,
    content_sha256: String,
    ra_hash: String,
    listing_capture_sha256: String,
    executable: String,
    core: String,
    #[cfg(windows)]
    staged_installation: windows::StagedInstallation,
    pub exit_code: Option<i32>,
    exit_success: bool,
    observation: RuntimeObservation,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RuntimeObservation {
    retroarch_version: Option<String>,
    content_load_reported: bool,
    different_content_load_reported: bool,
    core_initialization_reported: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    windows_display_server_reported: Option<bool>,
    content_run_reported: bool,
    log_truncated: bool,
}

impl RetroArchSessionResult {
    pub fn completed(&self) -> bool {
        matches!(self, Self::ProcessExited { receipt }
            if receipt.exit_success
                && receipt.observation.content_load_reported
                && !receipt.observation.different_content_load_reported
                && receipt.observation.core_initialization_reported
                && receipt.observation.content_run_reported
                && receipt.observation.windows_display_server_reported.unwrap_or(true)
                && !receipt.observation.log_truncated)
    }
}

pub struct RetroArchSelection<'a> {
    pub copy_id: &'a str,
    pub page_game_id: u32,
    pub executable: &'a Path,
    pub core: &'a Path,
}

pub async fn run_retroarch_session(
    library: &Library,
    channel: Channel,
    selection: RetroArchSelection<'_>,
    session: RetroArchSession,
    cancelled: impl Future<Output = ()>,
) -> Result<RetroArchSessionResult> {
    let RetroArchSelection {
        copy_id,
        page_game_id,
        executable,
        core,
    } = selection;
    check_core_name(core)?;
    let executable = canonical_file(executable)?;
    let core = canonical_file(core)?;
    tokio::pin!(cancelled);
    let workspace = temporary_session(channel)?;
    let directory =
        fs::canonicalize(workspace.path()).map_err(|error| file_error(workspace.path(), error))?;
    // The core owns the publication task. Let it settle before removing the workspace.
    let preparation = library
        .prepare_ra_copy(copy_id, 7, page_game_id, &directory.join(CARTRIDGE))
        .await;
    tokio::select! {
        biased;
        () = &mut cancelled => return Ok(RetroArchSessionResult::Interrupted),
        () = ready(()) => {},
    }
    let preparation = preparation?;
    let RaPreparation::Prepared { copy } = preparation else {
        return Ok(RetroArchSessionResult::PreparationRefused {
            preparation: Box::new(preparation),
        });
    };
    let config = directory.join(CONFIG);
    #[cfg(windows)]
    if matches!(session, RetroArchSession::TemporaryPlay) {
        // Win32 drag-and-drop selects from this directory. The single core
        // supplied by -L is staged beside the executable, outside the list.
        let cores = directory.join("cores");
        fs::create_dir(&cores).map_err(|error| file_error(&cores, error))?;
    }
    fs::write(&config, [session.settings(), ISOLATION_SETTINGS].concat())
        .map_err(|error| file_error(&config, error))?;

    #[cfg(target_os = "linux")]
    let (mut child, stderr) = start_linux_session(&directory, &executable, &core, session)
        .map_err(|error| file_error(Path::new(&executable), error))?;
    #[cfg(windows)]
    let (mut child, stderr, staged_installation) = {
        let (dll_search, staged) =
            windows::prepare_installation(&directory, &executable, &core).await?;
        tokio::select! {
            biased;
            () = &mut cancelled => return Ok(RetroArchSessionResult::Interrupted),
            () = ready(()) => {},
        }
        if matches!(session, RetroArchSession::TemporaryPlay) {
            staged.require_temporary_play_profile()?;
        }
        let (child, stderr) = windows::start_session(&directory, &dll_search, session)
            .await
            .map_err(|error| file_error(Path::new(&executable), error))?;
        (child, stderr, staged)
    };
    let mut log = Vec::new();
    let execution = async {
        let result = collect_exit(&mut child, stderr, &mut log);
        match session {
            RetroArchSession::HeadlessProbe => timeout(TIMEOUT, result).await.ok(),
            #[cfg(windows)]
            RetroArchSession::TemporaryPlay => Some(result.await),
        }
    };
    let completed = tokio::select! {
        biased;
        () = &mut cancelled => {
            child.kill().await.map_err(|error| file_error(Path::new(&executable), error))?;
            return Ok(RetroArchSessionResult::Interrupted);
        }
        result = execution => result,
    };
    let (exit, log_complete) = match completed {
        Some(Ok(exit)) => exit,
        Some(Err(error)) => {
            let _ = child.kill().await;
            return Err(file_error(Path::new(&executable), error));
        }
        None => {
            child
                .kill()
                .await
                .map_err(|error| file_error(Path::new(&executable), error))?;
            return Ok(RetroArchSessionResult::TimedOut);
        }
    };
    drop(child);
    workspace
        .close()
        .map_err(|error| file_error(&directory, error))?;
    let observation = observe(&log, log_complete, session);
    Ok(RetroArchSessionResult::ProcessExited {
        receipt: Box::new(RetroArchSessionReceipt {
            session,
            copy_id: copy.copy_id,
            page_game_id,
            source_sha256: copy.source_sha256,
            content_sha256: copy.output_sha256,
            ra_hash: copy.ra_hash,
            listing_capture_sha256: copy.listing.capture_sha256,
            executable,
            core,
            #[cfg(windows)]
            staged_installation,
            exit_code: exit.code(),
            exit_success: exit.success(),
            observation,
        }),
    })
}

fn emulator_arguments(session: RetroArchSession, core: &str) -> Vec<&str> {
    let mut arguments = vec![
        "--config",
        CONFIG,
        "-L",
        core,
        "--sram-mode",
        "noload-nosave",
        "--no-patch",
    ];
    if matches!(session, RetroArchSession::HeadlessProbe) {
        arguments.push("--max-frames=4");
    }
    arguments.push("--verbose");
    #[cfg(target_os = "linux")]
    arguments.push("--");
    arguments.push(CARTRIDGE);
    arguments
}

#[cfg(target_os = "linux")]
fn start_linux_session(
    directory: &Path,
    executable: &str,
    core: &str,
    session: RetroArchSession,
) -> io::Result<(Child, impl AsyncRead + Unpin)> {
    let mut command = Command::new(executable);
    command
        .current_dir(directory)
        .args(emulator_arguments(session, core))
        .env_clear()
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    for key in [
        "HOME",
        "XDG_CONFIG_HOME",
        "XDG_DATA_HOME",
        "XDG_STATE_HOME",
        "XDG_CACHE_HOME",
        "XDG_RUNTIME_DIR",
        "TMPDIR",
    ] {
        command.env(key, directory);
    }
    let mut child = command.spawn()?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| io::Error::other("Could not read RetroArch's log"))?;
    Ok((child, stderr))
}

// Keep reading after the retained prefix fills so a long session cannot block
// on a full pipe. Stop waiting for EOF if another process inherited the writer.
async fn collect_exit(
    child: &mut Child,
    mut stderr: impl AsyncRead + Unpin,
    log: &mut Vec<u8>,
) -> io::Result<(ExitStatus, bool)> {
    let drain = async {
        let mut chunk = [0; 4096];
        loop {
            let read = stderr.read(&mut chunk).await?;
            if read == 0 {
                return Ok::<_, io::Error>(());
            }
            let remaining = MAX_LOG_BYTES + 1 - log.len();
            log.extend_from_slice(&chunk[..read.min(remaining)]);
        }
    };
    tokio::pin!(drain);
    tokio::select! {
        result = &mut drain => {
            result?;
            Ok((child.wait().await?, true))
        }
        status = child.wait() => {
            let status = status?;
            let log_complete = match timeout(LOG_CLOSE_TIMEOUT, &mut drain).await {
                Ok(result) => { result?; true }
                Err(_) => false,
            };
            Ok((status, log_complete))
        }
    }
}

fn observe(log: &[u8], log_complete: bool, session: RetroArchSession) -> RuntimeObservation {
    let log_truncated = !log_complete || log.len() > MAX_LOG_BYTES;
    let windows_display_server_reported = match session {
        RetroArchSession::HeadlessProbe => None,
        #[cfg(windows)]
        RetroArchSession::TemporaryPlay => Some(false),
    };
    let log = String::from_utf8_lossy(&log[..log.len().min(MAX_LOG_BYTES)]);
    let mut observation = RuntimeObservation {
        retroarch_version: None,
        content_load_reported: false,
        different_content_load_reported: false,
        core_initialization_reported: false,
        windows_display_server_reported,
        content_run_reported: false,
        log_truncated,
    };
    for line in log.lines() {
        if let Some(version) = line.strip_prefix("[INFO] Version: ") {
            if version.len() <= 32
                && version
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b".-+".contains(&byte))
            {
                observation.retroarch_version = Some(version.into());
            }
        } else if let Some(path) = line
            .strip_prefix("[INFO] [Content]: Loading content file: ")
            .or_else(|| line.strip_prefix("[INFO] [Content] Loading content file: "))
        {
            if path == r#""cartridge.nes"."# {
                observation.content_load_reported = true;
            } else {
                observation.different_content_load_reported = true;
            }
        } else if line.starts_with("[INFO] [Core]: Geometry: ")
            || line.starts_with("[INFO] [Core] Geometry: ")
        {
            observation.core_initialization_reported = observation.content_load_reported;
        } else if line == r#"[INFO] [Video] Found display server: "win32"."# {
            if let Some(display) = &mut observation.windows_display_server_reported {
                *display = observation.core_initialization_reported;
            }
        } else if line.starts_with("[INFO] [Core]: Content ran for a total of: ")
            || line.starts_with("[INFO] [Runtime] Content ran for a total of: ")
        {
            observation.content_run_reported = observation.core_initialization_reported;
        }
    }
    observation
}

#[cfg(target_os = "linux")]
fn temporary_session(_channel: Channel) -> Result<tempfile::TempDir> {
    tempfile::Builder::new()
        .prefix("raden-retroarch-")
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .map_err(|error| file_error(&std::env::temp_dir(), error))
}

#[cfg(windows)]
fn temporary_session(channel: Channel) -> Result<windows::SessionWorkspace> {
    let cache = channel.hold_local_cache()?;
    let path = cache.path.clone();
    windows::SessionWorkspace::new(cache).map_err(|error| file_error(&path, error))
}

fn check_core_name(core: &Path) -> Result<()> {
    if core.file_name().is_none_or(|name| {
        if cfg!(windows) {
            !name.eq_ignore_ascii_case(CORE_NAME)
        } else {
            name != CORE_NAME
        }
    }) {
        return Err(file_error(
            core,
            io::Error::new(io::ErrorKind::InvalidInput, format!("Choose {CORE_NAME}")),
        ));
    }
    Ok(())
}

#[cfg(all(windows, target_arch = "x86_64"))]
pub(super) async fn check_setup(
    executable: PathBuf,
    core: PathBuf,
) -> Result<super::RetroArchSetup> {
    check_core_name(&core)?;
    windows::check_setup(executable, core).await
}

fn canonical_file(path: &Path) -> Result<String> {
    let canonical = fs::canonicalize(path).map_err(|error| file_error(path, error))?;
    if !canonical.is_file() {
        return Err(file_error(
            path,
            io::Error::new(io::ErrorKind::InvalidInput, "Choose a regular file"),
        ));
    }
    canonical
        .into_os_string()
        .into_string()
        .map_err(|path| Error::UnsupportedPath(PathBuf::from(path)))
}

fn file_error(path: &Path, source: io::Error) -> Error {
    Error::Io {
        path: path.to_owned(),
        source,
    }
}

#[cfg(test)]
mod tests {
    use super::{RetroArchSession, observe};

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn a_full_log_buffer_does_not_block_emulator_exit() {
        use super::{MAX_LOG_BYTES, Stdio, collect_exit, timeout};
        use std::time::Duration;
        use tokio::process::Command;

        let mut child = Command::new("/bin/sh")
            .args(["-c", "head -c 262144 /dev/zero >&2"])
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let stderr = child.stderr.take().unwrap();
        let mut log = Vec::new();
        let (exit, complete) = timeout(
            Duration::from_secs(5),
            collect_exit(&mut child, stderr, &mut log),
        )
        .await
        .unwrap()
        .unwrap();
        assert!(exit.success());
        assert!(complete);
        assert_eq!(log.len(), MAX_LOG_BYTES + 1);
    }

    #[test]
    fn modern_retroarch_log_requires_the_staged_cartridge_before_execution() {
        let content = "[INFO] [Content] Loading content file: \"cartridge.nes\".\r\n";
        let runtime = "[INFO] [Core] Geometry: 256x224, Aspect: 1.306.\r\n[INFO] [Runtime] Content ran for a total of: 00 hours, 00 minutes, 00 seconds.\r\n";
        let observed = observe(
            format!("{content}{runtime}").as_bytes(),
            true,
            RetroArchSession::HeadlessProbe,
        );
        assert!(observed.content_load_reported);
        assert!(!observed.different_content_load_reported);
        assert!(observed.core_initialization_reported);
        assert!(observed.content_run_reported);

        let wrong_content = content.replace("cartridge.nes", "another.nes");
        let observed = observe(
            format!("{wrong_content}{runtime}").as_bytes(),
            true,
            RetroArchSession::HeadlessProbe,
        );
        assert!(!observed.content_load_reported);
        assert!(observed.different_content_load_reported);
        assert!(!observed.core_initialization_reported);
        assert!(!observed.content_run_reported);
    }
}

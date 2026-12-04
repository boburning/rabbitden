//! Desktop adapters for a short, isolated RetroArch content check.

use rabbitden_core::{Channel, Error, Library, RaPreparation, Result};
use serde::Serialize;
use std::{
    fs,
    future::ready,
    io,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{io::AsyncReadExt as _, time::timeout};

#[cfg(target_os = "linux")]
use std::os::unix::fs::PermissionsExt as _;
#[cfg(target_os = "linux")]
use tokio::process::Command;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
const CORE_NAME: &str = "fceumm_libretro.so";
#[cfg(windows)]
const CORE_NAME: &str = "fceumm_libretro.dll";

const CARTRIDGE: &str = "cartridge.nes";
const CONFIG: &str = "retroarch.cfg";
const MAX_LOG_BYTES: usize = 128 * 1024;
const TIMEOUT: Duration = Duration::from_secs(15);
const SETTINGS: &str = r#"
video_driver = "null"
audio_driver = "null"
input_driver = "null"
menu_driver = "rgui"
config_save_on_exit = "false"
content_history_enable = "false"
savestate_auto_load = "false"
savestate_auto_save = "false"
apply_cheats_after_load = "false"
cheevos_enable = "false"
"#;

#[derive(Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub(super) enum ProbeResult {
    PreparationRefused { preparation: Box<RaPreparation> },
    ProcessExited { receipt: Box<LaunchReceipt> },
    TimedOut,
    Interrupted,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LaunchReceipt {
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
    exit_code: Option<i32>,
    exit_success: bool,
    observation: RuntimeObservation,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RuntimeObservation {
    retroarch_version: Option<String>,
    content_load_reported: bool,
    core_initialization_reported: bool,
    content_run_reported: bool,
    log_truncated: bool,
}

impl ProbeResult {
    pub(super) fn completed(&self) -> bool {
        matches!(self, Self::ProcessExited { receipt }
            if receipt.exit_success
                && receipt.observation.content_load_reported
                && receipt.observation.core_initialization_reported
                && receipt.observation.content_run_reported
                && !receipt.observation.log_truncated)
    }

    pub(super) fn print(&self) {
        match self {
            Self::PreparationRefused { preparation } => match preparation.as_ref() {
                RaPreparation::CopyRejected { reason } => super::print_ra_probe(reason),
                RaPreparation::ListingUnverified { ra_hash } => {
                    eprintln!("Hash {ra_hash} needs a unique match to the selected listing.");
                }
                _ => eprintln!("RADen could not prepare the temporary cartridge."),
            },
            Self::ProcessExited { receipt } => {
                if let Some(code) = receipt.exit_code {
                    println!("RetroArch exited with code {code}.");
                } else {
                    println!("RetroArch ended without an exit code.");
                }
                if self.completed() {
                    println!("RetroArch reported loading and running the verified cartridge.");
                } else {
                    eprintln!("The check could not confirm that RetroArch ran the cartridge.");
                }
            }
            Self::TimedOut => eprintln!("RetroArch did not exit before the probe timed out."),
            Self::Interrupted => eprintln!("The RetroArch probe was interrupted."),
        }
    }
}

pub(super) async fn probe(
    library: &Library,
    channel: Channel,
    copy_id: &str,
    page_game_id: u32,
    executable: &Path,
    core: &Path,
) -> Result<ProbeResult> {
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
    let executable = canonical_file(executable)?;
    let core = canonical_file(core)?;
    let cancelled = interruptions().map_err(|error| file_error(Path::new(&executable), error))?;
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
        () = &mut cancelled => return Ok(ProbeResult::Interrupted),
        () = ready(()) => {},
    }
    let preparation = preparation?;
    let RaPreparation::Prepared { copy } = preparation else {
        return Ok(ProbeResult::PreparationRefused {
            preparation: Box::new(preparation),
        });
    };
    let config = directory.join(CONFIG);
    fs::write(&config, SETTINGS).map_err(|error| file_error(&config, error))?;

    #[cfg(target_os = "linux")]
    let (mut command, core_argument) = (Command::new(&executable), core.as_str());
    #[cfg(windows)]
    let (mut command, core_argument, staged_installation) = {
        let (command, staged) = windows::prepare_command(&directory, &executable, &core).await?;
        tokio::select! {
            biased;
            () = &mut cancelled => return Ok(ProbeResult::Interrupted),
            () = ready(()) => {},
        }
        (command, CORE_NAME, staged)
    };
    command
        .current_dir(&directory)
        .args(["--config", CONFIG, "-L", core_argument])
        .args([
            "--sram-mode",
            "noload-nosave",
            "--no-patch",
            "--max-frames=4",
            "--verbose",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .kill_on_drop(true);
    #[cfg(target_os = "linux")]
    command.env_clear().env("LC_ALL", "C").arg("--");
    command.arg(CARTRIDGE);
    #[cfg(target_os = "linux")]
    for key in [
        "HOME",
        "XDG_CONFIG_HOME",
        "XDG_DATA_HOME",
        "XDG_STATE_HOME",
        "XDG_CACHE_HOME",
        "XDG_RUNTIME_DIR",
        "TMPDIR",
    ] {
        command.env(key, &directory);
    }
    #[cfg(target_os = "linux")]
    let (mut child, stderr) = {
        let mut child = command
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| file_error(Path::new(&executable), error))?;
        let stderr = child.stderr.take().ok_or_else(|| {
            file_error(
                Path::new(&executable),
                io::Error::other("Could not read RetroArch's log"),
            )
        })?;
        (child, stderr)
    };
    #[cfg(windows)]
    let (mut child, stderr) =
        rabbitden_core::start_emulator_capture(command, rabbitden_core::EmulatorStream::Stderr)
            .await
            .map_err(|error| file_error(Path::new(&executable), error))?;
    let mut log = Vec::new();
    let drain_log = async {
        stderr
            .take((MAX_LOG_BYTES + 1) as u64)
            .read_to_end(&mut log)
            .await
    };
    let completed = tokio::select! {
        biased;
        () = &mut cancelled => {
            child.kill().await.map_err(|error| file_error(Path::new(&executable), error))?;
            return Ok(ProbeResult::Interrupted);
        }
        result = timeout(TIMEOUT, async {
            tokio::try_join!(child.wait(), drain_log)
        }) => result,
    };
    let exit = match completed {
        Ok(Ok((status, _))) => status,
        Ok(Err(error)) => {
            let _ = child.kill().await;
            return Err(file_error(Path::new(&executable), error));
        }
        Err(_) => {
            child
                .kill()
                .await
                .map_err(|error| file_error(Path::new(&executable), error))?;
            return Ok(ProbeResult::TimedOut);
        }
    };
    Ok(ProbeResult::ProcessExited {
        receipt: Box::new(LaunchReceipt {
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
            observation: observe(&log),
        }),
    })
}

fn observe(log: &[u8]) -> RuntimeObservation {
    let log_truncated = log.len() > MAX_LOG_BYTES;
    let log = String::from_utf8_lossy(&log[..log.len().min(MAX_LOG_BYTES)]);
    let mut observation = RuntimeObservation {
        retroarch_version: None,
        content_load_reported: false,
        core_initialization_reported: false,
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
        } else if matches!(
            line,
            "[INFO] [Content]: Loading content file: \"cartridge.nes\"."
                | "[INFO] [Content] Loading content file: \"cartridge.nes\"."
        ) {
            observation.content_load_reported = true;
        } else if line.starts_with("[INFO] [Core]: Geometry: ")
            || line.starts_with("[INFO] [Core] Geometry: ")
        {
            observation.core_initialization_reported = observation.content_load_reported;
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
fn temporary_session(channel: Channel) -> Result<tempfile::TempDir> {
    let cache = channel.create_local_cache()?;
    tempfile::Builder::new()
        .prefix("raden-retroarch-")
        .tempdir_in(&cache)
        .map_err(|error| file_error(&cache, error))
}

#[cfg(target_os = "linux")]
fn interruptions() -> io::Result<impl Future<Output = ()>> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    Ok(async move {
        tokio::select! {
            _ = interrupt.recv() => {},
            _ = terminate.recv() => {},
        }
    })
}

#[cfg(windows)]
fn interruptions() -> io::Result<impl Future<Output = ()>> {
    use tokio::signal::windows::{ctrl_break, ctrl_c};
    let mut interrupt = ctrl_c()?;
    let mut terminate = ctrl_break()?;
    Ok(async move {
        tokio::select! {
            _ = interrupt.recv() => {},
            _ = terminate.recv() => {},
        }
    })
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
    use super::observe;

    #[test]
    fn modern_retroarch_log_requires_the_staged_cartridge_before_execution() {
        let content = "[INFO] [Content] Loading content file: \"cartridge.nes\".\r\n";
        let runtime = "[INFO] [Core] Geometry: 256x224, Aspect: 1.306.\r\n[INFO] [Runtime] Content ran for a total of: 00 hours, 00 minutes, 00 seconds.\r\n";
        let observed = observe(format!("{content}{runtime}").as_bytes());
        assert!(observed.content_load_reported);
        assert!(observed.core_initialization_reported);
        assert!(observed.content_run_reported);

        let wrong_content = content.replace("cartridge.nes", "another.nes");
        let observed = observe(format!("{wrong_content}{runtime}").as_bytes());
        assert!(!observed.content_load_reported);
        assert!(!observed.core_initialization_reported);
        assert!(!observed.content_run_reported);
    }
}

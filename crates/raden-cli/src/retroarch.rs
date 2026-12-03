//! Linux adapter for a short, isolated RetroArch content check.

use rabbitden_core::{Error, Library, RaPreparation, Result};
use serde::Serialize;
use std::{
    fs,
    future::ready,
    io,
    os::unix::fs::PermissionsExt as _,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::AsyncReadExt as _,
    process::Command,
    signal::unix::{SignalKind, signal},
    time::timeout,
};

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
    copy_id: &str,
    page_game_id: u32,
    executable: &Path,
    core: &Path,
) -> Result<ProbeResult> {
    if core
        .file_name()
        .is_none_or(|name| name != "fceumm_libretro.so")
    {
        return Err(file_error(
            core,
            io::Error::new(io::ErrorKind::InvalidInput, "Choose fceumm_libretro.so"),
        ));
    }
    let executable = canonical_file(executable)?;
    let core = canonical_file(core)?;
    let mut interrupt = signal(SignalKind::interrupt())
        .map_err(|error| file_error(Path::new(&executable), error))?;
    let mut terminate = signal(SignalKind::terminate())
        .map_err(|error| file_error(Path::new(&executable), error))?;
    let cancelled = async {
        tokio::select! {
            _ = interrupt.recv() => {},
            _ = terminate.recv() => {},
        }
    };
    tokio::pin!(cancelled);
    let workspace = tempfile::Builder::new()
        .prefix("raden-retroarch-")
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .map_err(|error| file_error(&std::env::temp_dir(), error))?;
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

    let mut command = Command::new(&executable);
    command
        .current_dir(&directory)
        .env_clear()
        .env("LC_ALL", "C")
        .args(["--config", CONFIG, "-L", &core])
        .args([
            "--sram-mode",
            "noload-nosave",
            "--no-patch",
            "--max-frames=4",
            "--verbose",
            "--",
            CARTRIDGE,
        ])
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
        command.env(key, &directory);
    }
    let mut child = command
        .spawn()
        .map_err(|error| file_error(Path::new(&executable), error))?;
    let Some(stderr) = child.stderr.take() else {
        let _ = child.kill().await;
        return Err(file_error(
            Path::new(&executable),
            io::Error::other("Could not read RetroArch's log"),
        ));
    };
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
        } else if line == "[INFO] [Content]: Loading content file: \"cartridge.nes\"." {
            observation.content_load_reported = true;
        } else if line.starts_with("[INFO] [Core]: Geometry: ") {
            observation.core_initialization_reported = observation.content_load_reported;
        } else if line.starts_with("[INFO] [Core]: Content ran for a total of: ") {
            observation.content_run_reported = observation.core_initialization_reported;
        }
    }
    observation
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

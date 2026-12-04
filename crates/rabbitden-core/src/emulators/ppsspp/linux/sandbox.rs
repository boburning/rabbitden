use super::{CONTENT, PROGRAM};
use crate::{Error, Result};
use std::{
    env, fs,
    os::unix::fs::FileTypeExt as _,
    path::{Path, PathBuf},
    process::Stdio,
};
use tokio::process::Command;

pub(super) const SANDBOX: &str = "/usr/bin/bwrap";

pub(super) struct LocalDisplay {
    name: String,
    socket: PathBuf,
    authority: Option<PathBuf>,
    audio: PathBuf,
}

impl LocalDisplay {
    pub(super) fn read() -> Result<Self> {
        let missing_display = || {
            Error::InvalidEmulatorInstallation("Temporary PPSSPP play requires a local X11 display")
        };
        let name = env::var("DISPLAY").map_err(|_| missing_display())?;
        let (display, _) = name.split_once('.').unwrap_or((&name, ""));
        let number = display
            .strip_prefix(':')
            .and_then(|number| number.parse::<u16>().ok())
            .ok_or_else(missing_display)?;
        let socket = PathBuf::from(format!("/tmp/.X11-unix/X{number}"));
        if !is_socket(&socket) {
            return Err(missing_display());
        }
        let authority = env::var_os("XAUTHORITY")
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                directories::BaseDirs::new().map(|dirs| dirs.home_dir().join(".Xauthority"))
            });
        let authority = authority.filter(|path| path.is_file());
        let audio = env::var("PULSE_SERVER")
            .ok()
            .and_then(|server| server.strip_prefix("unix:").map(PathBuf::from))
            .or_else(|| {
                env::var_os("XDG_RUNTIME_DIR").map(|dir| PathBuf::from(dir).join("pulse/native"))
            })
            .filter(|path| path.is_absolute() && is_socket(path))
            .ok_or(Error::InvalidEmulatorInstallation(
                "Temporary PPSSPP play requires a local PulseAudio socket",
            ))?;
        Ok(Self {
            name,
            socket,
            authority,
            audio,
        })
    }
}

fn is_socket(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|metadata| metadata.file_type().is_socket())
}

pub(super) fn start(display: &LocalDisplay, workspace: &Path) -> Command {
    let mut command = Command::new(SANDBOX);
    command
        .env_clear()
        .process_group(0)
        .args([
            "--unshare-all",
            "--unshare-user",
            "--disable-userns",
            "--as-pid-1",
            "--new-session",
            "--clearenv",
            "--ro-bind",
            "/usr",
            "/usr",
            "--symlink",
            "usr/bin",
            "/bin",
            "--symlink",
            "usr/lib",
            "/lib",
            "--symlink",
            "usr/lib64",
            "/lib64",
            "--ro-bind-try",
            "/etc/ld.so.cache",
            "/etc/ld.so.cache",
            "--ro-bind-try",
            "/etc/fonts",
            "/etc/fonts",
            "--proc",
            "/proc",
            "--dev",
            "/dev",
            "--tmpfs",
            "/tmp",
            "--perms",
            "0700",
            "--dir",
            "/run/user",
        ])
        .arg("--ro-bind")
        .arg(&display.socket)
        .arg(&display.socket)
        .arg("--ro-bind")
        .arg(&display.audio)
        .arg("/run/pulse")
        .arg("--bind")
        .arg(workspace.join("state"))
        .arg("/work")
        .arg("--ro-bind")
        .arg(workspace.join("game.pbp"))
        .arg(CONTENT)
        .arg("--ro-bind")
        .arg(workspace.join("PPSSPP.AppImage"))
        .arg(PROGRAM);
    if let Some(authority) = &display.authority {
        command
            .arg("--ro-bind")
            .arg(authority)
            .arg("/run/display-auth")
            .args(["--setenv", "XAUTHORITY", "/run/display-auth"]);
    }
    command
        .args([
            "--chdir",
            "/work",
            "--setenv",
            "PATH",
            "/usr/bin:/bin",
            "--setenv",
            "LC_ALL",
            "C.UTF-8",
            "--setenv",
            "HOME",
            "/work/profile",
            "--setenv",
            "XDG_CONFIG_HOME",
            "/work/config",
            "--setenv",
            "XDG_DATA_HOME",
            "/work/data",
            "--setenv",
            "XDG_CACHE_HOME",
            "/work/cache",
            "--setenv",
            "XDG_RUNTIME_DIR",
            "/run/user",
            "--setenv",
            "TMPDIR",
            "/tmp",
            "--setenv",
            "SDL_VIDEODRIVER",
            "x11",
            "--setenv",
            "SDL_AUDIODRIVER",
            "pulseaudio",
            "--setenv",
            "PULSE_SERVER",
            "unix:/run/pulse",
            "--setenv",
            "LIBGL_ALWAYS_SOFTWARE",
            "1",
            "--setenv",
            "DISABLE_AUTO_UPDATES",
            "1",
            "--setenv",
            "DISPLAY",
            &display.name,
            "/bin/sh",
            "-c",
            include_str!("session.sh"),
            "raden-ppsspp",
            PROGRAM,
            "--appimage-extract-and-run",
            "--windowed",
            "--escape-exit",
            "--loglevel=1",
            CONTENT,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

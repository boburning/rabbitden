use crate::{Error, Result};
use std::{
    env, fs,
    os::unix::fs::FileTypeExt as _,
    path::{Path, PathBuf},
};
use tokio::process::Command;

#[cfg(target_arch = "x86_64")]
pub(super) mod battery_save;
#[cfg(target_arch = "x86_64")]
pub(super) mod installation;

pub(super) const WINDOWED_SETTINGS: &str = r#"
video_driver = "gl"
video_context_driver = "x"
video_fullscreen = "false"
audio_driver = "alsa"
input_driver = "x"
menu_driver = "null"
desktop_menu_enable = "false"
ui_menubar_enable = "false"
input_menu_toggle = "nul"
input_menu_toggle_gamepad_combo = "0"
auto_overrides_enable = "false"
auto_remaps_enable = "false"
auto_shaders_enable = "false"
savefile_directory = "."
savestate_directory = "."
system_directory = "."
"#;

pub(super) struct Display {
    name: String,
    authority: Option<PathBuf>,
}

impl Display {
    pub(super) fn read() -> Result<Self> {
        let unavailable = || {
            Error::InvalidEmulatorInstallation(
                "Windowed RetroArch play requires a local X11 display",
            )
        };
        let selected = env::var("DISPLAY").map_err(|_| unavailable())?;
        let (number, name) = local_display(&selected).ok_or_else(unavailable)?;
        if !fs::metadata(format!("/tmp/.X11-unix/X{number}"))
            .is_ok_and(|metadata| metadata.file_type().is_socket())
        {
            return Err(unavailable());
        }

        let authority =
            if let Some(path) = env::var_os("XAUTHORITY").filter(|path| !path.is_empty()) {
                let path = PathBuf::from(path);
                Some(
                    authority_file(&path).ok_or(Error::InvalidEmulatorInstallation(
                        "The selected X11 authority file is unavailable",
                    ))?,
                )
            } else {
                directories::BaseDirs::new()
                    .and_then(|dirs| authority_file(&dirs.home_dir().join(".Xauthority")))
            };
        Ok(Self { name, authority })
    }

    pub(super) fn configure(&self, command: &mut Command) {
        command.env("DISPLAY", &self.name);
        if let Some(authority) = &self.authority {
            command.env("XAUTHORITY", authority);
        }
    }
}

fn local_display(name: &str) -> Option<(u16, String)> {
    let name = name.strip_prefix("unix/").unwrap_or(name);
    let name = name.strip_prefix(':')?;
    let (display, screen) = name.split_once('.').unwrap_or((name, "0"));
    if [display, screen]
        .into_iter()
        .any(|part| part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()))
    {
        return None;
    }
    let display = display.parse::<u16>().ok()?;
    let screen = screen.parse::<u16>().ok()?;
    // An unspecified transport can fall back to TCP even with an empty host.
    Some((display, format!("unix/:{display}.{screen}")))
}

fn authority_file(path: &Path) -> Option<PathBuf> {
    fs::canonicalize(path).ok().filter(|path| path.is_file())
}

#[cfg(target_arch = "x86_64")]
pub(super) fn retain_session_file(workspace: tempfile::TempDir, name: &str) -> std::io::Result<()> {
    // Keep the already verified file in place. A full filesystem or a
    // read-only temporary parent can prevent creating a second copy.
    let directory = workspace.keep();
    for item in fs::read_dir(directory)? {
        let item = item?;
        if item.file_name() != name {
            if item.file_type()?.is_dir() {
                fs::remove_dir_all(item.path())?;
            } else {
                fs::remove_file(item.path())?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::local_display;

    #[test]
    fn accepts_only_local_displays_and_explicitly_selects_unix_transport() {
        assert_eq!(local_display(":94"), Some((94, "unix/:94.0".into())));
        assert_eq!(local_display("unix/:94.2"), Some((94, "unix/:94.2".into())));
        for name in ["localhost:94", "tcp/:94", ":94.0.extra", ":+94", ":94."] {
            assert_eq!(local_display(name), None, "{name}");
        }
    }
}

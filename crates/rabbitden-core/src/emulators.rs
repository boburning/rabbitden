#[cfg(any(target_os = "linux", windows))]
pub(crate) mod retroarch;
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
use retroarch::CartridgeProfile;
#[cfg(any(target_os = "linux", windows))]
mod session_output;

use crate::{
    Channel, Error, Result, fingerprint::fingerprint_reader, paths::open_no_follow,
    scanner::verify_unchanged,
};
use serde::Serialize;
use std::{
    env::consts::{ARCH, OS},
    fs::{self, File, Metadata},
    io::{self, Read},
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    process::{Child, Command},
    time::timeout,
};

pub(crate) const NES_FAMICOM_SYSTEM_ID: u32 = 7;
pub(crate) const GAME_BOY_SYSTEM_ID: u32 = 4;

const MAX_BINARY_BYTES: u64 = 128 * 1024 * 1024;
const MAX_CORE_INFO_BYTES: u64 = 64 * 1024;
const MAX_VERSION_BYTES: u64 = 4096;

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod active_linux_play;
mod active_retroarch;
mod ppsspp;
#[cfg(windows)]
mod windows_workspace;
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub use active_linux_play::ActiveLinuxPlay;
pub use active_retroarch::{ActiveRetroArchPlay, RetroArchPlayScope, RetroArchWindowReturn};
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub use ppsspp::play_managed_ppsspp_homebrew;
#[cfg(all(any(target_os = "linux", windows), target_arch = "x86_64"))]
mod device_preferences;
pub(crate) mod retroarch_recovery;
pub(crate) mod retroarch_session;

pub use ppsspp::{PpssppBuildProfile, inspect_ppsspp_appimage, inspect_ppsspp_portable};
#[cfg(all(any(target_os = "linux", windows), target_arch = "x86_64"))]
pub use ppsspp::{PpssppPlayReceipt, PpssppSessionResult, play_ppsspp_homebrew};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RetroArchInstallation {
    pub host_os: &'static str,
    pub host_architecture: &'static str,
    pub build: RetroArchBuild,
    pub executable_sha256: String,
    pub core_sha256: String,
    pub core_info_sha256: String,
    pub core_declaration: LibretroCoreDeclaration,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RetroArchBuild {
    pub version: String,
    pub git_revision: Option<String>,
    pub word_size: Option<u8>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibretroCoreDeclaration {
    pub core_name: String,
    pub system_id: String,
    pub supported_extensions: Vec<String>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RetroArchSetup {
    UnsupportedPlatform,
    UnqualifiedBuild {
        retroarch_version: &'static str,
        executable_matches: bool,
        core_matches: bool,
    },
    Qualified {
        retroarch_version: &'static str,
    },
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Copy, Debug, serde::Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RetroArchSystem {
    NesFamicom,
    GameBoy,
}

impl RetroArchSystem {
    pub(crate) fn system_id(self) -> u32 {
        match self {
            Self::NesFamicom => NES_FAMICOM_SYSTEM_ID,
            Self::GameBoy => GAME_BOY_SYSTEM_ID,
        }
    }

    pub(crate) fn from_system_id(system_id: i64) -> Result<Self> {
        match u32::try_from(system_id).ok() {
            Some(NES_FAMICOM_SYSTEM_ID) => Ok(Self::NesFamicom),
            Some(GAME_BOY_SYSTEM_ID) => Ok(Self::GameBoy),
            _ => Err(Error::InvalidStoredValue(
                "Invalid RetroArch system ID".into(),
            )),
        }
    }
}

/// Device choices. Current qualification is checked against the selected files.
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, serde::Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RetroArchFiles {
    pub executable: String,
    pub core: String,
}

/// Read the channel's last saved file choices without creating configuration.
pub async fn read_retroarch_files(
    channel: Channel,
    system: RetroArchSystem,
) -> Result<Option<RetroArchFiles>> {
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        tokio::task::spawn_blocking(move || {
            device_preferences::read_retroarch(channel, CartridgeProfile::Standard(system))
        })
        .await?
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        tokio::task::spawn_blocking(move || {
            device_preferences::read_linux_retroarch(channel, CartridgeProfile::Standard(system))
        })
        .await?
    }
    #[cfg(not(all(any(target_os = "linux", windows), target_arch = "x86_64")))]
    {
        let _ = (channel, system);
        Ok(None)
    }
}

/// Replace saved file choices only after current qualification succeeds.
pub async fn save_retroarch_files(
    channel: Channel,
    files: RetroArchFiles,
    system: RetroArchSystem,
) -> Result<RetroArchSetup> {
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        save_windows_retroarch(channel, files, CartridgeProfile::Standard(system)).await
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        tokio::task::spawn_blocking(move || {
            device_preferences::save_linux_retroarch(
                channel,
                CartridgeProfile::Standard(system),
                &files,
            )
        })
        .await?
    }
    #[cfg(not(all(any(target_os = "linux", windows), target_arch = "x86_64")))]
    {
        let _ = (channel, files, system);
        Ok(RetroArchSetup::UnsupportedPlatform)
    }
}

/// Replace a saved Windows setup only after the selected files qualify.
#[cfg(all(windows, target_arch = "x86_64"))]
async fn save_windows_retroarch(
    channel: Channel,
    files: RetroArchFiles,
    profile: CartridgeProfile,
) -> Result<RetroArchSetup> {
    device_preferences::validate_retroarch_paths(&files).map_err(|_| {
        Error::InvalidEmulatorInstallation("Choose full paths to the RetroArch files")
    })?;
    let result = retroarch::check_setup(
        files.executable.as_str().into(),
        files.core.as_str().into(),
        profile,
    )
    .await?;
    if matches!(result, RetroArchSetup::Qualified { .. }) {
        tokio::task::spawn_blocking(move || {
            device_preferences::save_retroarch(channel, profile, &files)
        })
        .await??;
    }
    Ok(result)
}

/// Read the channel's saved Windows PPSSPP archive path without creating configuration.
#[cfg(all(windows, target_arch = "x86_64"))]
pub async fn read_ppsspp_archive(channel: Channel) -> Result<Option<String>> {
    tokio::task::spawn_blocking(move || device_preferences::read_ppsspp_archive(channel)).await?
}

/// Check the selected release before replacing the channel's saved archive.
#[cfg(all(windows, target_arch = "x86_64"))]
pub async fn save_ppsspp_archive(channel: Channel, archive: String) -> Result<String> {
    tokio::task::spawn_blocking(move || {
        device_preferences::save_ppsspp_archive(channel, &archive)?;
        Ok(archive)
    })
    .await?
}

/// Read the selected Linux x64 Game Boy paths without creating configuration.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub async fn read_linux_game_boy_retroarch(channel: Channel) -> Result<Option<RetroArchFiles>> {
    read_retroarch_files(channel, RetroArchSystem::GameBoy).await
}

/// Remember the qualified Debian RetroArch and Gambatte pair for this channel.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub async fn save_linux_game_boy_retroarch(
    channel: Channel,
    files: RetroArchFiles,
) -> Result<RetroArchFiles> {
    tokio::task::spawn_blocking(move || {
        device_preferences::save_linux_retroarch(
            channel,
            CartridgeProfile::Standard(RetroArchSystem::GameBoy),
            &files,
        )?;
        Ok(files)
    })
    .await?
}

/// Read the channel's saved RetroArch and Snes9x paths.
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub async fn read_super_nintendo_retroarch(channel: Channel) -> Result<Option<RetroArchFiles>> {
    tokio::task::spawn_blocking(move || {
        #[cfg(windows)]
        {
            device_preferences::read_retroarch(channel, CartridgeProfile::SuperNintendo)
        }
        #[cfg(target_os = "linux")]
        {
            device_preferences::read_linux_retroarch(channel, CartridgeProfile::SuperNintendo)
        }
    })
    .await?
}

/// Verify the RetroArch and Snes9x pair, then remember it for this channel.
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub async fn save_super_nintendo_retroarch(
    channel: Channel,
    files: RetroArchFiles,
) -> Result<RetroArchSetup> {
    #[cfg(windows)]
    {
        save_windows_retroarch(channel, files, CartridgeProfile::SuperNintendo).await
    }
    #[cfg(target_os = "linux")]
    {
        tokio::task::spawn_blocking(move || {
            device_preferences::save_linux_retroarch(
                channel,
                CartridgeProfile::SuperNintendo,
                &files,
            )
        })
        .await?
    }
}

/// Check the currently selected RetroArch and Snes9x files.
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub async fn check_super_nintendo_retroarch(
    executable: PathBuf,
    core: PathBuf,
) -> Result<RetroArchSetup> {
    #[cfg(windows)]
    {
        retroarch::check_setup(executable, core, CartridgeProfile::SuperNintendo).await
    }
    #[cfg(target_os = "linux")]
    {
        tokio::task::spawn_blocking(move || {
            retroarch::check_linux_setup(&executable, &core, CartridgeProfile::SuperNintendo)
        })
        .await?
    }
}

/// Read the channel's saved RetroArch and mGBA paths.
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub async fn read_game_boy_advance_retroarch(channel: Channel) -> Result<Option<RetroArchFiles>> {
    tokio::task::spawn_blocking(move || {
        #[cfg(windows)]
        {
            device_preferences::read_retroarch(channel, CartridgeProfile::GameBoyAdvance)
        }
        #[cfg(target_os = "linux")]
        {
            device_preferences::read_linux_retroarch(channel, CartridgeProfile::GameBoyAdvance)
        }
    })
    .await?
}

/// Verify the RetroArch and mGBA pair, then remember it for this channel.
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub async fn save_game_boy_advance_retroarch(
    channel: Channel,
    files: RetroArchFiles,
) -> Result<RetroArchSetup> {
    #[cfg(windows)]
    {
        save_windows_retroarch(channel, files, CartridgeProfile::GameBoyAdvance).await
    }
    #[cfg(target_os = "linux")]
    {
        tokio::task::spawn_blocking(move || {
            device_preferences::save_linux_retroarch(
                channel,
                CartridgeProfile::GameBoyAdvance,
                &files,
            )
        })
        .await?
    }
}

/// Check the currently selected RetroArch and mGBA files.
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub async fn check_game_boy_advance_retroarch(
    executable: PathBuf,
    core: PathBuf,
) -> Result<RetroArchSetup> {
    #[cfg(windows)]
    {
        retroarch::check_setup(executable, core, CartridgeProfile::GameBoyAdvance).await
    }
    #[cfg(target_os = "linux")]
    {
        tokio::task::spawn_blocking(move || {
            retroarch::check_linux_setup(&executable, &core, CartridgeProfile::GameBoyAdvance)
        })
        .await?
    }
}

/// Read the channel's saved Linux PPSSPP AppImage path without creating configuration.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub async fn read_ppsspp_appimage(channel: Channel) -> Result<Option<String>> {
    tokio::task::spawn_blocking(move || device_preferences::read_ppsspp_appimage(channel)).await?
}

/// Check the pinned Linux release before replacing the channel's saved AppImage.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub async fn save_ppsspp_appimage(channel: Channel, appimage: PathBuf) -> Result<String> {
    tokio::task::spawn_blocking(move || device_preferences::save_ppsspp_appimage(channel, appimage))
        .await?
}

/// Compare the selected files with the qualified setup for this system.
/// This check only reads the two files.
pub async fn check_retroarch_setup(
    executable: PathBuf,
    core: PathBuf,
    system: RetroArchSystem,
) -> Result<RetroArchSetup> {
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        retroarch::check_setup(executable, core, CartridgeProfile::Standard(system)).await
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        tokio::task::spawn_blocking(move || {
            retroarch::check_linux_setup(&executable, &core, CartridgeProfile::Standard(system))
        })
        .await?
    }
    #[cfg(not(all(any(target_os = "linux", windows), target_arch = "x86_64")))]
    {
        let _ = (executable, core, system);
        Ok(RetroArchSetup::UnsupportedPlatform)
    }
}

/// Inspect explicitly selected files from a trusted RetroArch installation.
/// The version probe runs the executable. It reads declarations without loading the core.
pub async fn inspect_retroarch(
    executable: PathBuf,
    core: PathBuf,
    core_info: PathBuf,
) -> Result<RetroArchInstallation> {
    let (executable, core, core_info, declaration, info_sha256) =
        tokio::task::spawn_blocking(move || {
            let executable = SelectedFile::open(&executable, MAX_BINARY_BYTES)?;
            let core = SelectedFile::open(&core, MAX_BINARY_BYTES)?;
            let core_info = SelectedFile::open(&core_info, MAX_CORE_INFO_BYTES)?;
            check_selection(&executable.path, &core.path, &core_info.path)?;
            let mut bytes = Vec::new();
            (&core_info.file)
                .take(MAX_CORE_INFO_BYTES + 1)
                .read_to_end(&mut bytes)
                .map_err(|source| core_info.io_error(source))?;
            if bytes.len() as u64 != core_info.metadata.len() {
                return Err(changed());
            }
            let info_sha256 =
                fingerprint_reader(bytes.as_slice(), Some(bytes.len() as u64), || Ok(()))
                    .map_err(|error| core_info.io_error(io::Error::other(error)))?
                    .sha256;
            let declaration = parse_core_info(&bytes)?;
            executable.confirm()?;
            core_info.confirm()?;
            Ok::<_, Error>((executable, core, core_info, declaration, info_sha256))
        })
        .await??;

    let build = probe_version(&executable.path).await?;
    tokio::task::spawn_blocking(move || {
        let executable_sha256 = executable.fingerprint()?;
        let core_sha256 = core.fingerprint()?;
        executable.confirm()?;
        core.confirm()?;
        core_info.confirm()?;
        Ok(RetroArchInstallation {
            host_os: OS,
            host_architecture: ARCH,
            build,
            executable_sha256,
            core_sha256,
            core_info_sha256: info_sha256,
            core_declaration: declaration,
        })
    })
    .await?
}

struct SelectedFile {
    path: PathBuf,
    file: File,
    metadata: Metadata,
}

impl SelectedFile {
    fn open(path: &Path, max_bytes: u64) -> Result<Self> {
        let io_error = |source| Error::Io {
            path: path.to_owned(),
            source,
        };
        let path = fs::canonicalize(path).map_err(io_error)?;
        let file = open_no_follow(&path).map_err(io_error)?;
        let metadata = file.metadata().map_err(io_error)?;
        if !metadata.is_file() || metadata.len() == 0 || metadata.len() > max_bytes {
            return Err(invalid(
                "Choose nonempty installation files within the size limit",
            ));
        }
        Ok(Self {
            path,
            file,
            metadata,
        })
    }

    fn fingerprint(&self) -> Result<String> {
        let fingerprint = fingerprint_reader(&self.file, Some(self.metadata.len()), || Ok(()))
            .map_err(|error| self.io_error(io::Error::other(error)))?;
        Ok(fingerprint.sha256)
    }

    fn confirm(&self) -> Result<()> {
        verify_unchanged(|| open_no_follow(&self.path), &self.file, &self.metadata)
            .map_err(|_| changed())
    }

    fn io_error(&self, source: io::Error) -> Error {
        Error::Io {
            path: self.path.clone(),
            source,
        }
    }
}

fn check_selection(executable: &Path, core: &Path, core_info: &Path) -> Result<()> {
    let (basename, core_extension) = match OS {
        "windows" => ("retroarch.exe", "dll"),
        "linux" => ("retroarch", "so"),
        "macos" => ("RetroArch", "dylib"),
        _ => {
            return Err(invalid(
                "Inspect this installation on a desktop operating system",
            ));
        }
    };
    if !executable
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case(basename))
    {
        return Err(invalid("Select the RetroArch executable"));
    }
    if !core
        .extension()
        .is_some_and(|value| value.eq_ignore_ascii_case(core_extension))
        || !core_info
            .extension()
            .is_some_and(|value| value.eq_ignore_ascii_case("info"))
        || core.file_stem() != core_info.file_stem()
    {
        return Err(invalid(
            "Select a Libretro core and its matching .info file",
        ));
    }
    Ok(())
}

async fn probe_version(path: &Path) -> Result<RetroArchBuild> {
    let directory = path
        .parent()
        .ok_or_else(|| invalid("Select the RetroArch executable"))?;
    let mut command = Command::new(path);
    command
        .arg("--version")
        .current_dir(directory)
        .env_clear()
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    timeout(Duration::from_secs(5), async {
        let (mut child, stdout) = start_version_probe(command)
            .await
            .map_err(|_| invalid("Could not start the selected RetroArch executable"))?;
        let mut bytes = Vec::new();
        stdout
            .take(MAX_VERSION_BYTES + 1)
            .read_to_end(&mut bytes)
            .await
            .map_err(|_| version_error())?;
        if bytes.len() as u64 > MAX_VERSION_BYTES
            || !child.wait().await.map_err(|_| version_error())?.success()
        {
            return Err(version_error());
        }
        parse_version(&bytes)
    })
    .await
    .map_err(|_| invalid("RetroArch did not report its version within 5 seconds"))?
}

#[cfg(not(windows))]
async fn start_version_probe(mut command: Command) -> io::Result<(Child, impl AsyncRead + Unpin)> {
    let mut child = command.stdout(Stdio::piped()).spawn()?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| io::Error::other("Missing version output pipe"))?;
    Ok((child, stdout))
}

#[cfg(windows)]
async fn start_version_probe(mut command: Command) -> io::Result<(Child, impl AsyncRead + Unpin)> {
    let (server, writer) = emulator_capture_pipe().await?;
    let child = command.stdout(writer).spawn()?;
    Ok((child, server))
}

#[cfg(windows)]
async fn emulator_capture_pipe() -> io::Result<(impl AsyncRead + Unpin, fs::File)> {
    use tokio::net::windows::named_pipe::ServerOptions;

    // The Windows child pipe adapter reads on the blocking pool. Use an
    // overlapped receiver so dropping the probe still cancels an inherited pipe.
    let nonce = tempfile::Builder::new().rand_bytes(16).tempdir()?;
    let suffix = nonce
        .path()
        .file_name()
        .ok_or_else(|| io::Error::other("Missing pipe identifier"))?;
    let name = format!(
        r"\\.\pipe\rabbitden-emulator-{}-{}",
        std::process::id(),
        suffix.to_string_lossy()
    );
    let server = ServerOptions::new()
        .first_pipe_instance(true)
        .reject_remote_clients(true)
        .access_outbound(false)
        .create(&name)?;
    let writer = fs::OpenOptions::new().write(true).open(&name)?;
    server.connect().await?;
    Ok((server, writer))
}

/// Stage one selected native binary inside a caller-owned temporary directory.
#[cfg(any(windows, all(target_os = "linux", target_arch = "x86_64")))]
fn stage_emulator_binary(source: &Path, destination: &Path) -> Result<String> {
    let source = SelectedFile::open(source, MAX_BINARY_BYTES)?;
    let destination_error = |source| Error::Io {
        path: destination.to_owned(),
        source,
    };
    let mut output = fs::OpenOptions::new();
    output.write(true).create_new(true);
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        output.mode(0o700);
    }
    let output = output.open(destination).map_err(destination_error)?;
    let staged = crate::fingerprint::fingerprint_copy(
        &source.file,
        output,
        source.metadata.len(),
        || Ok(()),
    )
    .map_err(|error| destination_error(io::Error::other(error)))?;
    let check = SelectedFile::open(destination, MAX_BINARY_BYTES)?;
    if check.fingerprint()? != staged.sha256 {
        return Err(invalid("The staged emulator binary failed verification"));
    }
    check.confirm()?;
    source.confirm()?;
    Ok(staged.sha256)
}

fn parse_version(bytes: &[u8]) -> Result<RetroArchBuild> {
    let text = std::str::from_utf8(bytes).map_err(|_| version_error())?;
    let mut lines = text.lines();
    if lines.next() != Some("RetroArch - Frontend for libretro") {
        return Err(version_error());
    }
    let mut version_line = lines
        .next()
        .and_then(|line| line.strip_prefix("Version: "))
        .ok_or_else(version_error)?
        .split_ascii_whitespace();
    let version = version_line
        .next()
        .filter(|value| {
            value.len() <= 32
                && value
                    .split('.')
                    .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
        })
        .ok_or_else(version_error)?;
    let git_revision = (version_line.next() == Some("(Git"))
        .then(|| version_line.next().and_then(|part| part.strip_suffix(')')))
        .flatten()
        .filter(|value| {
            (7..=40).contains(&value.len()) && value.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
        .map(str::to_owned);
    let word_size = match lines
        .find_map(|line| line.strip_prefix("Compiler: "))
        .and_then(|line| line.split_ascii_whitespace().last())
    {
        Some("32-bit") => Some(32),
        Some("64-bit") => Some(64),
        _ => None,
    };
    Ok(RetroArchBuild {
        version: version.into(),
        git_revision,
        word_size,
    })
}

fn parse_core_info(bytes: &[u8]) -> Result<LibretroCoreDeclaration> {
    let text = std::str::from_utf8(bytes).map_err(|_| core_info_error())?;
    let core_name = core_info_value(text, "corename")?;
    let system_id = core_info_value(text, "systemid")?;
    let supported_extensions = core_info_value(text, "supported_extensions")?
        .split('|')
        .map(str::to_owned)
        .collect::<Vec<_>>();
    if supported_extensions
        .iter()
        .any(|value| value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_alphanumeric()))
    {
        return Err(core_info_error());
    }
    Ok(LibretroCoreDeclaration {
        core_name: core_name.into(),
        system_id: system_id.into(),
        supported_extensions,
    })
}

fn core_info_value<'a>(text: &'a str, field: &str) -> Result<&'a str> {
    let mut values = text.lines().filter_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == field).then_some(value.trim())
    });
    let value = values
        .next()
        .and_then(|value| value.strip_prefix('"')?.strip_suffix('"'))
        .filter(|value| {
            !value.is_empty() && value.len() <= 256 && !value.chars().any(char::is_control)
        })
        .ok_or_else(core_info_error)?;
    if values.next().is_some() {
        return Err(core_info_error());
    }
    Ok(value)
}

fn invalid(message: &'static str) -> Error {
    Error::InvalidEmulatorInstallation(message)
}

fn changed() -> Error {
    invalid("Installation files changed. Inspect the installation again")
}

fn version_error() -> Error {
    invalid("The selected executable did not report a recognized RetroArch version")
}

fn core_info_error() -> Error {
    invalid("The selected .info file did not contain readable Libretro core details")
}

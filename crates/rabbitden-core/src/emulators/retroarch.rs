//! Isolated execution of a verified cartridge in desktop RetroArch.

use super::retroarch_session::{
    RetroArchProbePatch, RetroArchSelection, RetroArchSession, RetroArchSessionReceipt,
    RetroArchSessionResult, RuntimeObservation,
};
use super::session_output::collect_exit;
#[cfg(all(windows, target_arch = "x86_64"))]
use super::{GAME_BOY_SYSTEM_ID, NES_FAMICOM_SYSTEM_ID};
use crate::{
    ActiveRetroArchPlay, Channel, Error, Library, RaHashStatus, RaPreparation, Result,
    RetroArchSystem,
};
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
use crate::{ActiveRetroArchRequest, RetroArchFiles, RetroArchPlayScope, RetroArchSetupSystem};
use std::{
    fs,
    future::ready,
    io,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::time::timeout;

#[cfg(target_os = "linux")]
use std::{os::unix::fs::PermissionsExt as _, process::Stdio};
#[cfg(target_os = "linux")]
use tokio::process::{Child, ChildStderr, Command};
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
mod checkpoint;
#[cfg(target_os = "linux")]
mod linux;
mod tracked;
use tracked::TrackedSignIn;
#[cfg(windows)]
mod windows;
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub(crate) use linux::battery_save::{
    known_checkpoint_context, known_game_boy_color_checkpoint_context,
    known_raw_checkpoint_context, known_save_context,
};
#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) use windows::checkpoint::{
    known_checkpoint_context, known_game_boy_color_checkpoint_context, known_raw_checkpoint_context,
};
#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) use windows::known_save_context;

#[cfg(target_os = "linux")]
const CORE_NAME: &str = "fceumm_libretro.so";
#[cfg(windows)]
const CORE_NAME: &str = "fceumm_libretro.dll";
#[cfg(target_os = "linux")]
const GAME_BOY_CORE: &str = "gambatte_libretro.so";
#[cfg(windows)]
const GAME_BOY_CORE: &str = "gambatte_libretro.dll";

const NES_CARTRIDGE: &str = "cartridge.nes";
const GAME_BOY_CARTRIDGE: &str = "cartridge.gb";
const CONFIG: &str = "retroarch.cfg";
const MAX_LOG_BYTES: usize = 128 * 1024;
const TIMEOUT: Duration = Duration::from_secs(15);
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
apply_cheats_after_load = "false"
cheevos_enable = "false"
"#;
const SRAM_SETTINGS: &str = r#"
sort_savefiles_enable = "false"
sort_savefiles_by_content_enable = "false"
savefiles_in_content_dir = "false"
save_file_compression = "false"
"#;
const CHECKPOINT_SETTINGS: &str = r#"
savestate_file_compression = "false"
sort_savestates_enable = "false"
sort_savestates_by_content_enable = "false"
savestates_in_content_dir = "false"
block_sram_overwrite = "false"
"#;

impl RetroArchSystem {
    fn as_cartridge(self) -> (u32, &'static str, &'static str) {
        let (file, core) = match self {
            Self::NesFamicom => (NES_CARTRIDGE, CORE_NAME),
            Self::GameBoy => (GAME_BOY_CARTRIDGE, GAME_BOY_CORE),
        };
        (self.system_id(), file, core)
    }
}

#[derive(Clone, Copy)]
pub(super) enum CartridgeProfile {
    Standard(RetroArchSystem),
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    SuperNintendo,
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    GameBoyAdvance,
}

impl CartridgeProfile {
    fn as_cartridge(self) -> (u32, &'static str, &'static str) {
        match self {
            Self::Standard(system) => system.as_cartridge(),
            #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
            Self::SuperNintendo => (
                crate::store::SNES_SYSTEM_ID,
                "cartridge.sfc",
                #[cfg(target_os = "linux")]
                linux::installation::SNES_CORE_NAME,
                #[cfg(windows)]
                windows::SNES_CORE_NAME,
            ),
            #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
            Self::GameBoyAdvance => (
                crate::store::GAME_BOY_ADVANCE_SYSTEM_ID,
                "cartridge.gba",
                #[cfg(target_os = "linux")]
                linux::installation::GBA_CORE_NAME,
                #[cfg(windows)]
                windows::GBA_CORE_NAME,
            ),
        }
    }
}

#[cfg(target_arch = "x86_64")]
async fn game_boy_save_size(cartridge: &Path) -> Result<u64> {
    use tokio::io::{AsyncReadExt, AsyncSeekExt};

    let check = async {
        let mut file = tokio::fs::File::open(cartridge).await?;
        let mut header = [0; 3];
        file.seek(io::SeekFrom::Start(0x147)).await?;
        file.read_exact(&mut header).await?;
        Ok::<_, io::Error>(header)
    };
    let header = check.await.map_err(|error| file_error(cartridge, error))?;
    // Keep each qualified battery-backed mapper and RAM size explicit.
    match header {
        [0x03, _, 0x02] => Ok(8192),
        [0x03, _, 0x03] => Ok(32768),
        #[cfg(any(windows, target_os = "linux"))]
        [0x1b, _, 0x04] => Ok(128 * 1024),
        _ => Err(Error::InvalidSaveSnapshot(if cfg!(windows) {
            "This Game Boy cartridge cannot keep a save in RAbbitDen. Clear Keep a new cartridge save to play temporarily."
        } else {
            "This Game Boy cartridge cannot keep a save in RAbbitDen. Use temporary play instead."
        })),
    }
}

#[cfg(target_arch = "x86_64")]
async fn check_cartridge_save_length(path: &Path, expected_bytes: u64) -> Result<()> {
    let metadata = tokio::fs::symlink_metadata(path)
        .await
        .map_err(|error| file_error(path, error))?;
    if !metadata.is_file() || metadata.len() != expected_bytes {
        return Err(Error::InvalidSaveSnapshot(
            "The save size does not match this cartridge",
        ));
    }
    Ok(())
}

#[cfg(target_arch = "x86_64")]
fn build_save_context(
    copy: &crate::RaPreparedCopy,
    fingerprints: &super::retroarch_session::RetroArchBinaryFingerprints,
    version: &str,
    input_snapshot_id: Option<&str>,
    format: &str,
    owner_game_id: Option<u32>,
) -> crate::RetroArchSaveContext {
    crate::RetroArchSaveContext {
        system_id: copy.system_id,
        page_game_id: copy.listing.page_game_id,
        owner_game_id,
        ra_hash: copy.ra_hash.clone(),
        listing_capture_sha256: copy.listing.capture_sha256.clone(),
        content_sha256: copy.output_sha256.clone(),
        retroarch_version: version.into(),
        executable_sha256: fingerprints.executable_sha256.clone(),
        core_sha256: fingerprints.core_sha256.clone(),
        format: format.into(),
        account_observed: None,
        mode_observed: None,
        input_snapshot_id: input_snapshot_id.map(str::to_owned),
        handoff: None,
    }
}

/// Prepare and check the exact receiving cartridge with the existing launch reader.
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub(crate) async fn verify_cartridge_handoff_target(
    library: &Library,
    channel: Channel,
    scope: &RetroArchPlayScope,
    context: &crate::RetroArchSaveContext,
    save_size: u64,
) -> Result<crate::RaPreparedCopy> {
    let system = match context.system_id {
        crate::store::GAME_BOY_COLOR_SYSTEM_ID => RetroArchSystem::GameBoy,
        id => RetroArchSystem::from_system_id(i64::from(id)).map_err(|_| {
            Error::InvalidSaveSnapshot("This cartridge system cannot receive a managed save")
        })?,
    };
    if !known_save_context(context, scope.page_game_id, &context.ra_hash) {
        return Err(Error::InvalidSaveSnapshot(
            "This save requires a different game or RetroArch build and core",
        ));
    }
    let (copy, workspace, cartridge_path) =
        prepare_handoff_target(library, channel, scope, context, system).await?;
    // Retain the prepared file until the cartridge save size has been checked.
    let _workspace = workspace;
    let expected = match system {
        RetroArchSystem::GameBoy => Some(game_boy_save_size(&cartridge_path).await?),
        #[cfg(target_os = "linux")]
        RetroArchSystem::NesFamicom => {
            Some(linux::battery_save::nes_save_size(&cartridge_path).await?)
        }
        #[cfg(windows)]
        RetroArchSystem::NesFamicom => None,
    };
    if expected.is_some_and(|expected| expected != save_size) {
        return Err(Error::InvalidSaveSnapshot(
            "The save size does not match this cartridge",
        ));
    }
    Ok(copy)
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub(crate) async fn verify_checkpoint_handoff_target(
    library: &Library,
    channel: Channel,
    scope: &RetroArchPlayScope,
    context: &crate::RetroArchSaveContext,
) -> Result<crate::RaPreparedCopy> {
    let system = RetroArchSystem::NesFamicom;
    if !known_checkpoint_context(context, scope.page_game_id, &context.ra_hash, system) {
        return Err(Error::InvalidSaveSnapshot(
            "This checkpoint requires the matching NES RetroArch build and FCEUmm core",
        ));
    }
    let (copy, _, _) = prepare_handoff_target(library, channel, scope, context, system).await?;
    Ok(copy)
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
async fn prepare_handoff_target(
    library: &Library,
    channel: Channel,
    scope: &RetroArchPlayScope,
    context: &crate::RetroArchSaveContext,
    system: RetroArchSystem,
) -> Result<(crate::RaPreparedCopy, RetroArchWorkspace, PathBuf)> {
    let system_setup = RetroArchSetupSystem::from(system);
    let setup = super::retroarch_setup::read_retroarch_setup(channel, system_setup)
        .await?
        .ok_or(Error::InvalidEmulatorInstallation(
            "Choose a saved RetroArch setup before receiving a save or checkpoint",
        ))?;
    let check = super::retroarch_setup::check_retroarch_setup(
        setup.executable.into(),
        setup.core.into(),
        system_setup,
    )
    .await?;
    if !matches!(check.result, super::RetroArchSetup::Qualified { retroarch_version }
        if retroarch_version == context.retroarch_version)
    {
        return Err(Error::InvalidEmulatorInstallation(
            "The saved RetroArch files no longer match the save or checkpoint",
        ));
    }
    let workspace = temporary_session(library, Some(channel))?;
    let raw_color = context.system_id == crate::store::GAME_BOY_COLOR_SYSTEM_ID;
    let cartridge_path = workspace.path().join(if raw_color {
        "cartridge.gbc"
    } else {
        CartridgeProfile::Standard(system).as_cartridge().1
    });
    let preparation = if raw_color {
        library
            .prepare_raw_retroarch_play(
                &scope.copy_id,
                context.system_id,
                scope.page_game_id,
                None,
                &cartridge_path,
            )
            .await?
    } else {
        library
            .prepare_ra_copy(
                &scope.copy_id,
                context.system_id,
                scope.page_game_id,
                &cartridge_path,
            )
            .await?
    };
    let RaPreparation::Prepared { copy } = preparation else {
        return Err(Error::LibraryChanged);
    };
    if copy.source_sha256 != scope.source_sha256
        || copy.output_sha256 != context.content_sha256
        || copy.ra_hash != context.ra_hash
    {
        return Err(Error::LibraryChanged);
    }
    Ok((*copy, workspace, cartridge_path))
}

pub struct RetroArchProbe<'a> {
    pub system: RetroArchSystem,
    pub patch: Option<RetroArchProbePatch<'a>>,
}

pub(super) struct ManagedRetroArchPlay<'a> {
    pub active: &'a ActiveRetroArchPlay,
    pub expected_owner_game_id: Option<u32>,
    pub require_unowned: bool,
    pub reviewed_snapshot_sha256: Option<&'a str>,
}

/// Assemble a session configuration. A tracked session replaces
/// `cheevos_enable = "false"` instead of adding a second value for the key.
fn session_config(
    session: RetroArchSession,
    extra: &[&str],
    tracked: Option<&TrackedSignIn<'_>>,
) -> Result<zeroize::Zeroizing<String>> {
    let (isolation, tracked_settings) = match tracked {
        Some(sign_in) => (
            ISOLATION_SETTINGS.replace("cheevos_enable = \"false\"\n", ""),
            Some(tracked::tracked_settings(sign_in)?),
        ),
        None => (ISOLATION_SETTINGS.to_owned(), None),
    };
    let mut parts = vec![session.settings(), isolation.as_str()];
    parts.extend_from_slice(extra);
    if let Some(settings) = &tracked_settings {
        parts.push(settings);
    }
    Ok(zeroize::Zeroizing::new(parts.concat()))
}

impl RetroArchSession {
    fn settings(self) -> &'static str {
        match self {
            Self::HeadlessProbe => HEADLESS_SETTINGS,
            #[cfg(target_os = "linux")]
            Self::TemporaryPlay
            | Self::RecordLocalSave
            | Self::RecordCheckpoint
            | Self::TrackedCasual => linux::WINDOWED_SETTINGS,
            #[cfg(windows)]
            Self::TemporaryPlay | Self::RecordLocalSave | Self::TrackedCasual => WINDOWED_SETTINGS,
            #[cfg(windows)]
            Self::RecordCheckpoint => WINDOWED_SETTINGS,
        }
    }
}

/// Run a listed Game Boy cartridge in a native window with tracking disabled.
#[cfg(any(target_os = "linux", all(windows, target_arch = "x86_64")))]
pub async fn play_retroarch_game_boy(
    library: &Library,
    channel: Option<Channel>,
    selection: RetroArchSelection<'_>,
    patch: Option<RetroArchProbePatch<'_>>,
    session: RetroArchSession,
    cancelled: impl Future<Output = ()>,
) -> Result<RetroArchSessionResult> {
    if matches!(session, RetroArchSession::HeadlessProbe) {
        return Err(Error::InvalidEmulatorInstallation(
            "Choose windowed RetroArch play",
        ));
    }
    run_retroarch_session_tracked(
        library,
        channel,
        selection,
        session,
        cancelled,
        None,
        Some(RetroArchProbe {
            system: RetroArchSystem::GameBoy,
            patch,
        }),
    )
    .await
}

/// Play a listed Game Boy cartridge in Casual with the stored tracked
/// sign-in (ADR 0007). RetroArch's own client signs in and submits; RAbbitDen
/// sends no RetroAchievements request during the session.
#[cfg(all(windows, target_arch = "x86_64", feature = "ra-web-api"))]
pub async fn play_retroarch_game_boy_tracked(
    library: &Library,
    channel: Option<Channel>,
    selection: RetroArchSelection<'_>,
    cancelled: impl Future<Output = ()>,
) -> Result<RetroArchSessionResult> {
    let location = channel.map_or_else(
        || crate::LibraryLocation::Explicit(library.database_path().to_owned()),
        crate::LibraryLocation::Channel,
    );
    let store = crate::ra_credentials::RaCredentialStore::for_workspace(&location)?;
    let sign_in = store.load_tracked_retroarch().await?;
    let selected = library.selected_ra_account().await?;
    if selected.is_none_or(|profile| profile.account_ulid != sign_in.account_ulid) {
        return Err(Error::InvalidRaAccountIdentifier(
            "The tracked sign-in belongs to another account. Select that account or set up tracked play again",
        ));
    }
    let mut result = run_retroarch_content(
        library,
        channel,
        selection,
        RetroArchSession::TrackedCasual,
        cancelled,
        None,
        RetroArchContent::Tracked(TrackedSignIn {
            user: &sign_in.user,
            token: &sign_in.token,
        }),
    )
    .await?;
    if let RetroArchSessionResult::ProcessExited { receipt, .. } = &mut result
        && receipt
            .observation
            .tracking
            .as_ref()
            .is_some_and(|tracking| tracking.set_up_again)
    {
        // Delete only the pair this session used: a setup during the session
        // may already have stored a new one. A failure here leaves the pair
        // stored, and the next session reports the same evidence again.
        receipt.tracked_sign_in_removed = store
            .remove_tracked_retroarch_if_unchanged(&sign_in)
            .await
            .unwrap_or(false);
    }
    drop(sign_in);
    Ok(result)
}

/// Play a verified raw Game Boy Color cartridge in a private x64 session.
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub async fn play_retroarch_game_boy_color(
    library: &Library,
    channel: Option<Channel>,
    selection: RetroArchSelection<'_>,
    session: RetroArchSession,
    cancelled: impl Future<Output = ()>,
) -> Result<RetroArchSessionResult> {
    run_game_boy_color_session(library, channel, selection, session, cancelled, None, None).await
}

/// Play a verified raw Super Nintendo cartridge in a private x64 session.
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub async fn play_retroarch_super_nintendo(
    library: &Library,
    channel: Option<Channel>,
    selection: RetroArchSelection<'_>,
    cancelled: impl Future<Output = ()>,
) -> Result<RetroArchSessionResult> {
    run_retroarch_content(
        library,
        channel,
        selection,
        RetroArchSession::TemporaryPlay,
        cancelled,
        None,
        RetroArchContent::Raw(RawCartridge::SuperNintendo, None),
    )
    .await
}

/// Play a verified raw Game Boy Advance cartridge in a private x64 session.
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub async fn play_retroarch_game_boy_advance(
    library: &Library,
    channel: Option<Channel>,
    selection: RetroArchSelection<'_>,
    cancelled: impl Future<Output = ()>,
) -> Result<RetroArchSessionResult> {
    run_retroarch_content(
        library,
        channel,
        selection,
        RetroArchSession::TemporaryPlay,
        cancelled,
        None,
        RetroArchContent::Raw(RawCartridge::GameBoyAdvance, None),
    )
    .await
}

/// Keep a checkpoint from a verified raw Super Nintendo cartridge on Linux or Windows x64.
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub async fn checkpoint_retroarch_super_nintendo(
    library: &Library,
    channel: Option<Channel>,
    selection: RetroArchSelection<'_>,
    cancelled: impl Future<Output = ()>,
) -> Result<RetroArchSessionResult> {
    run_retroarch_content(
        library,
        channel,
        selection,
        RetroArchSession::RecordCheckpoint,
        cancelled,
        None,
        RetroArchContent::Raw(RawCartridge::SuperNintendo, None),
    )
    .await
}

/// Keep a checkpoint from a verified raw Game Boy Advance cartridge on Linux or Windows x64.
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub async fn checkpoint_retroarch_game_boy_advance(
    library: &Library,
    channel: Option<Channel>,
    selection: RetroArchSelection<'_>,
    cancelled: impl Future<Output = ()>,
) -> Result<RetroArchSessionResult> {
    run_retroarch_content(
        library,
        channel,
        selection,
        RetroArchSession::RecordCheckpoint,
        cancelled,
        None,
        RetroArchContent::Raw(RawCartridge::GameBoyAdvance, None),
    )
    .await
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub(super) async fn run_game_boy_color_session(
    library: &Library,
    channel: Option<Channel>,
    selection: RetroArchSelection<'_>,
    session: RetroArchSession,
    cancelled: impl Future<Output = ()>,
    managed: Option<ManagedRetroArchPlay<'_>>,
    listing_capture_sha256: Option<&str>,
) -> Result<RetroArchSessionResult> {
    if !matches!(
        session,
        RetroArchSession::TemporaryPlay
            | RetroArchSession::RecordLocalSave
            | RetroArchSession::RecordCheckpoint
    ) {
        return Err(Error::InvalidEmulatorInstallation(
            "This Game Boy Color setup does not support the requested session",
        ));
    }
    run_retroarch_content(
        library,
        channel,
        selection,
        session,
        cancelled,
        managed,
        RetroArchContent::GameBoyColor(listing_capture_sha256),
    )
    .await
}

pub async fn run_retroarch_session(
    library: &Library,
    channel: Option<Channel>,
    selection: RetroArchSelection<'_>,
    session: RetroArchSession,
    cancelled: impl Future<Output = ()>,
) -> Result<RetroArchSessionResult> {
    run_retroarch_session_tracked(library, channel, selection, session, cancelled, None, None).await
}

/// Probe an isolated session after preparing the selected cartridge.
pub async fn run_retroarch_probe(
    library: &Library,
    channel: Option<Channel>,
    selection: RetroArchSelection<'_>,
    probe: RetroArchProbe<'_>,
    cancelled: impl Future<Output = ()>,
) -> Result<RetroArchSessionResult> {
    run_retroarch_session_tracked(
        library,
        channel,
        selection,
        RetroArchSession::HeadlessProbe,
        cancelled,
        None,
        Some(probe),
    )
    .await
}

pub(super) async fn run_retroarch_session_tracked(
    library: &Library,
    channel: Option<Channel>,
    selection: RetroArchSelection<'_>,
    session: RetroArchSession,
    cancelled: impl Future<Output = ()>,
    managed: Option<ManagedRetroArchPlay<'_>>,
    probe: Option<RetroArchProbe<'_>>,
) -> Result<RetroArchSessionResult> {
    // The staged launch future holds several workspace reads. Keep it off
    // the Windows RADen caller's stack when those reads are polled.
    Box::pin(run_retroarch_content(
        library,
        channel,
        selection,
        session,
        cancelled,
        managed,
        RetroArchContent::Standard(probe),
    ))
    .await
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
#[derive(Clone, Copy)]
pub enum RawCartridge {
    SuperNintendo,
    GameBoyAdvance,
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
impl RawCartridge {
    pub(super) fn profile(self) -> CartridgeProfile {
        match self {
            Self::SuperNintendo => CartridgeProfile::SuperNintendo,
            Self::GameBoyAdvance => CartridgeProfile::GameBoyAdvance,
        }
    }

    pub(super) fn system_id(self) -> u32 {
        self.profile().as_cartridge().0
    }
}

pub(super) enum RetroArchContent<'a> {
    Standard(Option<RetroArchProbe<'a>>),
    /// An unpatched Game Boy cartridge in a tracked Casual session.
    #[cfg_attr(
        not(all(windows, target_arch = "x86_64", feature = "ra-web-api")),
        allow(
            dead_code,
            reason = "Only the Windows x64 tracked entry point constructs it; the runner handles it everywhere"
        )
    )]
    Tracked(TrackedSignIn<'a>),
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    GameBoyColor(Option<&'a str>),
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    Raw(RawCartridge, Option<&'a str>),
}

/// Windows raw cartridges support temporary play and checkpoints. Their
/// pinned cores declare deterministic save states; cartridge saves are not
/// qualified on Windows.
#[cfg(all(windows, target_arch = "x86_64"))]
fn windows_raw_session_supported(session: RetroArchSession) -> bool {
    matches!(
        session,
        RetroArchSession::TemporaryPlay | RetroArchSession::RecordCheckpoint
    )
}

pub(super) async fn run_retroarch_content(
    library: &Library,
    channel: Option<Channel>,
    selection: RetroArchSelection<'_>,
    session: RetroArchSession,
    cancelled: impl Future<Output = ()>,
    managed: Option<ManagedRetroArchPlay<'_>>,
    content: RetroArchContent<'_>,
) -> Result<RetroArchSessionResult> {
    // ADR 0007: only the qualified Windows x64 Game Boy pair runs a tracked
    // Casual session, from an unpatched copy with no save or checkpoint.
    let tracked = match &content {
        RetroArchContent::Tracked(sign_in) => Some(*sign_in),
        _ => None,
    };
    let tracked_session = matches!(session, RetroArchSession::TrackedCasual);
    if tracked_session != tracked.is_some()
        || tracked_session
            && (!cfg!(all(windows, target_arch = "x86_64"))
                || selection.input_snapshot_id.is_some()
                || managed.is_some())
    {
        return Err(Error::InvalidEmulatorInstallation(
            "Tracked play requires the verified Windows x64 RetroArch and Gambatte setup with an unpatched Game Boy copy",
        ));
    }
    let (active, expected_owner_game_id, require_unowned, reviewed_snapshot_sha256) = managed
        .map_or((None, None, false, None), |play| {
            (
                Some(play.active),
                play.expected_owner_game_id,
                play.require_unowned,
                play.reviewed_snapshot_sha256,
            )
        });
    #[cfg(not(all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    let _ = active;
    if require_unowned && expected_owner_game_id.is_some() {
        return Err(Error::LibraryChanged);
    }
    if matches!(session, RetroArchSession::RecordCheckpoint)
        && !cfg!(all(
            any(windows, target_os = "linux"),
            target_arch = "x86_64"
        ))
    {
        return Err(Error::InvalidEmulatorInstallation(
            "Keeping a RetroArch checkpoint requires a verified x64 setup",
        ));
    }
    if matches!(session, RetroArchSession::RecordLocalSave)
        && !cfg!(all(
            any(windows, target_os = "linux"),
            target_arch = "x86_64"
        ))
    {
        return Err(Error::InvalidEmulatorInstallation(
            "Keeping a RetroArch save requires a verified x64 setup",
        ));
    }
    let RetroArchSelection {
        copy_id,
        expected_source_sha256,
        page_game_id,
        executable,
        core,
        input_snapshot_id,
    } = selection;
    if reviewed_snapshot_sha256.is_some()
        && (input_snapshot_id.is_none_or(str::is_empty)
            || !matches!(
                session,
                RetroArchSession::RecordLocalSave | RetroArchSession::RecordCheckpoint
            ))
    {
        return Err(Error::InvalidSaveSnapshot(
            "Choose a save or checkpoint before starting RetroArch",
        ));
    }
    if input_snapshot_id.is_some()
        && !matches!(
            session,
            RetroArchSession::RecordLocalSave | RetroArchSession::RecordCheckpoint
        )
    {
        return Err(Error::InvalidSaveSnapshot(
            "Select a snapshot only when keeping a RetroArch save or checkpoint",
        ));
    }
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    let (game_boy_color, raw_listing_capture) = match &content {
        RetroArchContent::GameBoyColor(capture) => (true, *capture),
        RetroArchContent::Standard(_) | RetroArchContent::Tracked(_) => (false, None),
        RetroArchContent::Raw(_, capture) => (false, *capture),
    };
    #[cfg(all(windows, not(target_arch = "x86_64")))]
    let raw_cartridge = false;
    let (profile, patch) = match content {
        RetroArchContent::Standard(Some(probe)) => {
            (CartridgeProfile::Standard(probe.system), probe.patch)
        }
        RetroArchContent::Standard(None) => (
            CartridgeProfile::Standard(RetroArchSystem::NesFamicom),
            None,
        ),
        RetroArchContent::Tracked(_) => {
            (CartridgeProfile::Standard(RetroArchSystem::GameBoy), None)
        }
        #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
        RetroArchContent::GameBoyColor(_) => {
            (CartridgeProfile::Standard(RetroArchSystem::GameBoy), None)
        }
        #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
        RetroArchContent::Raw(cartridge, _) => (cartridge.profile(), None),
    };
    let game_boy = matches!(
        profile,
        CartridgeProfile::Standard(RetroArchSystem::GameBoy)
    );
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    let raw_profile = !matches!(profile, CartridgeProfile::Standard(_));
    #[cfg(all(target_os = "linux", not(target_arch = "x86_64")))]
    let raw_profile = false;
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    let raw_cartridge = game_boy_color || raw_profile;
    #[cfg(target_os = "linux")]
    let linux_pinned_play = raw_profile
        || (cfg!(target_arch = "x86_64")
            && matches!(
                profile,
                CartridgeProfile::Standard(RetroArchSystem::NesFamicom)
            )
            && !matches!(session, RetroArchSession::HeadlessProbe));
    #[cfg(target_os = "linux")]
    if !matches!(session, RetroArchSession::HeadlessProbe) && !game_boy && !linux_pinned_play {
        return Err(Error::InvalidEmulatorInstallation(
            "This Linux emulator setup does not support the requested play mode",
        ));
    }
    if patch.is_some()
        && matches!(
            session,
            RetroArchSession::RecordLocalSave | RetroArchSession::RecordCheckpoint
        )
    {
        return Err(Error::InvalidSaveSnapshot(
            "Prepare and scan the patched cartridge before keeping a save or checkpoint",
        ));
    }
    #[cfg(all(windows, target_arch = "x86_64"))]
    if raw_profile && !windows_raw_session_supported(session) {
        return Err(Error::InvalidEmulatorInstallation(
            "This Windows emulator setup does not support the requested play mode",
        ));
    }
    #[cfg(windows)]
    if game_boy
        && (!cfg!(target_arch = "x86_64")
            || !matches!(
                session,
                RetroArchSession::TemporaryPlay
                    | RetroArchSession::RecordLocalSave
                    | RetroArchSession::RecordCheckpoint
                    | RetroArchSession::TrackedCasual
            ))
    {
        return Err(Error::InvalidEmulatorInstallation(
            "Choose temporary play, cartridge saves or checkpoints with the verified Windows x64 Gambatte core",
        ));
    }
    let (system_id, cartridge_name, expected_core) = profile.as_cartridge();
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    let cartridge_name = if game_boy_color {
        "cartridge.gbc"
    } else {
        cartridge_name
    };
    check_core_name(core, expected_core)?;
    let executable = canonical_file(executable)?;
    let core = canonical_file(core)?;
    #[cfg(target_os = "linux")]
    let display = (!matches!(session, RetroArchSession::HeadlessProbe))
        .then(linux::Display::read)
        .transpose()?;
    tokio::pin!(cancelled);
    let workspace = temporary_session(library, channel)?;
    // ADR 0007: an abandoned tracked stage holds the token, so it must be
    // reclaimable after a crash or kill.
    #[cfg(windows)]
    if tracked_session && !workspace.has_recovery_lease() {
        return Err(Error::InvalidEmulatorInstallation(
            "Tracked play needs a session folder that Windows can recover after a crash. Keep RAbbitDen's local cache folder in %LOCALAPPDATA% on a drive that reports file IDs, such as NTFS",
        ));
    }
    let directory =
        fs::canonicalize(workspace.path()).map_err(|error| file_error(workspace.path(), error))?;
    let save_checkpoint = matches!(session, RetroArchSession::RecordCheckpoint);
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    let check_launch_source =
        patch.is_none() && !matches!(session, RetroArchSession::HeadlessProbe);
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    let stage_linux_installation = matches!(
        session,
        RetroArchSession::RecordLocalSave | RetroArchSession::RecordCheckpoint
    ) || (active.is_some()
        && matches!(session, RetroArchSession::TemporaryPlay))
        || linux_pinned_play
        || raw_cartridge;
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    let linux_preparation_order = if stage_linux_installation || check_launch_source {
        Some(library.reserve_retroarch_play_order().await?)
    } else {
        None
    };
    // Reservation precedes every workspace-dependent preparation read. A
    // replacement can then fence this launch regardless of when it finishes.
    #[cfg(windows)]
    let checkpoint_order = if save_checkpoint {
        Some(library.reserve_retroarch_play_order().await?)
    } else {
        None
    };
    // Bind a recordable preparation to this workspace before reading the copy.
    // Ordinary play still reserves its ordering just before starting the emulator.
    #[cfg(windows)]
    let preparation_order = if !save_checkpoint
        && !matches!(session, RetroArchSession::HeadlessProbe)
        && patch.is_none()
    {
        Some(library.reserve_retroarch_play_order().await)
    } else {
        None
    };
    // The core owns the publication task. Let it settle before removing the workspace.
    let cartridge = directory.join(cartridge_name);
    let preparation = match patch {
        #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
        None if raw_cartridge => {
            library
                .prepare_raw_retroarch_play(
                    copy_id,
                    if game_boy_color {
                        crate::store::GAME_BOY_COLOR_SYSTEM_ID
                    } else {
                        system_id
                    },
                    page_game_id,
                    raw_listing_capture,
                    &cartridge,
                )
                .await
        }
        None => {
            library
                .prepare_ra_copy(copy_id, system_id, page_game_id, &cartridge)
                .await
        }
        Some(RetroArchProbePatch::Local(patch)) => {
            library
                .prepare_ra_copy_with_bps(copy_id, system_id, page_game_id, &cartridge, patch)
                .await
        }
        Some(RetroArchProbePatch::LocalIps {
            path,
            source_sha256,
        }) => {
            library
                .prepare_ra_copy_with_ips(
                    copy_id,
                    system_id,
                    page_game_id,
                    &cartridge,
                    path,
                    source_sha256,
                )
                .await
        }
        #[cfg(feature = "ra-web-api")]
        Some(RetroArchProbePatch::Catalog { target_ra_hash }) => {
            library
                .prepare_ra_copy_with_catalog_patch(
                    copy_id,
                    system_id,
                    page_game_id,
                    &cartridge,
                    target_ra_hash,
                )
                .await
        }
    };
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
    if expected_source_sha256.is_some_and(|expected| expected != copy.source_sha256) {
        return Ok(RetroArchSessionResult::PreparationRefused {
            preparation: Box::new(RaPreparation::CopyRejected {
                reason: RaHashStatus::CopyChanged,
            }),
        });
    }
    if expected_owner_game_id.is_some() && game_boy && copy.source_sha256 != copy.output_sha256 {
        return Ok(RetroArchSessionResult::PreparationRefused {
            preparation: Box::new(RaPreparation::CopyRejected {
                reason: RaHashStatus::UnsupportedFormat,
            }),
        });
    }
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    let scope = crate::RetroArchPlayScope {
        copy_id: copy.copy_id.clone(),
        source_sha256: copy.source_sha256.clone(),
        page_game_id: copy.listing.page_game_id,
    };
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    let launch_owner = if expected_owner_game_id.is_none()
        && !require_unowned
        && !matches!(session, RetroArchSession::HeadlessProbe)
    {
        library
            .current_retroarch_owner(&scope, &copy.ra_hash, copy.system_id)
            .await?
    } else {
        expected_owner_game_id
    };
    #[cfg(all(windows, not(target_arch = "x86_64")))]
    let launch_owner = None;
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    let checkpoint_owner = launch_owner.filter(|_| save_checkpoint);
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    let expected_owner = if require_unowned {
        Some((
            copy.system_id,
            crate::store::LaunchOwner::Unowned {
                raw_input: raw_cartridge,
            },
        ))
    } else {
        (save_checkpoint || launch_owner.is_some()).then_some((
            copy.system_id,
            crate::store::LaunchOwner::Current(launch_owner),
        ))
    };
    let config = directory.join(CONFIG);
    #[cfg(windows)]
    if !matches!(session, RetroArchSession::HeadlessProbe) {
        // Win32 drag-and-drop selects from this directory. The single core
        // supplied by -L is staged beside the executable, outside the list.
        let cores = directory.join("cores");
        fs::create_dir(&cores).map_err(|error| file_error(&cores, error))?;
    }
    let supplemental = match session {
        RetroArchSession::RecordLocalSave => SRAM_SETTINGS,
        RetroArchSession::RecordCheckpoint => CHECKPOINT_SETTINGS,
        _ => "",
    };
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    let core_metadata = if save_checkpoint {
        linux::installation::stage_raw_checkpoint_info(&directory, profile)?
    } else {
        ""
    };
    #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
    let core_metadata = "";
    let load_checkpoint = save_checkpoint && input_snapshot_id.is_some();
    let checkpoint_settings = format!(
        "\nsavestate_auto_load = \"{load_checkpoint}\"\nsavestate_auto_save = \"{save_checkpoint}\"\n"
    );
    // A tracked session's token is written only after the staged build is
    // verified; until then its configuration keeps tracking disabled.
    let config_parts = [supplemental, core_metadata, &checkpoint_settings];
    fs::write(
        &config,
        session_config(session, &config_parts, None)?.as_bytes(),
    )
    .map_err(|error| file_error(&config, error))?;

    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    let active_file_name;
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    let mut launch_source = None;
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    let linux_play = if let Some(preparation_order) = linux_preparation_order {
        let save_file = match session {
            RetroArchSession::RecordCheckpoint => Some((
                super::retroarch_session::CHECKPOINT_FORMAT,
                checkpoint::FILE_NAME,
                None,
            )),
            RetroArchSession::RecordLocalSave => Some((
                "srm",
                linux::battery_save::FILE_NAME,
                Some(match profile {
                    CartridgeProfile::Standard(RetroArchSystem::GameBoy) => {
                        game_boy_save_size(&cartridge).await?
                    }
                    CartridgeProfile::Standard(RetroArchSystem::NesFamicom) => {
                        linux::battery_save::nes_save_size(&cartridge).await?
                    }
                    CartridgeProfile::SuperNintendo => {
                        return Err(Error::InvalidEmulatorInstallation(
                            "This Super Nintendo setup supports temporary play and checkpoints, not cartridge saves",
                        ));
                    }
                    CartridgeProfile::GameBoyAdvance => {
                        return Err(Error::InvalidEmulatorInstallation(
                            "This Game Boy Advance setup supports temporary play and checkpoints, not cartridge saves",
                        ));
                    }
                }),
            )),
            _ => None,
        };
        let staged = if stage_linux_installation {
            Some(linux::installation::stage(&directory, &executable, &core, profile).await?)
        } else {
            None
        };
        let mut staged_launch_snapshot = None;
        let save = if let Some((format, file_name, expected_bytes)) = save_file {
            let context = build_save_context(
                &copy,
                &linux::installation::fingerprints(profile),
                linux::installation::VERSION,
                input_snapshot_id,
                format,
                checkpoint_owner,
            );
            let path = directory.join(file_name);
            if let Some(id) = input_snapshot_id {
                let staged_save = library
                    .stage_retroarch_snapshot(
                        id,
                        &copy.copy_id,
                        &copy.source_sha256,
                        &context,
                        &path,
                        launch_owner,
                    )
                    .await?;
                if reviewed_snapshot_sha256.is_some() || save_checkpoint && active.is_some() {
                    staged_launch_snapshot = Some(staged_save);
                }
                if let Some(expected_bytes) = expected_bytes {
                    check_cartridge_save_length(&path, expected_bytes).await?;
                }
            }
            Some((context, path, expected_bytes))
        } else {
            None
        };
        let order = library
            .reserve_retroarch_play_order_if_current(Some(preparation_order))
            .await?
            .ok_or(Error::InvalidSaveSnapshot(
                "The workspace changed while preparing the RetroArch launch",
            ))?;
        let mut guard = library
            .guard_retroarch_launch(
                order,
                &scope,
                &copy.ra_hash,
                staged_launch_snapshot.as_ref().map(|snapshot| {
                    (
                        crate::store::LaunchSnapshot::from_staged(
                            snapshot,
                            reviewed_snapshot_sha256,
                        ),
                        copy.system_id,
                    )
                }),
                expected_owner,
            )
            .await?;
        if check_launch_source {
            launch_source = Some(
                Library::observe_current_retroarch_play(&mut guard, &copy, raw_cartridge).await?,
            );
        }
        Some((staged, save, scope, order, guard))
    } else {
        None
    };
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    let (launch_executable, launch_core) = linux_play
        .as_ref()
        .and_then(|(staged, _, _, _, _)| staged.as_ref())
        .map_or((Path::new(&executable), Path::new(&core)), |staged| {
            (staged.executable.as_path(), staged.core.as_path())
        });
    #[cfg(all(target_os = "linux", not(target_arch = "x86_64")))]
    let (launch_executable, launch_core) = (Path::new(&executable), Path::new(&core));
    #[cfg(target_os = "linux")]
    tokio::select! {
        biased;
        () = &mut cancelled => return Ok(RetroArchSessionResult::Interrupted),
        () = ready(()) => {},
    };
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    let started_at = jiff::Timestamp::now();
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        active_file_name = match &launch_source {
            Some(source) => {
                source.recheck_for_launch()?;
                source.file_name().map(str::to_owned)
            }
            None => None,
        };
    }
    #[cfg(target_os = "linux")]
    let (mut child, stderr) = start_linux_session(
        &directory,
        launch_executable,
        launch_core,
        session,
        cartridge_name,
        display.as_ref(),
        input_snapshot_id.is_some(),
    )
    .map_err(|error| file_error(Path::new(&executable), error))?;
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    let linux_play = linux_play.and_then(|(staged, save, scope, order, guard)| {
        drop(launch_source);
        drop(guard);
        staged.map(|_| (save, scope, order))
    });
    #[cfg(all(windows, target_arch = "x86_64"))]
    let mut save_context = None;
    #[cfg(windows)]
    let (mut child, stderr, staged_installation, started_at, play_order) = {
        let (dll_search, staged) =
            windows::prepare_installation(&directory, &executable, &core, profile).await?;
        tokio::select! {
            biased;
            () = &mut cancelled => return Ok(RetroArchSessionResult::Interrupted),
            () = ready(()) => {},
        }
        if !matches!(session, RetroArchSession::HeadlessProbe) {
            staged.require_windowed_play_profile(profile)?;
        }
        if let Some(sign_in) = &tracked {
            fs::write(
                &config,
                session_config(session, &config_parts, Some(sign_in))?.as_bytes(),
            )
            .map_err(|error| file_error(&config, error))?;
        }
        #[cfg(target_arch = "x86_64")]
        let mut staged_launch_snapshot = None;
        #[cfg(target_arch = "x86_64")]
        if let Some((format, name)) = match session {
            RetroArchSession::RecordLocalSave => Some(("srm", windows::CARTRIDGE_SAVE)),
            RetroArchSession::RecordCheckpoint => Some((
                super::retroarch_session::CHECKPOINT_FORMAT,
                checkpoint::FILE_NAME,
            )),
            _ => None,
        } {
            let expected_bytes = if game_boy && matches!(session, RetroArchSession::RecordLocalSave)
            {
                Some(game_boy_save_size(&cartridge).await?)
            } else {
                None
            };
            let context = build_save_context(
                &copy,
                &staged,
                windows::RETROARCH_VERSION,
                input_snapshot_id,
                format,
                checkpoint_owner,
            );
            if let Some(id) = input_snapshot_id {
                let path = directory.join(name);
                let staged_save = library
                    .stage_retroarch_snapshot(
                        id,
                        &copy.copy_id,
                        &copy.source_sha256,
                        &context,
                        &path,
                        launch_owner,
                    )
                    .await?;
                if reviewed_snapshot_sha256.is_some() || save_checkpoint && active.is_some() {
                    staged_launch_snapshot = Some(staged_save);
                }
                if let Some(expected_bytes) = expected_bytes {
                    check_cartridge_save_length(&path, expected_bytes).await?;
                }
            }
            save_context = Some((context, expected_bytes));
        }
        // Home can reopen the scanned copy. An in-session patch has no separately
        // scanned output to reopen as the played version.
        let play_order = if copy.patch.is_some() {
            None
        } else if let Some(order) = checkpoint_order {
            Some(Ok(order))
        } else {
            match preparation_order {
                Some(Ok(order)) => library
                    .reserve_retroarch_play_order_if_current(Some(order))
                    .await
                    .transpose(),
                outcome => outcome,
            }
        };
        #[cfg(target_arch = "x86_64")]
        let guard_launch =
            save_context.is_some() || expected_owner.is_some() || check_launch_source;
        #[cfg(target_arch = "x86_64")]
        let mut launch_guard = if guard_launch {
            let order = match play_order {
                Some(Ok(order)) => order,
                Some(Err(error)) => return Err(error),
                None => return Err(Error::LibraryChanged),
            };
            Some(
                library
                    .guard_retroarch_launch(
                        order,
                        &scope,
                        &copy.ra_hash,
                        staged_launch_snapshot.as_ref().map(|snapshot| {
                            (
                                crate::store::LaunchSnapshot::from_staged(
                                    snapshot,
                                    reviewed_snapshot_sha256,
                                ),
                                copy.system_id,
                            )
                        }),
                        expected_owner,
                    )
                    .await?,
            )
        } else {
            None
        };
        #[cfg(target_arch = "x86_64")]
        let launch_source = match launch_guard.as_mut() {
            Some(guard) if check_launch_source => {
                Some(Library::observe_current_retroarch_play(guard, &copy, raw_cartridge).await?)
            }
            _ => None,
        };
        tokio::select! {
            biased;
            () = &mut cancelled => return Ok(RetroArchSessionResult::Interrupted),
            () = ready(()) => {},
        }
        let started_at = jiff::Timestamp::now();
        #[cfg(target_arch = "x86_64")]
        {
            active_file_name = match &launch_source {
                Some(source) => {
                    source.recheck_for_launch()?;
                    source.file_name().map(str::to_owned)
                }
                None => None,
            };
        }
        let (child, stderr) = windows::start_session(
            &directory,
            &dll_search,
            session,
            profile,
            cartridge_name,
            input_snapshot_id.is_some(),
        )
        .await
        .map_err(|error| file_error(Path::new(&executable), error))?;
        #[cfg(target_arch = "x86_64")]
        drop((launch_source, launch_guard));
        #[cfg(target_arch = "x86_64")]
        if let Some(active) = active {
            active.attach_window(child.window());
        }
        (child, stderr, staged, started_at, play_order)
    };
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    if let Some(active) = active {
        let system = match profile {
            CartridgeProfile::Standard(system) => system.into(),
            CartridgeProfile::SuperNintendo => RetroArchSetupSystem::SuperNintendo,
            CartridgeProfile::GameBoyAdvance => RetroArchSetupSystem::GameBoyAdvance,
        };
        active.publish_request(ActiveRetroArchRequest {
            scope: RetroArchPlayScope {
                copy_id: copy.copy_id.clone(),
                source_sha256: copy.source_sha256.clone(),
                page_game_id,
            },
            file_name: active_file_name,
            system,
            ra_hash: copy.ra_hash.clone(),
            listing_capture_sha256: raw_listing_capture.map(str::to_owned),
            owner_game_id: launch_owner,
            setup: RetroArchFiles {
                executable: executable.clone(),
                core: core.clone(),
            },
            session,
            input_snapshot_id: input_snapshot_id.map(str::to_owned),
        });
    }
    let mut log = Vec::new();
    // ADR 0007: RetroArch has read the token by the time it starts signing
    // in, so delete the token-bearing configuration then. Removing the
    // session workspace and the Windows recovery still cover every other path.
    let mut config_pending = tracked_session;
    let mut config_deleted_early = false;
    let mut sign_in = tracked::SignInWatch::default();
    let delete_config_after_sign_in_starts = |log: &[u8]| {
        if config_pending && sign_in.started(log) {
            config_pending = false;
            // A failure is reported in the receipt; removing the workspace
            // and the Windows recovery still delete the file.
            config_deleted_early = fs::remove_file(&config).is_ok();
        }
    };
    let execution = async {
        let result = collect_exit(
            child.wait(),
            stderr,
            &mut log,
            MAX_LOG_BYTES,
            delete_config_after_sign_in_starts,
        );
        match session {
            RetroArchSession::HeadlessProbe => timeout(TIMEOUT, result).await.ok(),
            _ => Some(result.await),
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
    let observation = observe(
        &log,
        log_complete,
        session,
        cartridge_name,
        tracked.as_ref().map(|sign_in| tracked::TrackedExpectation {
            user: sign_in.user,
            ra_hash: &copy.ra_hash,
            page_game_id,
            configuration_deleted_early: config_deleted_early,
            received_at: jiff::Timestamp::now().to_string(),
        }),
    );
    let mut receipt = RetroArchSessionReceipt {
        session,
        copy_id: copy.copy_id,
        page_game_id,
        source_sha256: copy.source_sha256,
        content_sha256: copy.output_sha256,
        ra_hash: copy.ra_hash,
        listing_capture_sha256: copy.listing.capture_sha256,
        executable,
        core,
        input_snapshot_id: input_snapshot_id.map(str::to_owned),
        #[cfg(windows)]
        staged_installation: Some(staged_installation),
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        staged_installation: linux_play
            .is_some()
            .then(|| linux::installation::fingerprints(profile)),
        #[cfg(all(target_os = "linux", not(target_arch = "x86_64")))]
        staged_installation: None,
        exit_code: exit.code(),
        exit_success: exit.success(),
        observation,
        save_capture: None,
        checkpoint_capture: None,
        checkpoint_load_confirmed: None,
        cleanup_warning: None,
        play_record_warning: None,
        tracked_sign_in_removed: false,
    };
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    if let Some((save, scope, order)) = linux_play {
        if let Some((context, path, expected_bytes)) = save {
            if let Some(expected_bytes) = expected_bytes {
                receipt.save_capture = Some(
                    linux::battery_save::capture(
                        library,
                        channel,
                        &receipt,
                        &log,
                        context,
                        super::retroarch_session::RetroArchSaveFile {
                            path: &path,
                            expected_bytes: Some(expected_bytes),
                        },
                        order,
                    )
                    .await,
                );
            } else {
                receipt.checkpoint_load_confirmed = load_checkpoint.then(|| {
                    !receipt.observation.log_truncated && checkpoint::load_confirmed(&log)
                });
                receipt.checkpoint_capture = Some(
                    checkpoint::capture(library, channel, &receipt, &log, context, &path, order)
                        .await,
                );
            }
        }
        if (!(raw_profile || game_boy_color) || active.is_some())
            && receipt.completed()
            && receipt.checkpoint_load_confirmed != Some(false)
        {
            let record = library
                .record_last_retroarch_play(
                    &scope,
                    copy.system_id,
                    &receipt.ra_hash,
                    started_at,
                    order,
                    launch_owner,
                )
                .await;
            receipt.play_record_warning = record.err().map(|error| error.to_string());
        }
    }
    #[cfg(all(windows, target_arch = "x86_64"))]
    let (save_path, held_save) = {
        let name = if save_checkpoint {
            checkpoint::FILE_NAME
        } else {
            windows::CARTRIDGE_SAVE
        };
        let path = directory.join(name);
        // Pin the file before capture so any staged fallback still names the
        // bytes verified for publication.
        let held = save_context
            .as_ref()
            .map(|_| crate::paths::hold_file_for_read(&path));
        (path, held)
    };
    #[cfg(all(windows, target_arch = "x86_64"))]
    if let (Some((context, expected_bytes)), Some(Ok(order))) = (save_context, play_order.as_ref())
    {
        if save_checkpoint {
            receipt.checkpoint_load_confirmed = load_checkpoint
                .then(|| !receipt.observation.log_truncated && checkpoint::load_confirmed(&log));
            receipt.checkpoint_capture = Some(
                checkpoint::capture(
                    library, channel, &receipt, &log, context, &save_path, *order,
                )
                .await,
            );
        } else {
            receipt.save_capture = Some(
                windows::capture_save(
                    library,
                    channel,
                    &receipt,
                    &log,
                    context,
                    super::retroarch_session::RetroArchSaveFile {
                        path: &save_path,
                        expected_bytes,
                    },
                    *order,
                )
                .await,
            );
        }
    }
    #[cfg(windows)]
    if let Some(play_order) = play_order
        && receipt.completed()
        && (!raw_cartridge || active.is_some())
        && receipt.checkpoint_load_confirmed != Some(false)
    {
        let record = match play_order {
            Ok(order) => {
                library
                    .record_last_retroarch_play(
                        &crate::RetroArchPlayScope {
                            copy_id: receipt.copy_id.clone(),
                            source_sha256: receipt.source_sha256.clone(),
                            page_game_id: receipt.page_game_id,
                        },
                        copy.system_id,
                        &receipt.ra_hash,
                        started_at,
                        order,
                        launch_owner,
                    )
                    .await
            }
            Err(error) => Err(error),
        };
        receipt.play_record_warning = record.err().map(|error| error.to_string());
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    let cleanup = {
        let retained = if save_checkpoint {
            checkpoint::FILE_NAME
        } else {
            linux::battery_save::FILE_NAME
        };
        let fallback = directory.join(retained);
        if matches!(
            receipt.checkpoint_capture.as_ref().or(receipt.save_capture.as_ref()),
            Some(crate::RetroArchSaveCapture::Failed { retained_file: Some(path), .. })
                if path.as_str() == fallback.to_string_lossy()
        ) {
            linux::retain_session_file(workspace, retained)
        } else {
            workspace.close()
        }
    };
    #[cfg(all(windows, target_arch = "x86_64"))]
    let cleanup = {
        if let Some(held_save) = held_save
            && let Some(crate::RetroArchSaveCapture::Failed { retained_file, .. }) = receipt
                .checkpoint_capture
                .as_mut()
                .or(receipt.save_capture.as_mut())
            && retained_file.as_deref() == Some(save_path.to_string_lossy().as_ref())
        {
            match held_save.and_then(|file| workspace.retain_retroarch_file(file)) {
                Ok(warning) => warning.map_or(Ok(()), Err),
                Err(error) => {
                    *retained_file = None;
                    Err(error)
                }
            }
        } else {
            workspace.close()
        }
    };
    #[cfg(not(all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    let cleanup = workspace.close();
    if let Err(error) = cleanup {
        let error = file_error(&directory, error);
        // A cleanup failure must preserve the outcome of recording play or a save.
        let played = !matches!(session, RetroArchSession::HeadlessProbe) && receipt.completed();
        if !played && receipt.save_capture.is_none() && receipt.checkpoint_capture.is_none() {
            return Err(error);
        }
        receipt.cleanup_warning = Some(error.to_string());
    }
    Ok(RetroArchSessionResult::ProcessExited {
        receipt: Box::new(receipt),
        preparation_patch: copy.patch.map(Box::new),
    })
}

fn emulator_arguments<'a>(
    session: RetroArchSession,
    core: &'a str,
    cartridge_name: &'static str,
    use_snapshot: bool,
) -> Vec<&'a str> {
    let sram = match (session, use_snapshot) {
        (RetroArchSession::RecordLocalSave, true) => "load-save",
        (RetroArchSession::RecordLocalSave, false) => "noload-save",
        _ => "noload-nosave",
    };
    let mut arguments = vec![
        "--config",
        CONFIG,
        "-L",
        core,
        "--sram-mode",
        sram,
        "--no-patch",
    ];
    if matches!(session, RetroArchSession::HeadlessProbe) {
        arguments.push("--max-frames=4");
    }
    arguments.push("--verbose");
    #[cfg(target_os = "linux")]
    arguments.push("--");
    arguments.push(cartridge_name);
    arguments
}

#[cfg(target_os = "linux")]
fn start_linux_session(
    directory: &Path,
    executable: &Path,
    core: &Path,
    session: RetroArchSession,
    cartridge_name: &'static str,
    display: Option<&linux::Display>,
    use_snapshot: bool,
) -> io::Result<(Child, ChildStderr)> {
    let mut command = Command::new(executable);
    let core = core
        .to_str()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Use a UTF-8 core path"))?;
    command
        .current_dir(directory)
        .args(emulator_arguments(
            session,
            core,
            cartridge_name,
            use_snapshot,
        ))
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
    if let Some(display) = display {
        // Giving D-Bus an explicit unavailable address prevents X11 from
        // starting a separate session bus that can outlive the emulator.
        command.env("DBUS_SESSION_BUS_ADDRESS", "disabled:");
        display.configure(&mut command);
    }
    let mut child = command.spawn()?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| io::Error::other("Could not read RetroArch's log"))?;
    Ok((child, stderr))
}

fn observe(
    log: &[u8],
    log_complete: bool,
    session: RetroArchSession,
    cartridge_name: &str,
    tracked: Option<tracked::TrackedExpectation<'_>>,
) -> RuntimeObservation {
    let expected_content = format!("\"{cartridge_name}\".");
    let log_truncated = !log_complete || log.len() > MAX_LOG_BYTES;
    let windowed = !matches!(session, RetroArchSession::HeadlessProbe);
    let log = String::from_utf8_lossy(&log[..log.len().min(MAX_LOG_BYTES)]);
    let mut observation = RuntimeObservation {
        retroarch_version: None,
        content_load_reported: false,
        different_content_load_reported: false,
        core_initialization_reported: false,
        windows_display_server_reported: (cfg!(windows) && windowed).then_some(false),
        linux_x11_display_server_reported: (cfg!(target_os = "linux") && windowed).then_some(false),
        content_run_reported: false,
        log_truncated,
        tracking: tracked.map(|expected| tracked::observe_tracking(&log, log_truncated, expected)),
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
            if path == expected_content {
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
        } else if matches!(
            line,
            r#"[INFO] [Video]: Found display server: "x11"."#
                | r#"[INFO] [Video] Found display server: "x11"."#
        ) {
            if let Some(display) = &mut observation.linux_x11_display_server_reported {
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
type RetroArchWorkspace = tempfile::TempDir;
#[cfg(windows)]
type RetroArchWorkspace = super::windows_workspace::SessionWorkspace;

#[cfg(target_os = "linux")]
fn temporary_session(_library: &Library, _channel: Option<Channel>) -> Result<RetroArchWorkspace> {
    tempfile::Builder::new()
        .prefix("raden-retroarch-")
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .map_err(|error| file_error(&std::env::temp_dir(), error))
}

#[cfg(windows)]
fn temporary_session(library: &Library, channel: Option<Channel>) -> Result<RetroArchWorkspace> {
    let cache = crate::channel::hold_retroarch_cache(channel, library.database_path())?;
    let path = cache.path.clone();
    super::windows_workspace::SessionWorkspace::new(
        cache,
        super::windows_workspace::WorkspaceKind::RetroArch,
    )
    .map_err(|error| file_error(&path, error))
}

fn check_core_name(core: &Path, expected: &str) -> Result<()> {
    if core.file_name().is_none_or(|name| {
        if cfg!(windows) {
            !name.eq_ignore_ascii_case(expected)
        } else {
            name != expected
        }
    }) {
        return Err(file_error(
            core,
            io::Error::new(io::ErrorKind::InvalidInput, format!("Choose {expected}")),
        ));
    }
    Ok(())
}

#[cfg(all(windows, target_arch = "x86_64"))]
pub(super) async fn check_setup(
    executable: PathBuf,
    core: PathBuf,
    profile: CartridgeProfile,
) -> Result<super::RetroArchSetup> {
    let (_, _, expected_core) = profile.as_cartridge();
    check_core_name(&core, expected_core)?;
    windows::check_setup(executable, core, profile).await
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub(super) fn check_linux_setup(
    executable: &Path,
    core: &Path,
    profile: CartridgeProfile,
) -> Result<super::retroarch_setup::SetupInspection> {
    use super::retroarch_setup::SetupInspection;

    check_core_name(core, profile.as_cartridge().2)?;
    let executable = canonical_file(executable)?;
    let core = canonical_file(core)?;
    let mismatch =
        linux::installation::setup_mismatch(Path::new(&executable), Path::new(&core), profile)?;
    Ok(match mismatch {
        Some(reason) => SetupInspection::Mismatch(reason),
        None => SetupInspection::Complete(super::RetroArchSetup::Qualified {
            retroarch_version: linux::installation::VERSION.to_owned(),
        }),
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
    use super::{GAME_BOY_CARTRIDGE, NES_CARTRIDGE, RetroArchSession, observe};

    #[cfg(target_arch = "x86_64")]
    #[tokio::test]
    async fn tracked_play_needs_the_tracked_session_and_sign_in_together() {
        use super::{
            RetroArchContent, RetroArchProbe, RetroArchSelection, RetroArchSystem, TrackedSignIn,
            run_retroarch_content,
        };
        use crate::{Error, LibraryLocation};
        use std::path::Path;

        const TRACKED_GATE: &str = "Tracked play requires the verified Windows x64 RetroArch and Gambatte setup with an unpatched Game Boy copy";
        const GAME_BOY_GATE: &str = "Choose temporary play, cartridge saves or checkpoints with the verified Windows x64 Gambatte core";
        let directory = tempfile::tempdir().unwrap();
        let library = LibraryLocation::Explicit(directory.path().join("library.sqlite3"))
            .open()
            .await
            .unwrap();
        let sign_in = TrackedSignIn {
            user: "PlayerOne",
            token: "FixtureToken0001",
        };
        let run = |session, content| {
            run_retroarch_content(
                &library,
                None,
                RetroArchSelection {
                    copy_id: "unopened copy",
                    expected_source_sha256: None,
                    page_game_id: 5,
                    executable: Path::new("unused executable"),
                    core: Path::new("unused core"),
                    input_snapshot_id: None,
                },
                session,
                std::future::pending(),
                None,
                content,
            )
        };
        let untracked_content = RetroArchContent::Standard(Some(RetroArchProbe {
            system: RetroArchSystem::GameBoy,
            patch: None,
        }));
        assert!(matches!(
            run(RetroArchSession::TrackedCasual, untracked_content).await,
            Err(Error::InvalidEmulatorInstallation(message)) if message == TRACKED_GATE
        ));
        assert!(matches!(
            run(RetroArchSession::TemporaryPlay, RetroArchContent::Tracked(sign_in)).await,
            Err(Error::InvalidEmulatorInstallation(message)) if message == TRACKED_GATE
        ));
        // On Windows x64 a tracked request passes both session gates and
        // fails at a later check of the unused files.
        let result = run(
            RetroArchSession::TrackedCasual,
            RetroArchContent::Tracked(sign_in),
        )
        .await;
        if cfg!(all(windows, target_arch = "x86_64")) {
            assert!(!matches!(
                result,
                Err(Error::InvalidEmulatorInstallation(message))
                    if message == TRACKED_GATE || message == GAME_BOY_GATE
            ));
            assert!(result.is_err());
        } else {
            assert!(matches!(
                result,
                Err(Error::InvalidEmulatorInstallation(message)) if message == TRACKED_GATE
            ));
        }
    }

    #[tokio::test]
    async fn reviewed_snapshot_request_requires_a_selection_in_a_save_mode() {
        use super::{
            ManagedRetroArchPlay, RetroArchContent, RetroArchSelection, run_retroarch_content,
        };
        use crate::{ActiveRetroArchPlay, Error, LibraryLocation};
        use std::path::Path;

        let directory = tempfile::tempdir().unwrap();
        let library = LibraryLocation::Explicit(directory.path().join("library.sqlite3"))
            .open()
            .await
            .unwrap();
        let active = ActiveRetroArchPlay::default();
        for (input_snapshot_id, session) in [
            (None, RetroArchSession::RecordCheckpoint),
            (Some(""), RetroArchSession::RecordCheckpoint),
            (None, RetroArchSession::RecordLocalSave),
            (Some("selected"), RetroArchSession::TemporaryPlay),
        ] {
            let result = run_retroarch_content(
                &library,
                None,
                RetroArchSelection {
                    copy_id: "unopened copy",
                    expected_source_sha256: None,
                    page_game_id: 5,
                    executable: Path::new("unused executable"),
                    core: Path::new("unused core"),
                    input_snapshot_id,
                },
                session,
                std::future::pending(),
                Some(ManagedRetroArchPlay {
                    active: &active,
                    expected_owner_game_id: None,
                    require_unowned: false,
                    reviewed_snapshot_sha256: Some("selected fingerprint"),
                }),
                RetroArchContent::Standard(None),
            )
            .await;
            assert!(matches!(
                result,
                Err(Error::InvalidSaveSnapshot(
                    "Choose a save or checkpoint before starting RetroArch"
                ))
            ));
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[tokio::test]
    async fn staged_save_must_match_the_cartridge_ram_size() {
        use super::check_cartridge_save_length;
        use crate::Error;

        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("cartridge.srm");
        for bytes in [8192, 32768, 128 * 1024] {
            tokio::fs::write(&path, vec![0_u8; bytes]).await.unwrap();
            assert!(
                check_cartridge_save_length(&path, bytes as u64)
                    .await
                    .is_ok()
            );
            assert!(matches!(
                check_cartridge_save_length(&path, 8191).await,
                Err(Error::InvalidSaveSnapshot(_))
            ));
        }
        tokio::fs::write(&path, vec![0_u8; 8192]).await.unwrap();
        assert!(matches!(
            check_cartridge_save_length(&path, 128 * 1024).await,
            Err(Error::InvalidSaveSnapshot(_))
        ));
    }

    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    #[tokio::test]
    async fn qualifies_only_the_verified_mbc5_battery_save_layout() {
        use super::game_boy_save_size;
        use crate::Error;

        let directory = tempfile::tempdir().unwrap();
        let cartridge = directory.path().join(GAME_BOY_CARTRIDGE);
        let mut bytes = [0; 0x14a];
        bytes[0x147..].copy_from_slice(&[0x1b, 0, 0x04]);
        tokio::fs::write(&cartridge, bytes).await.unwrap();
        assert_eq!(game_boy_save_size(&cartridge).await.unwrap(), 128 * 1024);

        for header in [[0x1e, 0, 0x04], [0x1a, 0, 0x04], [0x1b, 0, 0x05]] {
            bytes[0x147..].copy_from_slice(&header);
            tokio::fs::write(&cartridge, bytes).await.unwrap();
            assert!(matches!(
                game_boy_save_size(&cartridge).await,
                Err(Error::InvalidSaveSnapshot(_))
            ));
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_window_requires_x11_after_exact_cartridge_initialization() {
        let content = "[INFO] [Content]: Loading content file: \"cartridge.gb\".\n";
        let core = "[INFO] [Core]: Geometry: 160x144, Aspect: 1.111.\n";
        let x11 = "[INFO] [Video]: Found display server: \"x11\".\n";
        let run = "[INFO] [Core]: Content ran for a total of: 00 hours, 00 minutes, 01 seconds.\n";
        let observe_window = |log: String| {
            observe(
                log.as_bytes(),
                true,
                RetroArchSession::TemporaryPlay,
                GAME_BOY_CARTRIDGE,
                None,
            )
        };
        let observed = observe_window(format!("{content}{core}{x11}{run}"));
        assert!(observed.content_load_reported && observed.content_run_reported);
        assert_eq!(observed.linux_x11_display_server_reported, Some(true));
        assert_eq!(observed.windows_display_server_reported, None);

        for log in [
            format!("{content}{core}{run}"),
            format!("{x11}{content}{core}{run}"),
            format!("{content}{core}{x11}{run}").replace("cartridge.gb", "other.gb"),
        ] {
            assert_eq!(
                observe_window(log).linux_x11_display_server_reported,
                Some(false)
            );
        }
    }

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
            collect_exit(child.wait(), stderr, &mut log, MAX_LOG_BYTES, |_: &[u8]| {}),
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
            NES_CARTRIDGE,
            None,
        );
        assert!(observed.content_load_reported);
        assert!(!observed.different_content_load_reported);
        assert!(observed.core_initialization_reported);
        assert!(observed.content_run_reported);

        let wrong_content = content.replace(NES_CARTRIDGE, GAME_BOY_CARTRIDGE);
        let observed = observe(
            format!("{wrong_content}{runtime}").as_bytes(),
            true,
            RetroArchSession::HeadlessProbe,
            GAME_BOY_CARTRIDGE,
            None,
        );
        assert!(observed.content_load_reported);
        assert!(observed.core_initialization_reported);
        assert!(observed.content_run_reported);

        let observed = observe(
            format!("{wrong_content}{runtime}").as_bytes(),
            true,
            RetroArchSession::HeadlessProbe,
            NES_CARTRIDGE,
            None,
        );
        assert!(!observed.content_load_reported);
        assert!(observed.different_content_load_reported);
        assert!(!observed.core_initialization_reported);
        assert!(!observed.content_run_reported);
    }
}

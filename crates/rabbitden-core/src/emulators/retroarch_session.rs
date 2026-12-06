use crate::{
    ActiveRetroArchPlay, RetroArchPlayScope, RetroArchSystem, SaveFileExport, SaveRestore,
    SaveSnapshotPage,
};
use crate::{
    Channel, ErrorCode, Library, RaHashStatus, RaPreparation, RaPreparedPatch, Result, SaveSnapshot,
};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[cfg(any(test, all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
pub(crate) const CHECKPOINT_FORMAT: &str = "retroarch_state_auto";

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub(crate) struct RetroArchSaveFile<'a> {
    pub(crate) path: &'a Path,
    pub(crate) expected_bytes: Option<u64>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RetroArchSession {
    HeadlessProbe,
    TemporaryPlay,
    RecordLocalSave,
    RecordCheckpoint,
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
        #[serde(skip_serializing_if = "Option::is_none")]
        preparation_patch: Option<Box<RaPreparedPatch>>,
    },
    TimedOut,
    Interrupted,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RetroArchSessionReceipt {
    pub(super) session: RetroArchSession,
    pub(super) copy_id: String,
    pub(super) page_game_id: u32,
    pub(super) source_sha256: String,
    pub(super) content_sha256: String,
    pub(super) ra_hash: String,
    pub(super) listing_capture_sha256: String,
    pub(super) executable: String,
    pub(super) core: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_snapshot_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) staged_installation: Option<RetroArchBinaryFingerprints>,
    pub exit_code: Option<i32>,
    pub(super) exit_success: bool,
    pub(super) observation: RuntimeObservation,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub save_capture: Option<RetroArchSaveCapture>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checkpoint_capture: Option<RetroArchSaveCapture>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checkpoint_load_confirmed: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cleanup_warning: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub play_record_warning: Option<String>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RetroArchSaveCapture {
    IncompleteSession,
    NoSaveReported,
    Stored {
        snapshot: Box<SaveSnapshot>,
    },
    Failed {
        code: ErrorCode,
        message: String,
        retained_file: Option<String>,
    },
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub(super) struct RuntimeObservation {
    pub(super) retroarch_version: Option<String>,
    pub(super) content_load_reported: bool,
    pub(super) different_content_load_reported: bool,
    pub(super) core_initialization_reported: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) windows_display_server_reported: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) linux_x11_display_server_reported: Option<bool>,
    pub(super) content_run_reported: bool,
    pub(super) log_truncated: bool,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RetroArchBinaryFingerprints {
    pub(super) executable_sha256: String,
    pub(super) core_sha256: String,
}

impl RetroArchSessionResult {
    pub fn completed(&self) -> bool {
        matches!(self, Self::ProcessExited { receipt, .. } if receipt.completed())
    }
}

impl RetroArchSessionReceipt {
    pub(super) fn completed(&self) -> bool {
        self.exit_success
            && self.observation.content_load_reported
            && !self.observation.different_content_load_reported
            && self.observation.core_initialization_reported
            && self.observation.content_run_reported
            && self
                .observation
                .windows_display_server_reported
                .unwrap_or(true)
            && self
                .observation
                .linux_x11_display_server_reported
                .unwrap_or(true)
            && !self.observation.log_truncated
    }
}

pub struct RetroArchSelection<'a> {
    pub copy_id: &'a str,
    pub expected_source_sha256: Option<&'a str>,
    pub page_game_id: u32,
    pub executable: &'a Path,
    pub core: &'a Path,
    pub input_snapshot_id: Option<&'a str>,
}

pub struct SavedRetroArchPlay<'a> {
    pub system: RetroArchSystem,
    pub session: RetroArchSession,
    pub input_snapshot_id: Option<&'a str>,
    pub expected_owner_game_id: Option<u32>,
}

/// A patch selected for an isolated NES headless probe.
pub enum RetroArchProbePatch<'a> {
    Local(&'a Path),
    LocalIps {
        path: &'a Path,
        source_sha256: &'a str,
    },
    #[cfg(feature = "ra-web-api")]
    Catalog {
        target_ra_hash: Option<&'a str>,
    },
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RetroArchPlayResult {
    UnsupportedPlatform,
    SetupRequired,
    AlreadyRunning,
    CopyRejected {
        reason: RaHashStatus,
    },
    ListingUnverified,
    StagingRefused,
    ProcessExited {
        receipt: Box<RetroArchSessionReceipt>,
        completed: bool,
    },
    Interrupted,
    TimedOut,
}

/// Start the requested library copy with the device's current emulator choices.
/// The existing staging path checks both binaries again.
pub async fn play_saved_retroarch(
    library: &Library,
    channel: Channel,
    active: &ActiveRetroArchPlay,
    scope: &RetroArchPlayScope,
    play: SavedRetroArchPlay<'_>,
) -> Result<RetroArchPlayResult> {
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    {
        let SavedRetroArchPlay {
            system,
            session,
            input_snapshot_id,
            expected_owner_game_id,
        } = play;
        #[cfg(target_os = "linux")]
        if matches!(session, RetroArchSession::HeadlessProbe) {
            return Ok(RetroArchPlayResult::UnsupportedPlatform);
        }
        #[cfg(windows)]
        if matches!(session, RetroArchSession::HeadlessProbe) {
            return Err(crate::Error::InvalidEmulatorInstallation(
                "Choose windowed RetroArch play",
            ));
        }
        let Some(_reservation) = active.reserve(scope) else {
            return Ok(RetroArchPlayResult::AlreadyRunning);
        };
        let Some(files) = crate::read_retroarch_files(channel, system).await? else {
            return Ok(RetroArchPlayResult::SetupRequired);
        };
        #[cfg(target_os = "linux")]
        let cancelled = active.cancelled();
        #[cfg(windows)]
        let cancelled = std::future::pending();
        let result = super::retroarch::run_retroarch_session_tracked(
            library,
            Some(channel),
            RetroArchSelection {
                copy_id: &scope.copy_id,
                expected_source_sha256: Some(&scope.source_sha256),
                page_game_id: scope.page_game_id,
                executable: Path::new(&files.executable),
                core: Path::new(&files.core),
                input_snapshot_id,
            },
            session,
            cancelled,
            Some(super::retroarch::ManagedRetroArchPlay {
                active,
                expected_owner_game_id,
            }),
            Some(super::retroarch::RetroArchProbe {
                system,
                patch: None,
            }),
        )
        .await?;
        Ok(play_result(result))
    }
    #[cfg(not(all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    {
        let _ = (library, channel, active, scope, play);
        Ok(RetroArchPlayResult::UnsupportedPlatform)
    }
}

/// Start Game Boy Color play with the saved x64 Gambatte setup.
pub async fn play_saved_retroarch_game_boy_color(
    library: &Library,
    channel: Channel,
    active: &ActiveRetroArchPlay,
    scope: &RetroArchPlayScope,
    listing_capture_sha256: &str,
    play: SavedRetroArchPlay<'_>,
) -> Result<RetroArchPlayResult> {
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    {
        let SavedRetroArchPlay {
            system,
            session,
            input_snapshot_id,
            expected_owner_game_id,
        } = play;
        if !matches!(system, RetroArchSystem::GameBoy) {
            return Ok(RetroArchPlayResult::UnsupportedPlatform);
        }
        let Some(_reservation) = active.reserve(scope) else {
            return Ok(RetroArchPlayResult::AlreadyRunning);
        };
        let Some(files) = crate::read_retroarch_files(channel, system).await? else {
            return Ok(RetroArchPlayResult::SetupRequired);
        };
        #[cfg(target_os = "linux")]
        let cancelled = active.cancelled();
        #[cfg(windows)]
        let cancelled = std::future::pending();
        let result = super::retroarch::run_game_boy_color_session(
            library,
            Some(channel),
            RetroArchSelection {
                copy_id: &scope.copy_id,
                expected_source_sha256: Some(&scope.source_sha256),
                page_game_id: scope.page_game_id,
                executable: Path::new(&files.executable),
                core: Path::new(&files.core),
                input_snapshot_id,
            },
            session,
            cancelled,
            Some(super::retroarch::ManagedRetroArchPlay {
                active,
                expected_owner_game_id,
            }),
            Some(listing_capture_sha256),
        )
        .await?;
        Ok(play_result(result))
    }
    #[cfg(not(all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    {
        let _ = (
            library,
            channel,
            active,
            scope,
            listing_capture_sha256,
            play,
        );
        Ok(RetroArchPlayResult::UnsupportedPlatform)
    }
}

/// Start a temporary Super Nintendo session from a checked raw Library copy.
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub async fn play_saved_retroarch_super_nintendo(
    library: &Library,
    channel: Channel,
    active: &ActiveRetroArchPlay,
    scope: &RetroArchPlayScope,
    listing_capture_sha256: &str,
) -> Result<RetroArchPlayResult> {
    play_saved_raw_cartridge(
        library,
        channel,
        active,
        scope,
        super::retroarch::RawCartridge::SuperNintendo,
        SavedRawCartridgePlay {
            listing_capture_sha256,
            session: RetroArchSession::TemporaryPlay,
            input_snapshot_id: None,
        },
    )
    .await
}

/// Play a checked raw Game Boy Advance copy or keep a local checkpoint with the saved setup.
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub async fn play_saved_retroarch_game_boy_advance(
    library: &Library,
    channel: Channel,
    active: &ActiveRetroArchPlay,
    scope: &RetroArchPlayScope,
    listing_capture_sha256: &str,
    session: RetroArchSession,
    input_snapshot_id: Option<&str>,
) -> Result<RetroArchPlayResult> {
    if !matches!(
        session,
        RetroArchSession::TemporaryPlay | RetroArchSession::RecordCheckpoint
    ) {
        return Ok(RetroArchPlayResult::UnsupportedPlatform);
    }
    play_saved_raw_cartridge(
        library,
        channel,
        active,
        scope,
        super::retroarch::RawCartridge::GameBoyAdvance,
        SavedRawCartridgePlay {
            listing_capture_sha256,
            session,
            input_snapshot_id,
        },
    )
    .await
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
struct SavedRawCartridgePlay<'a> {
    listing_capture_sha256: &'a str,
    session: RetroArchSession,
    input_snapshot_id: Option<&'a str>,
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
async fn play_saved_raw_cartridge(
    library: &Library,
    channel: Channel,
    active: &ActiveRetroArchPlay,
    scope: &RetroArchPlayScope,
    cartridge: super::retroarch::RawCartridge,
    play: SavedRawCartridgePlay<'_>,
) -> Result<RetroArchPlayResult> {
    use super::retroarch::{RawCartridge, RetroArchContent};
    let SavedRawCartridgePlay {
        listing_capture_sha256,
        session,
        input_snapshot_id,
    } = play;
    let Some(_reservation) = active.reserve(scope) else {
        return Ok(RetroArchPlayResult::AlreadyRunning);
    };
    let files = match cartridge {
        RawCartridge::SuperNintendo => crate::read_super_nintendo_retroarch(channel).await?,
        RawCartridge::GameBoyAdvance => crate::read_game_boy_advance_retroarch(channel).await?,
    };
    let Some(files) = files else {
        return Ok(RetroArchPlayResult::SetupRequired);
    };
    // Windows ends the emulator through the session job when the app closes.
    #[cfg(target_os = "linux")]
    let cancelled = active.cancelled();
    #[cfg(windows)]
    let cancelled = std::future::pending();
    match super::retroarch::run_retroarch_content(
        library,
        Some(channel),
        RetroArchSelection {
            copy_id: &scope.copy_id,
            expected_source_sha256: Some(&scope.source_sha256),
            page_game_id: scope.page_game_id,
            executable: Path::new(&files.executable),
            core: Path::new(&files.core),
            input_snapshot_id,
        },
        session,
        cancelled,
        Some(super::retroarch::ManagedRetroArchPlay {
            active,
            expected_owner_game_id: None,
        }),
        RetroArchContent::Raw(cartridge, Some(listing_capture_sha256)),
    )
    .await
    {
        Ok(result) => Ok(play_result(result)),
        Err(crate::Error::ScanSource { .. }) => Ok(RetroArchPlayResult::CopyRejected {
            reason: RaHashStatus::CopyUnavailable,
        }),
        Err(crate::Error::RootBindingChanged) => Ok(RetroArchPlayResult::CopyRejected {
            reason: RaHashStatus::CopyChanged,
        }),
        // Without an input checkpoint, the error describes a changed copy or workspace.
        Err(crate::Error::InvalidSaveSnapshot(_)) if input_snapshot_id.is_none() => {
            Ok(RetroArchPlayResult::CopyRejected {
                reason: RaHashStatus::CopyChanged,
            })
        }
        Err(error) => Err(error),
    }
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
fn play_result(result: RetroArchSessionResult) -> RetroArchPlayResult {
    let completed = result.completed();
    match result {
        RetroArchSessionResult::PreparationRefused { preparation } => match *preparation {
            RaPreparation::CopyRejected { reason } => RetroArchPlayResult::CopyRejected { reason },
            RaPreparation::ListingUnverified { .. } => RetroArchPlayResult::ListingUnverified,
            _ => RetroArchPlayResult::StagingRefused,
        },
        RetroArchSessionResult::ProcessExited { receipt, .. } => {
            RetroArchPlayResult::ProcessExited { receipt, completed }
        }
        RetroArchSessionResult::Interrupted => RetroArchPlayResult::Interrupted,
        RetroArchSessionResult::TimedOut => RetroArchPlayResult::TimedOut,
    }
}

/// Verify the latest checkpoint for this exact game and library fingerprint.
/// The pinned emulator files and checkpoint payload are checked again at launch.
pub async fn read_retroarch_checkpoint(
    library: &Library,
    scope: &RetroArchPlayScope,
    ra_hash: &str,
    system: RetroArchSystem,
) -> Result<Option<SaveSnapshot>> {
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    {
        library
            .verified_retroarch_checkpoint(scope, ra_hash, system.system_id(), |snapshot| {
                snapshot.retroarch_context().is_some_and(|context| {
                    super::retroarch::known_checkpoint_context(
                        context,
                        scope.page_game_id,
                        ra_hash,
                        system,
                    )
                })
            })
            .await
    }
    #[cfg(not(all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    {
        let _ = (library, scope, ra_hash, system);
        Ok(None)
    }
}

/// Verify the newest checkpoint for this platform's pinned Game Boy Color profile.
pub async fn read_retroarch_game_boy_color_checkpoint(
    library: &Library,
    scope: &RetroArchPlayScope,
    ra_hash: &str,
) -> Result<Option<SaveSnapshot>> {
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    {
        library
            .verified_retroarch_checkpoint(
                scope,
                ra_hash,
                crate::store::GAME_BOY_COLOR_SYSTEM_ID,
                |snapshot| {
                    snapshot.retroarch_context().is_some_and(|context| {
                        super::retroarch::known_game_boy_color_checkpoint_context(
                            context,
                            scope.page_game_id,
                            ra_hash,
                        )
                    })
                },
            )
            .await
    }
    #[cfg(not(all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    {
        let _ = (library, scope, ra_hash);
        Ok(None)
    }
}

/// Verify the latest local checkpoint for the selected raw Game Boy Advance cartridge.
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub async fn read_retroarch_game_boy_advance_checkpoint(
    library: &Library,
    scope: &RetroArchPlayScope,
    ra_hash: &str,
) -> Result<Option<SaveSnapshot>> {
    library
        .verified_retroarch_checkpoint(
            scope,
            ra_hash,
            crate::store::GAME_BOY_ADVANCE_SYSTEM_ID,
            |snapshot| {
                snapshot.retroarch_context().is_some_and(|context| {
                    context.content_sha256 == scope.source_sha256
                        && super::retroarch::known_game_boy_advance_checkpoint_context(
                            context,
                            scope.page_game_id,
                            ra_hash,
                        )
                })
            },
        )
        .await
}

/// List snapshots recorded for the selected source and pinned play profile.
/// Actual save bytes and prepared content are rechecked before launch.
pub async fn read_retroarch_save_history(
    library: &Library,
    copy_id: &str,
    source_sha256: &str,
    page_game_id: u32,
    ra_hash: &str,
    before: Option<&str>,
) -> Result<SaveSnapshotPage> {
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    {
        let mut page = library.save_snapshots(copy_id, before).await?;
        page.snapshots.retain(|snapshot| {
            snapshot.copy_sha256 == source_sha256
                && snapshot.size_bytes > 0
                && snapshot.retroarch_context().is_some_and(|context| {
                    super::retroarch::known_save_context(context, page_game_id, ra_hash)
                })
        });
        Ok(page)
    }
    #[cfg(not(all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    {
        let _ = (
            library,
            copy_id,
            source_sha256,
            page_game_id,
            ra_hash,
            before,
        );
        Ok(SaveSnapshotPage::default())
    }
}

/// Write a verified snapshot for the selected RetroArch copy to a new file.
pub async fn export_retroarch_save(
    library: &Library,
    scope: &RetroArchPlayScope,
    ra_hash: &str,
    snapshot_id: &str,
    destination: &Path,
) -> Result<Option<SaveRestore>> {
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    {
        library
            .export_retroarch_snapshot(snapshot_id, scope, ra_hash, destination)
            .await
            .map(Some)
    }
    #[cfg(not(all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    {
        let _ = (library, scope, ra_hash, snapshot_id, destination);
        Ok(None)
    }
}

/// Write a portable fingerprint receipt for a managed cartridge save.
pub async fn export_retroarch_save_receipt(
    library: &Library,
    scope: &RetroArchPlayScope,
    ra_hash: &str,
    snapshot_id: &str,
    destination: &Path,
) -> Result<Option<SaveFileExport>> {
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    {
        library
            .export_retroarch_snapshot_receipt(snapshot_id, scope, ra_hash, destination)
            .await
            .map(Some)
    }
    #[cfg(not(all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    {
        let _ = (library, scope, ra_hash, snapshot_id, destination);
        Ok(None)
    }
}

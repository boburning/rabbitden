#[cfg(any(target_os = "linux", target_os = "macos", windows))]
use rabbitden_core::RaWebApi;
use rabbitden_core::{
    ActiveRetroArchPlay, Capabilities, Channel, CopyRelink, DiscCcdReview, DiscChdHeader,
    DiscChdParentMatch, DiscCueReview, DiscGdiInventoryTrack, DiscGdiReview, DiscGdiTrackExtent,
    DiscMdsReview, DiscMemberVerification, DiscPlaylistCopy, DiscPlaylistExport,
    DiscPlaylistInventory, DiscPlaylistMember, DiscPlaylistTrackReview, DiscReference,
    DiscTocReview, DiscUsbExtremeReview, DiscWbfsExtent, ErrorCode, Library, LibraryLocation,
    LibraryOverview, LibraryPage, LibraryPageRequest, PortableBinding, PortableCopyPage,
    PortableLibrary, RaAchievementProgressFilter, RaAchievementProgressPage, RaGameOwnership,
    RaIdentification, RaListingMatchPage, RaSavedGame, RaSelectedGameProgress,
    ReconciliationReport, RetroArchFiles, RetroArchPlayResult, RetroArchPlayScope,
    RetroArchPlayTarget, RetroArchRecoveryFiles, RetroArchRecoveryKind, RetroArchSession,
    RetroArchSetupCheck, RetroArchSetupSystem, RetroArchSystem, RetroArchWindowReturn,
    RootRebindReview, SaveComparison, SaveFileExport, SaveRestore, SaveSnapshotPage,
    SavedRetroArchSetup, ScanActivity, ScanIssuePage, ScanIssuePageRequest, ScanJob, ScanJobPage,
    ScanJobPageRequest, ScanReport, ScanUpdate, WorkspaceBackup, WorkspaceReplacementReceipt,
    WorkspaceReplacementReview, WorkspaceRestorePlan, WorkspaceRestoreTarget,
    backup_restore_destination, capabilities, inspect_portable_copies, inspect_portable_library,
    preview_workspace_replacement, preview_workspace_replacement_undo, preview_workspace_restore,
    replace_workspace, restore_workspace_backup, undo_workspace_replacement,
};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use tauri::State;
#[cfg(any(feature = "desktop-runtime", all(test, feature = "bindings")))]
use tauri::{Manager, Runtime};
use tauri_specta::Event;
use tokio::sync::{OnceCell, broadcast};

mod android_library;
mod blind_mode;
#[cfg(all(
    feature = "desktop-runtime",
    any(target_os = "linux", target_os = "macos", windows)
))]
mod cached_game_icon;
mod cartridge_patch;
mod cartridge_save_handoff;
mod folder_watch;
mod manual_save;
mod memories;
mod notification_profiles;
mod ppsspp_play;
mod ra_account;
mod ra_checklist;
mod ra_checklist_adoption;
mod ra_credentials;
mod ra_game_wrap_ups;
mod ra_launch_mode;
mod ra_library_games;
mod ra_library_shelves;
mod ra_player_goal;
mod ra_public_catalog;
mod ra_sets;
mod ra_smart_library_shelves;
mod ra_working_on;
mod save_handoff;
mod workspace_diagnostics;

#[derive(Clone, Debug, Deserialize, Serialize, Type)]
struct ScanProgressChanged(Option<ScanUpdate>);

impl Event for ScanProgressChanged {
    const NAME: &'static str = "scan-progress-changed";
}

#[derive(Clone, Debug, Serialize, Type)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
enum CommandError {
    Application {
        code: ErrorCode,
        message: String,
        recording_code: Option<ErrorCode>,
    },
}

impl CommandError {
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn progress_refresh(error: rabbitden_core::Error, location: &LibraryLocation) -> Self {
        if let LibraryLocation::Channel(channel) = location
            && error.code() == ErrorCode::RaWebApiKeyMissing
        {
            return Self::Application {
                code: error.code(),
                message: format!(
                    "Store a Web API key with raden --channel {} ra-credentials store-key, then retry.",
                    channel.name()
                ),
                recording_code: None,
            };
        }
        Self::inventory(error)
    }

    fn inventory(error: rabbitden_core::Error) -> Self {
        Self::Application {
            code: error.code(),
            message: error.to_string(),
            recording_code: match &error {
                rabbitden_core::Error::ScanFailureRecording { recording, .. } => {
                    Some(recording.code())
                }
                _ => None,
            },
        }
    }
}

struct AppState {
    location: LibraryLocation,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    ra_web_api: RaWebApi,
    #[cfg(all(target_os = "android", feature = "desktop-runtime"))]
    android_library: tauri_plugin_android_library::AndroidLibrary<tauri::Wry>,
    library: OnceCell<Library>,
    #[cfg(all(
        feature = "desktop-runtime",
        any(target_os = "linux", target_os = "macos", windows)
    ))]
    cached_icon_budget: cached_game_icon::RequestBudget,
    #[cfg(all(
        feature = "desktop-runtime",
        any(target_os = "linux", target_os = "macos", windows)
    ))]
    memory_image_budget: cached_game_icon::RequestBudget,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    folder_watch: folder_watch::FolderWatch,
    retroarch_play: ActiveRetroArchPlay,
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    ppsspp_play: rabbitden_core::ActiveLinuxPlay,
    emit_scan_update: Arc<dyn Fn(Option<ScanUpdate>) + Send + Sync>,
}

impl AppState {
    async fn library(&self) -> Result<&Library, CommandError> {
        // Opening is lazy so storage/migration failures reach the interface.
        // Failed initialization is not cached: Reload library can retry safely.
        self.library
            .get_or_try_init(|| async {
                let library = self.location.open().await?;
                let mut updates = library.subscribe_scan_updates();
                let emit_scan_update = Arc::clone(&self.emit_scan_update);
                tauri::async_runtime::spawn(async move {
                    loop {
                        let update = match updates.recv().await {
                            Ok(update) => Some(update),
                            Err(broadcast::error::RecvError::Lagged(_)) => None,
                            Err(broadcast::error::RecvError::Closed) => break,
                        };
                        emit_scan_update(update);
                    }
                });
                Ok::<_, rabbitden_core::Error>(library)
            })
            .await
            .map_err(CommandError::inventory)
    }
}

#[cfg(any(feature = "desktop-runtime", all(test, feature = "bindings")))]
fn manage_library<R: Runtime>(app: &tauri::App<R>, location: LibraryLocation) {
    let handle = app.handle().clone();
    app.manage(AppState {
        location,
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        ra_web_api: RaWebApi::default(),
        #[cfg(all(target_os = "android", feature = "desktop-runtime"))]
        android_library: app
            .state::<tauri_plugin_android_library::AndroidLibrary<tauri::Wry>>()
            .inner()
            .clone(),
        library: OnceCell::new(),
        #[cfg(all(
            feature = "desktop-runtime",
            any(target_os = "linux", target_os = "macos", windows)
        ))]
        cached_icon_budget: cached_game_icon::RequestBudget::new(),
        #[cfg(all(
            feature = "desktop-runtime",
            any(target_os = "linux", target_os = "macos", windows)
        ))]
        memory_image_budget: cached_game_icon::RequestBudget::with_limits(
            memories::scheme::MAX_PENDING_REQUESTS,
            memories::scheme::MAX_ACTIVE_READS,
        ),
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        folder_watch: folder_watch::FolderWatch::default(),
        retroarch_play: ActiveRetroArchPlay::default(),
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        ppsspp_play: rabbitden_core::ActiveLinuxPlay::default(),
        emit_scan_update: Arc::new(move |update| {
            let _ = ScanProgressChanged(update).emit(&handle);
        }),
    });
}

#[tauri::command]
#[specta::specta]
async fn get_library_overview(state: State<'_, AppState>) -> Result<LibraryOverview, CommandError> {
    state
        .library()
        .await?
        .library_overview()
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn get_library_page(
    request: LibraryPageRequest,
    state: State<'_, AppState>,
) -> Result<LibraryPage, CommandError> {
    state
        .library()
        .await?
        .library_page(request)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn review_library_disc_playlist(
    copy_id: String,
    source_sha256: String,
    verify_files: bool,
    state: State<'_, AppState>,
) -> Result<Option<DiscPlaylistInventory>, CommandError> {
    if !cfg!(any(target_os = "linux", target_os = "macos", windows)) {
        return Ok(None);
    }
    state
        .library()
        .await?
        .inspect_selected_disc_playlist(&copy_id, &source_sha256, verify_files)
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn export_reviewed_disc_playlist(
    copy_id: String,
    source_sha256: String,
    copies: Vec<DiscPlaylistCopy>,
    destination: String,
    state: State<'_, AppState>,
) -> Result<Option<DiscPlaylistExport>, CommandError> {
    if !cfg!(any(target_os = "linux", target_os = "macos", windows)) {
        return Ok(None);
    }
    state
        .library()
        .await?
        .export_reviewed_disc_playlist(copy_id, &source_sha256, copies, destination.into())
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
struct DiscPlaylistTrackDetails {
    members: Vec<DiscPlaylistMember>,
    track_reviews: BTreeMap<String, PlaylistMemberTrackDetails>,
}

#[derive(Serialize, Type)]
#[serde(tag = "state", rename_all = "snake_case")]
enum PlaylistMemberTrackDetails {
    Ccd { review: DiscCcdReview },
    Cue { review: DiscCueReview },
    Gdi { review: GdiReviewDetails },
    Mds { review: DiscMdsReview },
    Toc { review: DiscTocReview },
    Chd { review: ChdHeaderDetails },
    DescriptorChanged,
    Failed { code: ErrorCode, message: String },
}

impl From<DiscPlaylistTrackReview> for PlaylistMemberTrackDetails {
    fn from(result: DiscPlaylistTrackReview) -> Self {
        match result {
            DiscPlaylistTrackReview::Ccd { review } => Self::Ccd { review },
            DiscPlaylistTrackReview::Cue { review } => Self::Cue { review },
            DiscPlaylistTrackReview::Gdi { review } => Self::Gdi {
                review: review.into(),
            },
            DiscPlaylistTrackReview::Mds { review } => Self::Mds { review },
            DiscPlaylistTrackReview::Toc { review } => Self::Toc { review },
            DiscPlaylistTrackReview::Chd { review } => Self::Chd {
                review: review.header.into(),
            },
            DiscPlaylistTrackReview::DescriptorChanged => Self::DescriptorChanged,
            DiscPlaylistTrackReview::Failed { code, message } => Self::Failed { code, message },
        }
    }
}

#[tauri::command]
#[specta::specta]
async fn verify_library_disc_playlist_tracks(
    copy_id: String,
    source_sha256: String,
    state: State<'_, AppState>,
) -> Result<Option<DiscPlaylistTrackDetails>, CommandError> {
    if !cfg!(any(target_os = "linux", target_os = "macos", windows)) {
        return Ok(None);
    }
    let review = state
        .library()
        .await?
        .verify_selected_disc_playlist_tracks(&copy_id, &source_sha256)
        .await
        .map_err(CommandError::inventory)?;
    Ok(Some(DiscPlaylistTrackDetails {
        members: review.members,
        track_reviews: review
            .track_reviews
            .unwrap_or_default()
            .into_iter()
            .map(|(copy_id, tracks)| (copy_id, tracks.into()))
            .collect(),
    }))
}

#[tauri::command]
#[specta::specta]
async fn review_library_cue_sheet(
    copy_id: String,
    source_sha256: String,
    verify_files: bool,
    state: State<'_, AppState>,
) -> Result<Option<DiscCueReview>, CommandError> {
    if !cfg!(any(target_os = "linux", target_os = "macos", windows)) {
        return Ok(None);
    }
    state
        .library()
        .await?
        .inspect_selected_disc_cue(&copy_id, &source_sha256, verify_files)
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
struct GdiReviewDetails {
    copy_id: String,
    sha256: String,
    tracks: Vec<GdiTrackDetails>,
}

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
struct GdiTrackDetails {
    #[serde(flatten)]
    inventory: DiscGdiInventoryTrack,
    #[serde(skip_serializing_if = "Option::is_none")]
    file_extent: Option<GdiTrackExtentDetails>,
}

#[derive(Serialize, Type)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
enum GdiTrackExtentDetails {
    OffsetBeyondEnd {
        file_bytes: String,
    },
    NoCompleteSector {
        remaining_bytes: String,
    },
    Sectors {
        complete_sectors: String,
        trailing_bytes: String,
    },
}

impl From<DiscGdiTrackExtent> for GdiTrackExtentDetails {
    fn from(extent: DiscGdiTrackExtent) -> Self {
        match extent {
            DiscGdiTrackExtent::OffsetBeyondEnd { file_bytes } => Self::OffsetBeyondEnd {
                file_bytes: file_bytes.to_string(),
            },
            DiscGdiTrackExtent::NoCompleteSector { remaining_bytes } => Self::NoCompleteSector {
                remaining_bytes: remaining_bytes.to_string(),
            },
            DiscGdiTrackExtent::Sectors {
                complete_sectors,
                trailing_bytes,
            } => Self::Sectors {
                complete_sectors: complete_sectors.to_string(),
                trailing_bytes: trailing_bytes.to_string(),
            },
        }
    }
}

impl From<DiscGdiReview> for GdiReviewDetails {
    fn from(review: DiscGdiReview) -> Self {
        Self {
            copy_id: review.copy_id,
            sha256: review.sha256,
            tracks: review
                .tracks
                .into_iter()
                .map(|track| GdiTrackDetails {
                    inventory: track.inventory,
                    file_extent: track.file_extent.map(Into::into),
                })
                .collect(),
        }
    }
}

#[tauri::command]
#[specta::specta]
async fn review_library_disc_gdi(
    copy_id: String,
    source_sha256: String,
    verify_files: bool,
    state: State<'_, AppState>,
) -> Result<Option<GdiReviewDetails>, CommandError> {
    if !cfg!(any(target_os = "linux", target_os = "macos", windows)) {
        return Ok(None);
    }
    state
        .library()
        .await?
        .inspect_selected_disc_gdi(&copy_id, &source_sha256, verify_files)
        .await
        .map(|review| Some(review.into()))
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn review_library_disc_toc(
    copy_id: String,
    source_sha256: String,
    verify_files: bool,
    state: State<'_, AppState>,
) -> Result<Option<DiscTocReview>, CommandError> {
    if !cfg!(any(target_os = "linux", target_os = "macos", windows)) {
        return Ok(None);
    }
    state
        .library()
        .await?
        .inspect_selected_disc_toc(&copy_id, &source_sha256, verify_files)
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn review_library_disc_ccd(
    copy_id: String,
    source_sha256: String,
    verify_files: bool,
    state: State<'_, AppState>,
) -> Result<Option<DiscCcdReview>, CommandError> {
    if !cfg!(any(target_os = "linux", target_os = "macos", windows)) {
        return Ok(None);
    }
    state
        .library()
        .await?
        .inspect_selected_disc_ccd(&copy_id, &source_sha256, verify_files)
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn review_library_disc_mds(
    copy_id: String,
    source_sha256: String,
    verify_files: bool,
    state: State<'_, AppState>,
) -> Result<Option<DiscMdsReview>, CommandError> {
    if !cfg!(any(target_os = "linux", target_os = "macos", windows)) {
        return Ok(None);
    }
    state
        .library()
        .await?
        .inspect_selected_disc_mds(&copy_id, &source_sha256, verify_files)
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
struct WbfsContinuationDetails {
    relative_path: String,
    reference: DiscReference,
    #[serde(skip_serializing_if = "Option::is_none")]
    verification: Option<DiscMemberVerification>,
}

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
struct WbfsReviewDetails {
    declared_bytes: String,
    contiguous_bytes: String,
    extent: DiscWbfsExtent,
    continuations: Vec<WbfsContinuationDetails>,
    continuation_verification_requested: bool,
}

#[tauri::command]
#[specta::specta]
async fn review_library_disc_wbfs(
    copy_id: String,
    source_sha256: String,
    verify_files: bool,
    state: State<'_, AppState>,
) -> Result<Option<WbfsReviewDetails>, CommandError> {
    if !cfg!(any(target_os = "linux", target_os = "macos", windows)) {
        return Ok(None);
    }
    let review = state
        .library()
        .await?
        .inspect_selected_disc_wbfs(&copy_id, &source_sha256, verify_files)
        .await
        .map_err(CommandError::inventory)?;
    Ok(Some(WbfsReviewDetails {
        declared_bytes: review.declared_bytes.to_string(),
        contiguous_bytes: review.contiguous_bytes.to_string(),
        extent: review.extent,
        continuations: review
            .continuations
            .into_iter()
            .map(|part| WbfsContinuationDetails {
                relative_path: part.relative_path,
                reference: part.reference,
                verification: part.verification,
            })
            .collect(),
        continuation_verification_requested: review.continuation_verification_requested,
    }))
}

#[tauri::command]
#[specta::specta]
async fn review_library_disc_usb_extreme(
    copy_id: String,
    source_sha256: String,
    entry_number: Option<u16>,
    verify_files: bool,
    state: State<'_, AppState>,
) -> Result<Option<DiscUsbExtremeReview>, CommandError> {
    if !cfg!(any(target_os = "linux", target_os = "macos", windows)) {
        return Ok(None);
    }
    state
        .library()
        .await?
        .inspect_selected_disc_usb_extreme(
            &copy_id,
            &source_sha256,
            entry_number.map(usize::from),
            verify_files,
        )
        .await
        .map(Some)
        .map_err(CommandError::inventory)
}

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
struct PbpDiscDetails {
    disc_header_offsets: Vec<String>,
}

#[tauri::command]
#[specta::specta]
async fn review_library_disc_pbp(
    copy_id: String,
    source_sha256: String,
    state: State<'_, AppState>,
) -> Result<Option<PbpDiscDetails>, CommandError> {
    if !cfg!(any(target_os = "linux", target_os = "macos", windows)) {
        return Ok(None);
    }
    let review = state
        .library()
        .await?
        .inspect_selected_disc_pbp(&copy_id, &source_sha256)
        .await
        .map_err(CommandError::inventory)?;
    Ok(Some(PbpDiscDetails {
        disc_header_offsets: review
            .disc_header_offsets
            .into_iter()
            .map(|offset| offset.to_string())
            .collect(),
    }))
}

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
struct ChdHeaderDetails {
    version: u32,
    logical_bytes: String,
    hunk_bytes: u32,
    unit_bytes: u32,
    compression: Vec<String>,
    sha1: Option<String>,
    data_sha1: Option<String>,
    parent_sha1: Option<String>,
}

impl From<DiscChdHeader> for ChdHeaderDetails {
    fn from(header: DiscChdHeader) -> Self {
        Self {
            version: header.version,
            // The declared size can exceed JavaScript's exact integer range.
            logical_bytes: header.logical_bytes.to_string(),
            hunk_bytes: header.hunk_bytes,
            unit_bytes: header.unit_bytes,
            compression: header.compression,
            sha1: header.sha1,
            data_sha1: header.data_sha1,
            parent_sha1: header.parent_sha1,
        }
    }
}

#[tauri::command]
#[specta::specta]
async fn review_library_disc_chd(
    copy_id: String,
    source_sha256: String,
    state: State<'_, AppState>,
) -> Result<Option<ChdHeaderDetails>, CommandError> {
    if !cfg!(any(target_os = "linux", target_os = "macos", windows)) {
        return Ok(None);
    }
    let review = state
        .library()
        .await?
        .inspect_selected_disc_chd(&copy_id, &source_sha256)
        .await
        .map_err(CommandError::inventory)?;
    Ok(Some(review.header.into()))
}

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
struct ChdParentDetails {
    candidate_file_name: String,
    candidate_sha1: Option<String>,
    parent_match: DiscChdParentMatch,
}

#[tauri::command]
#[specta::specta]
async fn compare_library_disc_chd_parent(
    copy_id: String,
    source_sha256: String,
    candidate_path: String,
    state: State<'_, AppState>,
) -> Result<Option<ChdParentDetails>, CommandError> {
    if !cfg!(any(target_os = "linux", target_os = "macos", windows)) {
        return Ok(None);
    }
    let candidate = Path::new(&candidate_path);
    let review = state
        .library()
        .await?
        .compare_selected_disc_chd_parent(&copy_id, &source_sha256, candidate)
        .await
        .map_err(CommandError::inventory)?;
    Ok(Some(ChdParentDetails {
        candidate_file_name: candidate
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or(candidate_path),
        candidate_sha1: review.candidate.header.sha1,
        parent_match: review.parent_match,
    }))
}

#[tauri::command]
#[specta::specta]
async fn relink_cartridge(
    copy_id: String,
    source_sha256: String,
    path: String,
    state: State<'_, AppState>,
) -> Result<CopyRelink, CommandError> {
    state
        .library()
        .await?
        .relink_cartridge(&copy_id, &source_sha256, path.into())
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn get_ra_game_ownership(
    copy_id: String,
    system_id: u32,
    state: State<'_, AppState>,
) -> Result<RaGameOwnership, CommandError> {
    state
        .library()
        .await?
        .ra_game_ownership(&copy_id, system_id)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn get_ra_listing_matches(
    system_id: u32,
    ra_hash: String,
    page_size: u16,
    cursor: Option<String>,
    state: State<'_, AppState>,
) -> Result<RaListingMatchPage, CommandError> {
    state
        .location
        .ra_listing_matches(system_id, &ra_hash, page_size, cursor.as_deref())
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn get_ra_saved_game(
    game_id: u32,
    state: State<'_, AppState>,
) -> Result<Option<RaSavedGame>, CommandError> {
    state
        .library()
        .await?
        .ra_saved_game(game_id)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn get_ra_saved_game_progress(
    game_id: u32,
    state: State<'_, AppState>,
) -> Result<Option<RaSelectedGameProgress>, CommandError> {
    state
        .library()
        .await?
        .ra_saved_game_progress(game_id)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn refresh_ra_game_progress(
    game_id: u32,
    account_ulid: String,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    {
        let selected = state
            .library()
            .await?
            .ra_saved_game_progress(game_id)
            .await
            .map_err(CommandError::inventory)?;
        if !selected.is_some_and(|profile| profile.account_ulid == account_ulid) {
            return Err(CommandError::inventory(
                rabbitden_core::Error::InvalidRaAccountIdentifier(
                    "The selected RetroAchievements profile changed. Reload saved progress.",
                ),
            ));
        }
        state
            .location
            .refresh_ra_account_game_progress(&state.ra_web_api, &account_ulid, game_id)
            .await
            .map(|_| ())
            .map_err(|error| CommandError::progress_refresh(error, &state.location))
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = (game_id, account_ulid, state);
        Err(CommandError::inventory(
            rabbitden_core::Error::CredentialStoreUnavailable,
        ))
    }
}

#[tauri::command]
#[specta::specta]
async fn identify_ra_copy(
    copy_id: String,
    system_id: u32,
    state: State<'_, AppState>,
) -> Result<RaIdentification, CommandError> {
    state
        .library()
        .await?
        .identify_desktop_ra_copy(&copy_id, system_id)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn scan_library(
    root_path: String,
    state: State<'_, AppState>,
) -> Result<ScanReport, CommandError> {
    state
        .library()
        .await?
        .scan(root_path)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn refresh_root(
    root_id: String,
    state: State<'_, AppState>,
) -> Result<ScanReport, CommandError> {
    state
        .library()
        .await?
        .refresh_root(&root_id)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn review_desktop_folder_rebind(
    root_id: String,
    displayed_path: String,
    state: State<'_, AppState>,
) -> Result<RootRebindReview, CommandError> {
    state
        .library()
        .await?
        .review_root_rebind(&root_id, &displayed_path)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn rebind_desktop_folder(
    review: RootRebindReview,
    replacement: String,
    state: State<'_, AppState>,
) -> Result<ScanReport, CommandError> {
    if !capabilities().local_inventory {
        return Err(CommandError::Application {
            code: ErrorCode::FilesystemError,
            message: "This device does not support moving desktop folder locations.".into(),
            recording_code: None,
        });
    }
    state
        .library()
        .await?
        .rebind_reviewed_root(review, Path::new(&replacement))
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn reconcile_folders(
    state: State<'_, AppState>,
) -> Result<ReconciliationReport, CommandError> {
    if !capabilities().local_inventory {
        return Err(CommandError::Application {
            code: ErrorCode::FilesystemError,
            message: "This device does not support desktop folder scans.".into(),
            recording_code: None,
        });
    }
    state
        .library()
        .await?
        .reconcile_desktop_roots()
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn get_scan_activity(state: State<'_, AppState>) -> Result<ScanActivity, CommandError> {
    state
        .library()
        .await?
        .scan_activity()
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn get_scan_job_page(
    request: ScanJobPageRequest,
    state: State<'_, AppState>,
) -> Result<ScanJobPage, CommandError> {
    state
        .library()
        .await?
        .scan_job_page(request)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn get_scan_issues(
    request: ScanIssuePageRequest,
    state: State<'_, AppState>,
) -> Result<ScanIssuePage, CommandError> {
    state
        .library()
        .await?
        .scan_issues(request)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn cancel_scan(job_id: String, state: State<'_, AppState>) -> Result<ScanJob, CommandError> {
    state
        .library()
        .await?
        .cancel_scan(&job_id)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn retry_scan(
    job_id: String,
    state: State<'_, AppState>,
) -> Result<ScanReport, CommandError> {
    state
        .library()
        .await?
        .retry_scan(&job_id)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
fn get_capabilities() -> Capabilities {
    Capabilities {
        android_library: cfg!(all(target_os = "android", feature = "desktop-runtime")),
        patching: cartridge_patch::supported(),
        verified_nes_copy: cartridge_patch::supported(),
        verified_game_boy_copy: cartridge_patch::supported(),
        verified_super_nintendo_copy: cartridge_patch::supported(),
        verified_nintendo_64_copy: cartridge_patch::supported(),
        verified_mega_drive_copy: cartridge_patch::supported(),
        verified_master_system_and_game_gear_copy: cartridge_patch::supported(),
        verified_sega_32x_and_sg1000_copy: cartridge_patch::supported(),
        verified_atari_copy: cartridge_patch::supported(),
        verified_pocket_and_wonderswan_copy: cartridge_patch::supported(),
        verified_virtual_boy_and_pokemon_mini_copy: cartridge_patch::supported(),
        verified_nintendo_ds_copy: cartridge_patch::supported(),
        verified_dedicated_cartridge_copy: cartridge_patch::supported(),
        verified_famicom_disk_copy: cartridge_patch::supported(),
        ..capabilities()
    }
}

#[derive(Debug, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum RestoreDestination {
    Directory { path: String },
    Channel { channel: Channel },
}

impl RestoreDestination {
    fn target(&self) -> WorkspaceRestoreTarget<'_> {
        match self {
            Self::Directory { path } => WorkspaceRestoreTarget::Directory(Path::new(path)),
            Self::Channel { channel } => WorkspaceRestoreTarget::Channel(*channel),
        }
    }
}

#[tauri::command]
#[specta::specta]
async fn create_workspace_backup(
    destination: String,
    state: State<'_, AppState>,
) -> Result<WorkspaceBackup, CommandError> {
    state
        .location
        .backup_workspace(destination)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn preview_restore(
    backup_path: String,
    destination: RestoreDestination,
) -> Result<WorkspaceRestorePlan, CommandError> {
    preview_workspace_restore(backup_path, destination.target())
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn create_restore_destination_backup(
    destination: RestoreDestination,
    reviewed_database_path: String,
    output: String,
) -> Result<WorkspaceBackup, CommandError> {
    backup_restore_destination(destination.target(), &reviewed_database_path, output)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn restore_workspace(
    backup_path: String,
    destination: RestoreDestination,
    fingerprint: String,
) -> Result<WorkspaceRestorePlan, CommandError> {
    restore_workspace_backup(backup_path, destination.target(), &fingerprint)
        .await
        .map_err(CommandError::inventory)
}

#[derive(Deserialize, Type)]
#[serde(rename_all = "snake_case")]
enum WorkspaceChangeKind {
    Replace,
    Undo,
}

#[derive(Deserialize, Type)]
#[serde(rename_all = "camelCase")]
struct WorkspaceChangeRequest {
    kind: WorkspaceChangeKind,
    archive: String,
    current_backup: String,
    destination: RestoreDestination,
}

#[tauri::command]
#[specta::specta]
async fn review_workspace_change(
    request: WorkspaceChangeRequest,
) -> Result<WorkspaceReplacementReview, CommandError> {
    let target = request.destination.target();
    match request.kind {
        WorkspaceChangeKind::Replace => {
            preview_workspace_replacement(request.archive, request.current_backup, target).await
        }
        WorkspaceChangeKind::Undo => {
            preview_workspace_replacement_undo(request.archive, request.current_backup, target)
                .await
        }
    }
    .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn get_ra_saved_achievement_dates(
    game_id: u32,
    account_ulid: String,
    cursor: Option<String>,
    filter: RaAchievementProgressFilter,
    state: State<'_, AppState>,
) -> Result<RaAchievementProgressPage, CommandError> {
    let library = state.library().await?;
    let selected = library
        .selected_ra_account()
        .await
        .map_err(CommandError::inventory)?;
    if !selected.is_some_and(|profile| profile.account_ulid == account_ulid) {
        return Err(CommandError::inventory(
            rabbitden_core::Error::InvalidRaAccountIdentifier(
                "The selected RetroAchievements profile changed. Reload saved progress.",
            ),
        ));
    }
    library
        .ra_achievement_progress_page(&account_ulid, game_id, 10, filter, cursor.as_deref())
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn apply_workspace_change(
    request: WorkspaceChangeRequest,
    fingerprint: String,
) -> Result<WorkspaceReplacementReceipt, CommandError> {
    let target = request.destination.target();
    match request.kind {
        WorkspaceChangeKind::Replace => {
            replace_workspace(
                request.archive,
                request.current_backup,
                target,
                &fingerprint,
            )
            .await
        }
        WorkspaceChangeKind::Undo => {
            undo_workspace_replacement(
                request.archive,
                request.current_backup,
                target,
                &fingerprint,
            )
            .await
        }
    }
    .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn export_portable_folders(
    path: String,
    state: State<'_, AppState>,
) -> Result<PortableLibrary, CommandError> {
    state
        .location
        .export_portable_library(path)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn review_portable_folders(
    path: String,
    after: Option<String>,
    fingerprint: Option<String>,
) -> Result<PortableLibrary, CommandError> {
    inspect_portable_library(path, after.as_deref(), fingerprint.as_deref())
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn review_portable_copies(
    path: String,
    root: String,
    after: Option<String>,
    fingerprint: String,
) -> Result<PortableCopyPage, CommandError> {
    inspect_portable_copies(path, &root, after.as_deref(), Some(&fingerprint))
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn bind_portable_folder(
    path: String,
    root: String,
    directory: String,
    fingerprint: String,
    state: State<'_, AppState>,
) -> Result<PortableBinding, CommandError> {
    state
        .library()
        .await?
        .bind_portable_root(path, &root, directory, Some(&fingerprint))
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn check_retroarch_setup(
    executable: String,
    core: String,
    system: RetroArchSetupSystem,
) -> Result<RetroArchSetupCheck, CommandError> {
    rabbitden_core::check_retroarch_setup(executable.into(), core.into(), system)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn get_recent_retroarch_play(
    for_home: bool,
    state: State<'_, AppState>,
) -> Result<Option<RetroArchPlayTarget>, CommandError> {
    let supported = capabilities();
    let super_nintendo = for_home && supported.retroarch_super_nintendo_temporary_play;
    let game_boy_advance = supported.retroarch_game_boy_advance_temporary_play;
    let system = match retroarch_play_systems() {
        [] if !super_nintendo && !game_boy_advance => return Ok(None),
        [only] => Some(*only),
        _ => None,
    };
    let game_boy_color = supported.retroarch_game_boy_color_temporary_play;
    state
        .library()
        .await?
        .recent_retroarch_target(system, game_boy_color, super_nintendo, game_boy_advance)
        .await
        .map_err(CommandError::inventory)
}

fn retroarch_play_systems() -> &'static [RetroArchSystem] {
    let capabilities = capabilities();
    match (
        capabilities.emulator_launch,
        capabilities.retroarch_game_boy_play,
        capabilities.retroarch_nes_temporary_play,
    ) {
        (true, _, _) | (false, true, true) => {
            &[RetroArchSystem::GameBoy, RetroArchSystem::NesFamicom]
        }
        (false, true, false) => &[RetroArchSystem::GameBoy],
        (false, false, true) => &[RetroArchSystem::NesFamicom],
        (false, false, false) => &[],
    }
}

#[tauri::command]
#[specta::specta]
async fn get_game_retroarch_play_targets(
    game_id: u32,
    state: State<'_, AppState>,
) -> Result<Vec<RetroArchPlayTarget>, CommandError> {
    let systems = retroarch_play_systems();
    let supported = capabilities();
    let game_boy_color = supported.retroarch_game_boy_color_temporary_play;
    let super_nintendo = supported.retroarch_super_nintendo_temporary_play;
    let game_boy_advance = supported.retroarch_game_boy_advance_temporary_play;
    if systems.is_empty() && !game_boy_color && !super_nintendo && !game_boy_advance {
        return Ok(Vec::new());
    }
    state
        .library()
        .await?
        .game_retroarch_play_targets(
            game_id,
            systems,
            game_boy_color,
            super_nintendo,
            game_boy_advance,
        )
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn get_retroarch_files(
    state: State<'_, AppState>,
    system: RetroArchSetupSystem,
) -> Result<Option<SavedRetroArchSetup>, CommandError> {
    let LibraryLocation::Channel(channel) = state.location else {
        return Ok(None);
    };
    rabbitden_core::read_retroarch_setup(channel, system)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn save_retroarch_files(
    state: State<'_, AppState>,
    files: RetroArchFiles,
    system: RetroArchSetupSystem,
) -> Result<RetroArchSetupCheck, CommandError> {
    let LibraryLocation::Channel(channel) = state.location else {
        return Ok(RetroArchSetupCheck::unsupported());
    };
    rabbitden_core::save_retroarch_setup(channel, files, system)
        .await
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn get_retroarch_recovery_files(
    state: State<'_, AppState>,
    copy_id: String,
    source_sha256: String,
    kind: RetroArchRecoveryKind,
) -> Result<RetroArchRecoveryFiles, CommandError> {
    match state.location {
        LibraryLocation::Channel(channel) => rabbitden_core::read_retroarch_recovery_files(
            LibraryLocation::Channel(channel),
            copy_id,
            source_sha256,
            kind,
        )
        .await
        .map_err(CommandError::inventory),
        LibraryLocation::Explicit(_) => Ok(RetroArchRecoveryFiles::default()),
    }
}

#[tauri::command]
#[specta::specta]
async fn export_retroarch_recovery_file(
    state: State<'_, AppState>,
    copy_id: String,
    source_sha256: String,
    kind: RetroArchRecoveryKind,
    selected: String,
    destination: String,
) -> Result<Option<SaveFileExport>, CommandError> {
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    {
        let LibraryLocation::Channel(channel) = state.location else {
            return Ok(None);
        };
        rabbitden_core::export_retroarch_recovery_file(
            LibraryLocation::Channel(channel),
            copy_id,
            source_sha256,
            kind,
            selected.into(),
            destination.into(),
        )
        .await
        .map(Some)
        .map_err(CommandError::inventory)
    }
    #[cfg(not(all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    {
        let _ = (state, copy_id, source_sha256, kind, selected, destination);
        Ok(None)
    }
}

#[tauri::command]
#[specta::specta]
async fn keep_retroarch_recovery_file(
    state: State<'_, AppState>,
    copy_id: String,
    source_sha256: String,
    kind: RetroArchRecoveryKind,
    selected: String,
    record_sha256: String,
) -> Result<Option<rabbitden_core::SaveSnapshot>, CommandError> {
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    {
        let LibraryLocation::Channel(channel) = state.location else {
            return Ok(None);
        };
        state
            .library()
            .await?
            .keep_recovered_retroarch_file(
                Some(channel),
                copy_id,
                source_sha256,
                kind,
                selected.into(),
                record_sha256,
            )
            .await
            .map(Some)
            .map_err(CommandError::inventory)
    }
    #[cfg(not(all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    {
        let _ = (state, copy_id, source_sha256, kind, selected, record_sha256);
        Ok(None)
    }
}

#[tauri::command]
#[specta::specta]
async fn get_retroarch_save_history(
    state: State<'_, AppState>,
    copy_id: String,
    source_sha256: String,
    page_game_id: u32,
    ra_hash: String,
    before: Option<String>,
) -> Result<SaveSnapshotPage, CommandError> {
    let capabilities = capabilities();
    if !(capabilities.emulator_launch || capabilities.retroarch_game_boy_play)
        || !matches!(state.location, LibraryLocation::Channel(_))
    {
        return Ok(SaveSnapshotPage::default());
    }
    rabbitden_core::read_retroarch_save_history(
        state.library().await?,
        &copy_id,
        &source_sha256,
        page_game_id,
        &ra_hash,
        before.as_deref(),
    )
    .await
    .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn export_retroarch_save(
    state: State<'_, AppState>,
    copy_id: String,
    source_sha256: String,
    page_game_id: u32,
    ra_hash: String,
    snapshot_id: String,
    destination: String,
) -> Result<Option<SaveRestore>, CommandError> {
    let capabilities = capabilities();
    if !(capabilities.emulator_launch || capabilities.retroarch_game_boy_play)
        || !matches!(state.location, LibraryLocation::Channel(_))
    {
        return Ok(None);
    }
    rabbitden_core::export_retroarch_save(
        state.library().await?,
        &RetroArchPlayScope {
            copy_id,
            source_sha256,
            page_game_id,
        },
        &ra_hash,
        &snapshot_id,
        Path::new(&destination),
    )
    .await
    .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn export_retroarch_save_receipt(
    state: State<'_, AppState>,
    copy_id: String,
    source_sha256: String,
    page_game_id: u32,
    ra_hash: String,
    snapshot_id: String,
    destination: String,
) -> Result<Option<SaveFileExport>, CommandError> {
    let capabilities = capabilities();
    if !(capabilities.emulator_launch || capabilities.retroarch_game_boy_play)
        || !matches!(state.location, LibraryLocation::Channel(_))
    {
        return Ok(None);
    }
    rabbitden_core::export_retroarch_save_receipt(
        state.library().await?,
        &RetroArchPlayScope {
            copy_id,
            source_sha256,
            page_game_id,
        },
        &ra_hash,
        &snapshot_id,
        Path::new(&destination),
    )
    .await
    .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn compare_retroarch_save(
    state: State<'_, AppState>,
    copy_id: String,
    source_sha256: String,
    page_game_id: u32,
    ra_hash: String,
    snapshot_id: String,
    path: String,
) -> Result<Option<SaveComparison>, CommandError> {
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    {
        if !matches!(state.location, LibraryLocation::Channel(_)) {
            return Ok(None);
        }
        state
            .library()
            .await?
            .compare_retroarch_save(
                &snapshot_id,
                &RetroArchPlayScope {
                    copy_id,
                    source_sha256,
                    page_game_id,
                },
                &ra_hash,
                Path::new(&path),
            )
            .await
            .map(Some)
            .map_err(CommandError::inventory)
    }
    #[cfg(not(all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    {
        let _ = (
            state,
            copy_id,
            source_sha256,
            page_game_id,
            ra_hash,
            snapshot_id,
            path,
        );
        Ok(None)
    }
}

#[derive(Deserialize, Type)]
#[serde(rename_all = "camelCase")]
struct RetroArchPlayRequest {
    copy_id: String,
    source_sha256: String,
    page_game_id: u32,
    session: RetroArchSession,
    input_snapshot_id: Option<String>,
    reviewed_snapshot_sha256: Option<String>,
    reviewed_setup: RetroArchFiles,
    system: RetroArchSetupSystem,
    expected_owner_game_id: Option<u32>,
    #[serde(default)]
    require_unowned: bool,
    raw_listing_capture_sha256: Option<String>,
}

fn retroarch_play_available(system: RetroArchSystem) -> bool {
    let capabilities = capabilities();
    capabilities.emulator_launch
        || match system {
            RetroArchSystem::GameBoy => capabilities.retroarch_game_boy_play,
            RetroArchSystem::NesFamicom => capabilities.retroarch_nes_temporary_play,
        }
}

#[tauri::command]
#[specta::specta]
async fn play_retroarch(
    state: State<'_, AppState>,
    request: RetroArchPlayRequest,
) -> Result<RetroArchPlayResult, CommandError> {
    let RetroArchPlayRequest {
        copy_id,
        source_sha256,
        page_game_id,
        session,
        input_snapshot_id,
        reviewed_snapshot_sha256,
        reviewed_setup,
        system,
        expected_owner_game_id,
        require_unowned,
        raw_listing_capture_sha256,
    } = request;
    let LibraryLocation::Channel(channel) = state.location else {
        return Ok(RetroArchPlayResult::UnsupportedPlatform);
    };
    let scope = RetroArchPlayScope {
        copy_id,
        source_sha256,
        page_game_id,
    };
    let Some(system) = system.standard() else {
        #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
        if let (Some(cartridge), Some(capture)) =
            (system.raw(), raw_listing_capture_sha256.as_deref())
        {
            return rabbitden_core::play_saved_raw_cartridge(
                state.library().await?,
                channel,
                &state.retroarch_play,
                &scope,
                cartridge,
                rabbitden_core::SavedRawCartridgePlay {
                    listing_capture_sha256: capture,
                    session,
                    input_snapshot_id: input_snapshot_id.as_deref(),
                    reviewed_snapshot_sha256: reviewed_snapshot_sha256.as_deref(),
                    reviewed_setup: &reviewed_setup,
                    expected_owner_game_id,
                    require_unowned,
                },
            )
            .await
            .map_err(CommandError::inventory);
        }
        return Ok(RetroArchPlayResult::UnsupportedPlatform);
    };
    let play = rabbitden_core::SavedRetroArchPlay {
        system,
        session,
        input_snapshot_id: input_snapshot_id.as_deref(),
        reviewed_snapshot_sha256: reviewed_snapshot_sha256.as_deref(),
        reviewed_setup: &reviewed_setup,
        expected_owner_game_id,
        require_unowned,
    };
    if let Some(capture) = raw_listing_capture_sha256 {
        let supported_session = match session {
            RetroArchSession::TemporaryPlay => input_snapshot_id.is_none(),
            RetroArchSession::RecordLocalSave | RetroArchSession::RecordCheckpoint => true,
            RetroArchSession::HeadlessProbe | RetroArchSession::TrackedCasual => false,
        };
        if !capabilities().retroarch_game_boy_color_temporary_play
            || !matches!(system, RetroArchSystem::GameBoy)
            || !supported_session
        {
            return Ok(RetroArchPlayResult::UnsupportedPlatform);
        }
        return rabbitden_core::play_saved_retroarch_game_boy_color(
            state.library().await?,
            channel,
            &state.retroarch_play,
            &scope,
            &capture,
            play,
        )
        .await
        .map_err(CommandError::inventory);
    }
    if !retroarch_play_available(system) {
        return Ok(RetroArchPlayResult::UnsupportedPlatform);
    }
    rabbitden_core::play_saved_retroarch(
        state.library().await?,
        channel,
        &state.retroarch_play,
        &scope,
        play,
    )
    .await
    .map_err(CommandError::inventory)
}

#[derive(Deserialize, Type)]
#[serde(rename_all = "camelCase")]
struct RetroArchCheckpointRequest {
    copy_id: String,
    source_sha256: String,
    page_game_id: u32,
    ra_hash: String,
    system: RetroArchSetupSystem,
    game_boy_color: bool,
    reviewed_id: Option<String>,
}

#[tauri::command]
#[specta::specta]
async fn get_retroarch_checkpoint(
    state: State<'_, AppState>,
    request: RetroArchCheckpointRequest,
) -> Result<Option<rabbitden_core::SaveSnapshot>, CommandError> {
    let RetroArchCheckpointRequest {
        copy_id,
        source_sha256,
        page_game_id,
        ra_hash,
        system,
        game_boy_color,
        reviewed_id,
    } = request;
    let scope = RetroArchPlayScope {
        copy_id,
        source_sha256,
        page_game_id,
    };
    let Some(standard) = system.standard() else {
        #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
        if let Some(cartridge) = system.raw()
            && !game_boy_color
        {
            return rabbitden_core::read_raw_retroarch_checkpoint(
                state.library().await?,
                &scope,
                &ra_hash,
                cartridge,
                reviewed_id.as_deref(),
            )
            .await
            .map_err(CommandError::inventory);
        }
        return Ok(None);
    };
    if game_boy_color {
        if !(capabilities().retroarch_game_boy_color_temporary_play
            && matches!(standard, RetroArchSystem::GameBoy))
        {
            return Ok(None);
        }
        return rabbitden_core::read_retroarch_game_boy_color_checkpoint(
            state.library().await?,
            &scope,
            &ra_hash,
            reviewed_id.as_deref(),
        )
        .await
        .map_err(CommandError::inventory);
    }
    if !retroarch_play_available(standard) {
        return Ok(None);
    }
    rabbitden_core::read_retroarch_checkpoint(
        state.library().await?,
        &scope,
        &ra_hash,
        standard,
        reviewed_id.as_deref(),
    )
    .await
    .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn get_retroarch_activity(
    state: State<'_, AppState>,
) -> Result<rabbitden_core::RetroArchActivity, CommandError> {
    Ok(state.retroarch_play.activity())
}

#[tauri::command]
#[specta::specta]
async fn get_retroarch_active_window(
    state: State<'_, AppState>,
    copy_id: String,
    source_sha256: String,
    page_game_id: u32,
) -> Result<Option<u32>, CommandError> {
    state
        .retroarch_play
        .active_window(&RetroArchPlayScope {
            copy_id,
            source_sha256,
            page_game_id,
        })
        .map_err(CommandError::inventory)
}

#[tauri::command]
#[specta::specta]
async fn return_to_retroarch_window(
    state: State<'_, AppState>,
    copy_id: String,
    source_sha256: String,
    page_game_id: u32,
    session_id: u32,
) -> Result<RetroArchWindowReturn, CommandError> {
    state
        .retroarch_play
        .return_to_window(
            &RetroArchPlayScope {
                copy_id,
                source_sha256,
                page_game_id,
            },
            session_id,
        )
        .map_err(CommandError::inventory)
}

/// One command registry owns both native dispatch and generated IPC bindings.
pub fn command_builder<R: tauri::Runtime>() -> tauri_specta::Builder<R> {
    tauri_specta::Builder::new()
        .commands(tauri_specta::collect_commands![
            get_library_overview,
            get_library_page,
            review_library_disc_playlist,
            export_reviewed_disc_playlist,
            verify_library_disc_playlist_tracks,
            review_library_cue_sheet,
            review_library_disc_gdi,
            review_library_disc_chd,
            compare_library_disc_chd_parent,
            review_library_disc_toc,
            review_library_disc_ccd,
            review_library_disc_mds,
            review_library_disc_wbfs,
            review_library_disc_usb_extreme,
            review_library_disc_pbp,
            relink_cartridge,
            android_library::get_android_folders,
            android_library::check_android_folder_access,
            android_library::get_android_files,
            android_library::check_android_nes,
            android_library::check_android_psp_homebrew,
            android_library::import_android_ra_hash_page,
            android_library::export_android_nes_copy,
            android_library::export_android_psp_copy,
            android_library::open_android_psp_in_ppsspp,
            android_library::get_android_nes_check,
            android_library::pick_android_folder,
            android_library::rescan_android_folder,
            android_library::reconnect_android_folder,
            ra_public_catalog::get_ra_public_catalog_systems,
            ra_public_catalog::get_ra_public_catalog_page,
            ra_public_catalog::get_ra_public_catalog_comparison,
            ra_public_catalog::draw_ra_public_catalog_game,
            ra_public_catalog::import_saved_ra_public_catalog,
            ra_public_catalog::review_saved_ra_hash_page,
            ra_public_catalog::import_saved_ra_hash_page,
            ra_library_games::get_ra_home_game_choice,
            ra_library_games::set_ra_home_game_choice,
            ra_library_games::get_saved_library_games,
            ra_library_games::import_saved_library_game,
            ra_library_games::get_saved_library_game_membership,
            ra_library_games::import_reviewed_saved_library_game,
            ra_library_games::inspect_saved_game_credits,
            ra_library_games::remove_saved_library_game,
            ra_library_games::undo_saved_library_game_removal,
            get_ra_game_ownership,
            get_ra_listing_matches,
            get_ra_saved_game,
            get_ra_saved_game_progress,
            get_ra_saved_achievement_dates,
            refresh_ra_game_progress,
            ra_sets::get_ra_game_sets,
            ra_sets::get_ra_saved_game_set_progress,
            ra_checklist::preview_ra_checklist_link,
            ra_checklist::check_ra_checklist_saved_routes,
            ra_checklist_adoption::adopt_ra_game_checklist,
            ra_checklist_adoption::get_ra_shelf_checklist_source,
            ra_checklist_adoption::export_ra_shelf_checklist_reference,
            ra_checklist_adoption::compare_ra_shelf_checklist_revision,
            ra_checklist_adoption::adopt_ra_shelf_checklist_revision,
            ra_sets::refresh_ra_game_sets,
            ra_sets::get_ra_saved_set_advisories,
            ra_sets::get_ra_saved_artwork_advisories,
            ra_player_goal::get_ra_player_goal,
            ra_library_shelves::get_manual_shelves,
            ra_library_shelves::get_manual_shelf_games,
            ra_smart_library_shelves::get_smart_shelves,
            ra_smart_library_shelves::get_smart_shelf_matches,
            ra_smart_library_shelves::create_smart_shelf,
            ra_smart_library_shelves::edit_smart_shelf,
            ra_smart_library_shelves::preview_smart_shelf_rule,
            ra_library_shelves::create_manual_shelf,
            ra_library_shelves::add_manual_shelf_game,
            ra_library_shelves::remove_manual_shelf_game,
            ra_library_shelves::undo_manual_shelf_game_removal,
            ra_library_shelves::move_manual_shelf_game,
            ra_library_shelves::restore_manual_shelf,
            ra_library_shelves::archive_manual_shelf,
            ra_library_shelves::rename_manual_shelf,
            ra_library_shelves::get_manual_shelf_notes,
            ra_library_shelves::save_manual_shelf_notes,
            ra_player_goal::get_ra_player_goal_page,
            ra_player_goal::get_ra_player_goal_assessment,
            ra_player_goal::save_ra_player_goal,
            ra_player_goal::clear_ra_player_goal,
            ra_game_wrap_ups::get_ra_game_wrap_ups,
            ra_game_wrap_ups::get_ra_game_wrap_up,
            ra_game_wrap_ups::save_ra_game_wrap_up,
            ra_working_on::get_ra_working_on_page,
            ra_working_on::remove_ra_working_on,
            ra_working_on::move_ra_working_on,
            ra_working_on::add_ra_working_on,
            ra_working_on::get_ra_working_on_note,
            ra_working_on::save_ra_working_on_note,
            ra_account::get_selected_ra_profile,
            ra_account::find_ra_profile,
            ra_account::select_ra_profile,
            ra_credentials::get_ra_credential_status,
            ra_credentials::store_ra_web_api_key,
            ra_credentials::remove_ra_web_api_key,
            ra_credentials::get_tracked_retroarch_status,
            ra_credentials::set_up_tracked_retroarch,
            ra_credentials::remove_tracked_retroarch,
            ra_launch_mode::get_launch_mode_preference,
            ra_launch_mode::save_launch_mode_preference,
            notification_profiles::get_notification_profile_view,
            notification_profiles::get_notification_profiles,
            notification_profiles::get_notification_presets,
            notification_profiles::replace_notification_profile,
            blind_mode::get_blind_mode,
            blind_mode::set_blind_mode,
            memories::get_memories,
            memories::get_memory,
            memories::add_memory,
            memories::edit_memory,
            memories::remove_memory,
            memories::export_memory_image,
            identify_ra_copy,
            cartridge_patch::verify_prepared_copy_receipt,
            cartridge_patch::open_prepared_copy_receipt,
            cartridge_patch::get_prepared_copy_history,
            cartridge_patch::get_saved_prepared_copy_status,
            cartridge_patch::relink_saved_prepared_copy,
            cartridge_patch::open_saved_prepared_copy,
            cartridge_patch::rebuild_saved_prepared_copy,
            cartridge_patch::review_catalog_patch,
            cartridge_patch::save_reviewed_catalog_patch,
            cartridge_patch::open_prepared_catalog_copy,
            cartridge_patch::review_nes_patch,
            cartridge_patch::save_reviewed_nes_patch,
            cartridge_patch::save_verified_nes_copy,
            cartridge_patch::save_verified_game_boy_copy,
            cartridge_patch::save_verified_game_boy_color_copy,
            cartridge_patch::save_verified_game_boy_advance_copy,
            cartridge_patch::save_verified_super_nintendo_copy,
            cartridge_patch::save_verified_nintendo_64_copy,
            cartridge_patch::save_verified_mega_drive_copy,
            cartridge_patch::save_verified_master_system_or_game_gear_copy,
            cartridge_patch::save_verified_sega_32x_or_sg1000_copy,
            cartridge_patch::save_verified_atari_copy,
            cartridge_patch::save_verified_pocket_or_wonderswan_copy,
            cartridge_patch::save_verified_virtual_boy_or_pokemon_mini_copy,
            cartridge_patch::save_verified_nintendo_ds_copy,
            cartridge_patch::save_verified_dedicated_cartridge_copy,
            cartridge_patch::export_prepared_copy_receipt,
            cartridge_patch::save_verified_famicom_disk_copy,
            ppsspp_play::get_ppsspp_package_path,
            ppsspp_play::save_ppsspp_package_path,
            ppsspp_play::check_psp_homebrew,
            ppsspp_play::play_psp_homebrew,
            scan_library,
            refresh_root,
            folder_watch::get_folder_watch,
            folder_watch::start_folder_watch,
            folder_watch::stop_folder_watch,
            review_desktop_folder_rebind,
            rebind_desktop_folder,
            reconcile_folders,
            get_scan_activity,
            get_scan_job_page,
            get_scan_issues,
            cancel_scan,
            retry_scan,
            create_workspace_backup,
            workspace_diagnostics::preview_workspace_diagnostics,
            workspace_diagnostics::export_workspace_diagnostics,
            save_handoff::verify_save_handoff,
            save_handoff::keep_save_handoff_copy,
            manual_save::snapshot_selected_save,
            manual_save::get_save_history,
            manual_save::get_save_history_selection,
            manual_save::compare_save_history,
            manual_save::get_manual_save_snapshots,
            manual_save::export_manual_save_snapshot,
            create_restore_destination_backup,
            preview_restore,
            restore_workspace,
            review_workspace_change,
            apply_workspace_change,
            export_portable_folders,
            review_portable_folders,
            review_portable_copies,
            bind_portable_folder,
            check_retroarch_setup,
            get_recent_retroarch_play,
            get_game_retroarch_play_targets,
            get_retroarch_files,
            save_retroarch_files,
            get_retroarch_recovery_files,
            export_retroarch_recovery_file,
            keep_retroarch_recovery_file,
            get_retroarch_save_history,
            compare_retroarch_save,
            export_retroarch_save,
            export_retroarch_save_receipt,
            cartridge_save_handoff::review_cartridge_save_handoff,
            cartridge_save_handoff::keep_cartridge_save_handoff,
            play_retroarch,
            get_retroarch_checkpoint,
            get_retroarch_activity,
            get_retroarch_active_window,
            return_to_retroarch_window,
            get_capabilities
        ])
        .events(tauri_specta::collect_events![ScanProgressChanged])
        .error_handling(tauri_specta::ErrorHandlingMode::Result)
}

#[cfg(feature = "desktop-runtime")]
#[cfg_attr(target_os = "android", tauri::mobile_entry_point)]
#[expect(
    clippy::expect_used,
    reason = "An invalid application identity or failed native initialization prevents startup"
)]
pub fn run() {
    let context = tauri::generate_context!();
    let channel = Channel::from_application_id(&context.config().identifier)
        .expect("The package identifier does not select a RAbbitDen channel");
    if !cfg!(target_os = "android") {
        channel
            .validate_namespace()
            .expect("RAbbitDen could not validate the default channel namespace");
    }
    let commands = command_builder::<tauri::Wry>();
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(commands.invoke_handler());
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    let builder =
        builder.register_asynchronous_uri_scheme_protocol("raden-icon", cached_game_icon::respond);
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    let builder = builder
        .register_asynchronous_uri_scheme_protocol("raden-memory", memories::scheme::respond);
    #[cfg(target_os = "android")]
    let builder = builder.plugin(tauri_plugin_android_library::init());
    let builder = builder.setup(move |app| {
        commands.mount_events(app);
        let location = if cfg!(target_os = "android") {
            LibraryLocation::Explicit(app.path().app_local_data_dir()?.join("library.sqlite3"))
        } else {
            LibraryLocation::Channel(channel)
        };
        manage_library(app, location);
        Ok(())
    });
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    builder
        .build(context)
        .expect("RAbbitDen could not initialize its native window")
        .run(|app, event| {
            if let tauri::RunEvent::ExitRequested { api, code, .. } = event {
                let state = app.state::<AppState>();
                let retroarch_cleanup = state.retroarch_play.shutdown();
                let ppsspp_cleanup = state.ppsspp_play.shutdown();
                if retroarch_cleanup.is_some() || ppsspp_cleanup.is_some() {
                    api.prevent_exit();
                    let app = app.clone();
                    tauri::async_runtime::spawn(async move {
                        if let Some(cleanup) = retroarch_cleanup {
                            cleanup.await;
                        }
                        if let Some(cleanup) = ppsspp_cleanup {
                            cleanup.await;
                        }
                        app.exit(code.unwrap_or_default());
                    });
                }
            }
        });
    #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
    builder
        .run(context)
        .expect("RAbbitDen could not initialize its native window");
}

#[cfg(all(test, feature = "bindings"))]
mod tests;

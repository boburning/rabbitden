//! The shared local application core. No emulator, GUI, or RA network dependency.
//!
//! SHA-256 is a local file fingerprint, never an RA identification hash.

mod backup;
mod channel;
#[cfg(feature = "desktop-notifications")]
mod desktop_notifications;
mod diagnostics;
mod emulators;
mod error;
pub mod fingerprint;
#[cfg(feature = "ra-web-api")]
mod game_artwork;
mod inventory;
mod issues;
mod jobs;
mod manual_unlock_draft;
mod model;
mod paths;
mod ra_checklist;
#[cfg(feature = "native-credentials")]
pub mod ra_credentials;
#[cfg(feature = "ra-web-api")]
mod ra_web_api;
mod restore;
mod scan;
mod scanner;
mod schema;
pub mod storage;
mod store;
mod transfer;

pub use backup::inspect_workspace_backup;
pub use channel::{Channel, ChannelDirectories, LibraryLocation};
#[cfg(feature = "desktop-notifications")]
pub use desktop_notifications::{DesktopNotifications, DesktopWatchTrigger};
pub use diagnostics::{DiagnosticPreview, DiagnosticSelection};
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub use emulators::retroarch::checkpoint_retroarch_super_nintendo;
#[cfg(any(target_os = "linux", all(windows, target_arch = "x86_64")))]
pub use emulators::retroarch::play_retroarch_game_boy;
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub use emulators::retroarch::play_retroarch_game_boy_color;
#[cfg(all(windows, target_arch = "x86_64", feature = "ra-web-api"))]
pub use emulators::retroarch::play_retroarch_game_boy_tracked;
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub use emulators::retroarch::play_retroarch_super_nintendo;
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub use emulators::retroarch::{
    RawCartridge, checkpoint_retroarch_game_boy_advance, play_retroarch_game_boy_advance,
};
#[cfg(any(target_os = "linux", windows))]
pub use emulators::retroarch::{RetroArchProbe, run_retroarch_probe, run_retroarch_session};
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub use emulators::retroarch_recovery::export_retroarch_recovery_file;
pub use emulators::retroarch_recovery::{
    RetroArchRecoveryFile, RetroArchRecoveryFiles, RetroArchRecoveryKind,
    read_retroarch_recovery_files,
};
pub use emulators::retroarch_session::{
    RetroArchPlayResult, RetroArchProbePatch, RetroArchSaveCapture, RetroArchSelection,
    RetroArchSession, RetroArchSessionReceipt, RetroArchSessionResult, SavedRetroArchPlay,
    export_retroarch_save, export_retroarch_save_receipt, play_saved_retroarch,
    play_saved_retroarch_game_boy_color, read_retroarch_checkpoint,
    read_retroarch_game_boy_color_checkpoint, read_retroarch_save_history,
};
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub use emulators::retroarch_session::{
    SavedRawCartridgePlay, play_saved_raw_cartridge, read_raw_retroarch_checkpoint,
};
pub use emulators::retroarch_tracking::{
    TrackedGameLoad, TrackedGameState, TrackedObservation, TrackedSignInState,
};
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub use emulators::{ActiveLinuxPlay, play_managed_ppsspp_homebrew};
pub use emulators::{
    ActiveRetroArchPlay, ActiveRetroArchRequest, RetroArchActivity, RetroArchPlayScope,
    RetroArchWindowReturn,
};
pub use emulators::{
    LibretroCoreDeclaration, RetroArchBuild, RetroArchFiles, RetroArchInstallation, RetroArchSetup,
    RetroArchSetupCheck, RetroArchSetupSystem, RetroArchSystem, SavedRetroArchSetup,
    check_retroarch_setup, inspect_retroarch, read_retroarch_setup, save_retroarch_setup,
};
pub use emulators::{PpssppBuildProfile, inspect_ppsspp_appimage, inspect_ppsspp_portable};
#[cfg(all(any(target_os = "linux", windows), target_arch = "x86_64"))]
pub use emulators::{PpssppPlayReceipt, PpssppSessionResult, play_ppsspp_homebrew};
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub use emulators::{read_ppsspp_appimage, save_ppsspp_appimage};
#[cfg(all(windows, target_arch = "x86_64"))]
pub use emulators::{read_ppsspp_archive, save_ppsspp_archive};
pub use error::{Error, ErrorCode, RaWebApiFailure, Result};
#[cfg(feature = "ra-web-api")]
pub use game_artwork::{GameIcon, GameIconMode, GameIconState};
pub use manual_unlock_draft::{
    ManualUnlockAchievementType, ManualUnlockCause, ManualUnlockDraft, ManualUnlockInput,
    MissingManualUnlockDetail, prepare_manual_unlock_draft,
};
pub use model::*;
pub use paths::display_path;
#[cfg(feature = "ra-public-html")]
pub use ra_checklist::{
    RaAchievementChecklistSetEvidence, RaAchievementChecklistSetReview,
    preview_ra_achievement_checklist_in_saved_set,
};
pub use ra_checklist::{
    RaAchievementChecklistSetMatches, RaChecklistGroup, RaChecklistKind, RaChecklistPreview,
    RaChecklistReference, RaSavedAchievementChecklistSetEvidence,
    RaSavedAchievementChecklistSetReview, export_ra_checklist_link, preview_ra_checklist,
};
#[cfg(feature = "ra-web-api")]
pub use ra_web_api::RaWebApi;
pub use restore::{
    WorkspaceReplacementReceipt, WorkspaceReplacementReview, WorkspaceRestoreTarget,
    backup_restore_destination, preview_workspace_replacement, preview_workspace_replacement_undo,
    preview_workspace_restore, replace_workspace, restore_workspace_backup,
    undo_workspace_replacement,
};
pub use scan::RootRebindReview;
pub use store::CopyRelink;
pub use store::RaBatchIpsPatch;
#[cfg(feature = "ra-public-html")]
pub use store::RaPublicCatalogImport;
#[cfg(feature = "ra-public-html")]
pub use store::RaPublicSetRouteImport;
pub use store::{
    AndroidInventoryFile, AndroidInventoryFolder, AndroidInventoryPage, AndroidPreparedCartridge,
    AndroidRaPreparation, AndroidTreeAddress, ArchiveReadError, ArchiveReadLimitOverrides,
    ArchiveReadLimits, ArchiveResource, CartridgeSaveHandoffReview, DesktopWatchRoot,
    DiscMemberVerification, DiscPlaylistInventory, DiscPlaylistMember, DiscPlaylistReview,
    DiscReference, LaunchModePreference, Library, PlayMode, PracticeAttempt, PracticeAttemptPage,
    PracticePlan, PracticePlanPage, PracticePlanSummary, PreparedAndroidRaCheck,
    PreparedAndroidRaOutput, RaAccountGameProgress, RaAccountProfile, RaAchievementProgress,
    RaAchievementProgressEntry, RaAchievementProgressFilter, RaAchievementProgressPage,
    RaAchievementProgressPageState, RaAchievementProgressSource, RaAchievementProgressState,
    RaAchievementType, RaCaptureImport, RaCatalogPatchReview, RaCatalogPatchReviewResult,
    RaCatalogSourceKind, RaCopyGameSets, RaEffectiveSubsetChoice, RaGameIndexImport, RaGameOwner,
    RaGameOwnership, RaGameSet, RaGameSets, RaHashProbe, RaHashStatus, RaIdentification,
    RaIdentity, RaIdentityFolderEntry, RaIdentityFolderPage, RaIdentityState, RaListingMatch,
    RaListingMatchPage, RaLocalNesPatchFormat, RaNesPatchResult, RaNesPatchReview, RaObservation,
    RaOfficialAward, RaOfficialAwardKind, RaOwnerState, RaPatchListing, RaPatchReference,
    RaPlayerGoal, RaPlayerGoalClear, RaPlayerGoalKind, RaPlayerGoalPage, RaPlayerGoalPageEntry,
    RaPlayerGoalSave, RaPreparation, RaPreparationBatch, RaPreparationBatchItem,
    RaPreparationBatchOutcome, RaPreparationBatchRequest, RaPreparedCopy,
    RaPreparedCopyHistoryCursor, RaPreparedCopyHistoryItem, RaPreparedCopyHistoryPage,
    RaPreparedCopyOpen, RaPreparedCopyOpenRequest, RaPreparedCopyRecovery,
    RaPreparedCopyRecoveryInput, RaPreparedPatch, RaPreparedReceiptExport, RaPreparedVerification,
    RaPreparedVerificationState, RaRankTracking, RaSavedCopySetProgress,
    RaSavedCopySetProgressState, RaSavedGame, RaSavedGameSetProgress,
    RaSavedGameSetProgressCatalog, RaSavedGameSource, RaSavedPreparedCopyRegistration,
    RaSavedPreparedCopyStatus, RaSavedPreparedRelink, RaSavedSetProgress,
    RaSavedSetProgressEvidence, RaSavedSetProgressGap, RaSavedSetProgressState,
    RaSelectedGameProgress, RaSetKind, RaSubsetChoice, RaSubsetChoiceSource, RaSubsetDefault,
    RaSubsetPreference, RaSupportedFile, RaSupportedFileImport, RaSupportedFileSource,
    RaSupportedFiles, RetroArchSaveContext, SaveComparison, SaveFileExport, SaveHandoffOrigin,
    SaveHistoryCopyState, SaveHistoryEntry, SaveHistoryPage, SaveHistorySelection, SaveRestore,
    SaveSnapshot, SaveSnapshotComparison, SaveSnapshotPage, copy_restored_save,
    copy_reviewed_restored_save, verify_prepared_copy_with_limit_overrides, verify_restored_save,
};
pub use store::{AndroidNesCheck, AndroidRaHashPageImport, PreparedAndroidNesCheck};
pub use store::{AndroidPspHomebrewCheck, PreparedAndroidPspHomebrewCheck};
pub use store::{
    BlindMode, EffectiveNotificationChoice, EffectiveNotificationProfile, MAX_MEMORY_IMAGE_BYTES,
    Memory, MemoryFields, MemoryFilter, MemoryImage, MemoryImageChange, MemoryImageExport,
    MemoryPage, MemoryRecap, MemoryRecapExport, MemoryRecapSelection, MemorySummary,
    NotificationChoiceChange, NotificationChoiceSource, NotificationChoices, NotificationPlacement,
    NotificationPreset, NotificationPresetChoices, NotificationProfile, NotificationProfileChange,
    NotificationProfilePage, NotificationProfileSave, NotificationProfileView, NotificationScope,
    NotificationScopeKind, NotificationSize, NotificationText, notification_presets,
};
pub use store::{
    DiscCcdFile, DiscCcdReview, DiscCcdSidecar, DiscChdHeader, DiscChdParentMatch,
    DiscChdParentReview, DiscChdReview, DiscCueFile, DiscCueIndex, DiscCueReview, DiscCueTrack,
    DiscCueTrackIssue, DiscGdiInventoryTrack, DiscGdiReview, DiscGdiTrack, DiscGdiTrackExtent,
    DiscMdsFile, DiscMdsReview, DiscPbpReview, DiscPlaylistCopy, DiscPlaylistExport,
    DiscPlaylistExportMember, DiscPlaylistTrackReview, DiscTocFile, DiscTocReview,
    DiscTocSourceIssue, DiscTocTrack, DiscUsbExtremeEntry, DiscUsbExtremeEntryStatus,
    DiscUsbExtremeMedia, DiscUsbExtremePart, DiscUsbExtremeReview, DiscUsbExtremeSelection,
    DiscWbfsExtent, DiscWbfsPart, DiscWbfsReview, PspHomebrewInspection,
};
pub use store::{
    LastRetroArchPlay, RetroArchFrontendReport, RetroArchFrontendReportInput, RetroArchPlayTarget,
    RetroArchPlayTargetSystem, RetroArchSupportContext, RetroArchSupportListing,
};
#[cfg(feature = "ra-public-html")]
pub use store::{PreparedAndroidRaHashPage, RaRawCopyMatch, RaRawCopyMatchPage};
#[cfg(feature = "ra-public-html")]
pub use store::{
    RaAdoptedChecklistContents, RaAdoptedChecklistEntry, RaAdoptedChecklistGroup,
    RaAdoptedChecklistSet, RaAdoptedGameChecklist, RaChecklistReadingReference,
    RaChecklistSourcePage, RaGameChecklistComparison, RaGameChecklistRevisionAdoption,
};
#[cfg(feature = "ra-web-api")]
pub use store::{
    RaBatchCatalogPatch, RaPatchArchiveReceipt, RaPatchDownload, RaPatchTransferFailure,
    RaPreparedPatchCatalog, TrackedRetroArchSetup,
};
pub use store::{
    RaCatalogAchievementFilter, RaPublicCatalogBrowsePage, RaPublicCatalogComparison,
    RaPublicCatalogComparisonEntry, RaPublicCatalogPage, RaPublicCatalogRequest,
    RaPublicCatalogSummary, RaPublicCatalogSystem, RaPublicCatalogSystems, RaSavedPublicCatalog,
};
pub use store::{
    RaChecklistPageSetRoute, RaChecklistPageSetRouteStatus, RaChecklistSavedSetRoute, RaGameWrapUp,
    RaGameWrapUpPage, RaGameWrapUpReceipt, RaGameWrapUpSummary, RaPublicAchievementGroup,
    RaPublicAchievementGroups, RaPublicGameAdvisory, RaPublicGameAdvisoryKind,
    RaPublicGameSetMembership, RaPublicSetRoutePage, RaSavedArtworkAdvisory,
    RaSavedPublicSetAchievements, RaSavedPublicSetAdvisories, RaSavedPublicSetGroups,
    RaSavedPublicSetRoute, RaWorkingOnAdd, RaWorkingOnEntry, RaWorkingOnMove,
    RaWorkingOnMoveDirection, RaWorkingOnNoteSave, RaWorkingOnPage,
};
pub use store::{
    RaHashPageEvidence, RaHashPageImportGuard, RaHashPageRawCopyMatches, RaHashPageReview,
    RaSupportedHash, RaSupportedHashChange,
};
#[cfg(feature = "ra-public-html")]
pub use store::{RaLibraryGameMembership, RaLibraryGamePage, RaLibraryGameUndo};
pub use store::{
    RaLibraryShelf, RaLibraryShelfGame, RaLibraryShelfGameMove, RaLibraryShelfGamePage,
    RaLibraryShelfMoveDirection, RaLibraryShelfNoteSave, RaLibraryShelfPage, RaLibraryShelfRename,
};
pub use store::{RaPlayerGoalAssessment, RaPlayerGoalEvidenceGap, RaPlayerGoalSetEvidence};
pub use store::{
    RaPreparationBatchItemVerification, RaPreparationBatchResume, RaPreparationBatchVerification,
    RaPreparationBatchVerificationOutcome, verify_ra_preparation_batch,
    verify_ra_preparation_batch_from,
};
#[cfg(feature = "ra-public-html")]
pub use store::{
    RaPublicGameCredit, RaPublicGameCreditRole, RaPublicGameCredits, RaPublicGameOverview,
    RaPublicGameRelease, RaPublicGameSetOverview, RaPublicSystemCatalogScope,
    RaPublicSystemGameCatalog, RaPublicSystemGamePage, inspect_ra_public_game_credits,
    inspect_ra_public_game_overview, inspect_ra_public_game_set_page,
    inspect_ra_public_system_game_catalog, inspect_ra_public_system_game_page,
};
pub use store::{RaPublicSystemCatalogPage, RaPublicSystemGame};
#[cfg(feature = "ra-public-html")]
pub use store::{
    RaSmartLibraryShelf, RaSmartLibraryShelfEdit, RaSmartLibraryShelfMatches,
    RaSmartLibraryShelfPage,
};
pub use store::{RaSystemRoster, RaSystemRosterEntry, RaSystemRosterImport};
pub use store::{
    StudioAttentionItem, StudioDraftPackage, StudioDraftPackageExport, StudioDraftPackageReview,
    StudioDraftPlan, StudioPlanRevision, StudioPlanRevisionPage, StudioPlanRevisionSummary,
    StudioPlanSectionEdit, StudioProject, StudioProjectAttention, StudioProjectContext,
    StudioProjectEdit, StudioProjectPage, StudioProjectReferenceEdit, StudioSetPlan,
    StudioSetPlanEdit, StudioTriggerCheck, StudioTriggerStatus, StudioUserTriggerExport,
    StudioUserTriggerReview, export_studio_user_trigger, read_studio_plan_section,
    review_studio_draft_package, review_studio_user_trigger, validate_studio_trigger_file,
};
pub use transfer::{
    PortableBinding, PortableCopy, PortableCopyPage, PortableLibrary, PortableRoot,
    inspect_portable_copies, inspect_portable_library,
};

pub use store::{
    StudioFixtureExpectation, StudioFixtureObservation, StudioFixtureStatus,
    StudioTriggerFixtureReplay, replay_studio_trigger_fixture,
};

/// Capabilities reflect implemented adapters, not the prototype's feature list.
pub fn capabilities() -> Capabilities {
    let retroarch_setup_profile = if cfg!(all(windows, target_arch = "x86_64")) {
        Some(RetroArchSetupProfile::WindowsPortable)
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some(RetroArchSetupProfile::LinuxX11)
    } else {
        None
    };
    let ppsspp_package = if cfg!(all(windows, target_arch = "x86_64")) {
        Some(PpssppPackage::PortableZip)
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some(PpssppPackage::AppImage)
    } else {
        None
    };
    Capabilities {
        local_inventory: cfg!(any(
            target_os = "linux",
            target_os = "windows",
            target_os = "macos"
        )),
        android_library: false,
        ra_identification: false,
        account_sync: false,
        ra_web_api_credentials: cfg!(all(
            feature = "native-credentials",
            any(target_os = "linux", target_os = "macos", windows)
        )),
        retroarch_setup: retroarch_setup_profile.is_some(),
        retroarch_setup_profile,
        emulator_launch: cfg!(all(windows, target_arch = "x86_64")),
        retroarch_game_boy_play: cfg!(all(target_os = "linux", target_arch = "x86_64")),
        retroarch_game_boy_color_temporary_play: cfg!(all(
            any(windows, target_os = "linux"),
            target_arch = "x86_64"
        )),
        retroarch_super_nintendo_temporary_play: cfg!(all(
            any(windows, target_os = "linux"),
            target_arch = "x86_64"
        )),
        retroarch_game_boy_advance_temporary_play: cfg!(all(
            any(windows, target_os = "linux"),
            target_arch = "x86_64"
        )),
        retroarch_nes_temporary_play: cfg!(all(target_os = "linux", target_arch = "x86_64")),
        ppsspp_homebrew_play: ppsspp_package.is_some(),
        ppsspp_package,
        patching: false,
        verified_nes_copy: false,
        verified_game_boy_copy: false,
        verified_super_nintendo_copy: false,
        verified_nintendo_64_copy: false,
        verified_mega_drive_copy: false,
        verified_master_system_and_game_gear_copy: false,
        verified_sega_32x_and_sg1000_copy: false,
        verified_atari_copy: false,
        verified_pocket_and_wonderswan_copy: false,
        verified_virtual_boy_and_pokemon_mini_copy: false,
        verified_nintendo_ds_copy: false,
        verified_dedicated_cartridge_copy: false,
        verified_famicom_disk_copy: false,
        creator_studio: false,
        offline_proxy: false,
    }
}

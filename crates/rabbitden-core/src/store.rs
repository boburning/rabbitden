use crate::{
    Error, LibraryOverview, LibraryPage, LibraryPageRequest, LibraryRoot, LibrarySnapshot,
    PortableBinding, ReconciliationProblem, ReconciliationReport, Result, RootRebindReview,
    ScanActivity, ScanIssuePage, ScanIssuePageRequest, ScanJob, ScanJobPage, ScanJobPageRequest,
    ScanJobState, ScanReport, ScanUpdate,
    fingerprint::LocalFingerprint,
    inventory, issues, jobs,
    paths::{claim_schema, try_claim_scan},
    scan::{self, ScanTarget},
    schema::{self, MIGRATIONS},
    storage::DocumentTree,
    transfer,
};
use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions},
};
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::sync::broadcast;

mod android_inventory;
mod blind_mode;
mod copy_relink;
mod disc_playlists;
mod game_retroarch_play;
mod last_retroarch_play;
mod launch_mode;
mod memories;
mod notification_profiles;
mod pbp;
mod private_notes;
mod psp_homebrew;
mod ra_account_game_progress;
mod ra_account_profile;
mod ra_catalog;
#[cfg(feature = "ra-public-html")]
mod ra_checklist_adoption;
#[cfg(feature = "ra-web-api")]
mod ra_tracked_login;
#[cfg(feature = "ra-web-api")]
pub(crate) use ra_catalog::MEDIA_ORIGIN;
mod ra_game_index;
mod ra_game_sets;
mod ra_game_wrap_ups;
mod ra_identity;
#[cfg(feature = "ra-public-html")]
mod ra_library_game_membership;
mod ra_library_shelves;
mod ra_player_goals;
mod ra_provider;
mod ra_public_set_routes;
mod ra_public_system_catalog;
#[cfg(feature = "ra-public-html")]
mod ra_smart_library_shelves;
mod ra_subset_preferences;
mod ra_supported_files;
mod ra_system_roster;
mod ra_working_on;
mod save_snapshots;
mod studio_projects;
mod watch_root;
pub use android_inventory::{
    AndroidInventoryFile, AndroidInventoryFolder, AndroidInventoryPage, AndroidTreeAddress,
};
pub use blind_mode::BlindMode;
pub use copy_relink::CopyRelink;
pub use disc_playlists::{
    DiscCcdFile, DiscCcdReview, DiscCcdSidecar, DiscChdHeader, DiscChdParentMatch,
    DiscChdParentReview, DiscChdReview, DiscCueFile, DiscCueIndex, DiscCueReview, DiscCueTrack,
    DiscCueTrackIssue, DiscGdiInventoryTrack, DiscGdiReview, DiscGdiTrack, DiscGdiTrackExtent,
    DiscMdsFile, DiscMdsReview, DiscMemberVerification, DiscPbpReview, DiscPlaylistCopy,
    DiscPlaylistExport, DiscPlaylistExportMember, DiscPlaylistInventory, DiscPlaylistMember,
    DiscPlaylistReview, DiscPlaylistTrackReview, DiscReference, DiscTocFile, DiscTocReview,
    DiscTocSourceIssue, DiscTocTrack, DiscUsbExtremeEntry, DiscUsbExtremeEntryStatus,
    DiscUsbExtremeMedia, DiscUsbExtremePart, DiscUsbExtremeReview, DiscUsbExtremeSelection,
    DiscWbfsExtent, DiscWbfsPart, DiscWbfsReview,
};
pub use last_retroarch_play::{
    LastRetroArchPlay, RetroArchFrontendReport, RetroArchFrontendReportInput, RetroArchPlayTarget,
    RetroArchPlayTargetSystem, RetroArchSupportContext, RetroArchSupportListing,
};
pub use launch_mode::{LaunchModePreference, PlayMode};
pub use psp_homebrew::{
    AndroidPspHomebrewCheck, PreparedAndroidPspHomebrewCheck, PspHomebrewInspection,
};
pub use ra_account_game_progress::{
    RaAccountGameProgress, RaAchievementProgress, RaAchievementProgressEntry,
    RaAchievementProgressFilter, RaAchievementProgressPage, RaAchievementProgressPageState,
    RaAchievementProgressSource, RaAchievementProgressState, RaAchievementType, RaOfficialAward,
    RaOfficialAwardKind, RaSavedCopySetProgress, RaSavedCopySetProgressState,
    RaSavedGameSetProgress, RaSavedGameSetProgressCatalog, RaSavedSetProgress,
    RaSavedSetProgressEvidence, RaSavedSetProgressGap, RaSavedSetProgressState,
    RaSelectedGameProgress,
};
pub use ra_account_profile::{RaAccountProfile, RaRankTracking};
pub use ra_catalog::{
    AndroidRaHashPageImport, RaCaptureImport, RaCatalogSourceKind, RaListingMatch,
    RaListingMatchPage,
};
#[cfg(feature = "ra-public-html")]
pub use ra_catalog::{PreparedAndroidRaHashPage, RaRawCopyMatch, RaRawCopyMatchPage};
pub use ra_catalog::{
    RaHashPageEvidence, RaHashPageImportGuard, RaHashPageRawCopyMatches, RaHashPageReview,
    RaSupportedHash, RaSupportedHashChange,
};
#[cfg(feature = "ra-public-html")]
pub use ra_catalog::{
    RaPublicGameCredit, RaPublicGameCreditRole, RaPublicGameCredits, RaPublicGameOverview,
    RaPublicGameRelease, RaPublicGameSetOverview, RaPublicSystemCatalogScope,
    RaPublicSystemGameCatalog, RaPublicSystemGamePage, inspect_ra_public_game_credits,
    inspect_ra_public_game_overview, inspect_ra_public_game_set_page,
    inspect_ra_public_system_game_catalog, inspect_ra_public_system_game_page,
};
pub use ra_catalog::{RaPublicSystemCatalogPage, RaPublicSystemGame};
#[cfg(feature = "ra-public-html")]
pub use ra_checklist_adoption::{
    RaAdoptedChecklistContents, RaAdoptedChecklistEntry, RaAdoptedChecklistGroup,
    RaAdoptedChecklistSet, RaAdoptedGameChecklist, RaChecklistReadingReference,
    RaChecklistSourcePage, RaGameChecklistComparison, RaGameChecklistRevisionAdoption,
};
pub use ra_game_index::{
    RaCopyGameSets, RaGameIndexImport, RaGameOwner, RaGameOwnership, RaOwnerState, RaSavedGame,
    RaSavedGameSource,
};
pub use ra_game_sets::{RaGameSet, RaGameSets, RaSetKind};
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub(crate) use ra_identity::GAME_BOY_ADVANCE_SYSTEM_ID;
pub use studio_projects::{
    StudioAttentionItem, StudioDraftPackage, StudioDraftPackageExport, StudioDraftPackageReview,
    StudioDraftPlan, StudioPlanRevision, StudioPlanRevisionPage, StudioPlanRevisionSummary,
    StudioPlanSectionEdit, StudioProject, StudioProjectAttention, StudioProjectContext,
    StudioProjectEdit, StudioProjectPage, StudioProjectReferenceEdit, StudioSetPlan,
    StudioSetPlanEdit, StudioTriggerCheck, StudioTriggerStatus, StudioUserTriggerExport,
    StudioUserTriggerReview, export_studio_user_trigger, read_studio_plan_section,
    review_studio_draft_package, review_studio_user_trigger, validate_studio_trigger_file,
};
// A snapshot test uses it on every platform; product code only on x64 Windows and Linux.
pub use memories::{
    MAX_MEMORY_IMAGE_BYTES, Memory, MemoryFields, MemoryFilter, MemoryImage, MemoryImageChange,
    MemoryImageExport, MemoryPage, MemoryRecap, MemoryRecapExport, MemoryRecapSelection,
    MemorySummary,
};
pub use notification_profiles::{
    EffectiveNotificationChoice, EffectiveNotificationProfile, NotificationChoiceChange,
    NotificationChoiceSource, NotificationChoices, NotificationPlacement, NotificationPreset,
    NotificationPresetChoices, NotificationProfile, NotificationProfileChange,
    NotificationProfilePage, NotificationProfileSave, NotificationProfileView, NotificationScope,
    NotificationScopeKind, NotificationSize, NotificationText, notification_presets,
};
pub use ra_game_wrap_ups::{
    RaGameWrapUp, RaGameWrapUpPage, RaGameWrapUpReceipt, RaGameWrapUpSummary,
};
#[cfg(any(test, all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
pub(crate) use ra_identity::GAME_BOY_COLOR_SYSTEM_ID;
pub use ra_identity::RaBatchIpsPatch;
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub(crate) use ra_identity::SNES_SYSTEM_ID;
pub use ra_identity::{
    ArchiveReadError, ArchiveReadLimitOverrides, ArchiveReadLimits, ArchiveResource,
    RaCatalogPatchReview, RaCatalogPatchReviewResult, RaHashProbe, RaHashStatus, RaIdentification,
    RaIdentity, RaIdentityFolderEntry, RaIdentityFolderPage, RaIdentityState,
    RaLocalNesPatchFormat, RaNesPatchResult, RaNesPatchReview, RaObservation, RaPreparation,
    RaPreparationBatch, RaPreparationBatchItem, RaPreparationBatchItemVerification,
    RaPreparationBatchOutcome, RaPreparationBatchRequest, RaPreparationBatchResume,
    RaPreparationBatchVerification, RaPreparationBatchVerificationOutcome, RaPreparedCopy,
    RaPreparedCopyHistoryCursor, RaPreparedCopyHistoryItem, RaPreparedCopyHistoryPage,
    RaPreparedCopyOpen, RaPreparedCopyOpenRequest, RaPreparedCopyRecovery,
    RaPreparedCopyRecoveryInput, RaPreparedPatch, RaPreparedReceiptExport, RaPreparedVerification,
    RaPreparedVerificationState, RaSavedPreparedCopyRegistration, RaSavedPreparedCopyStatus,
    RaSavedPreparedRelink, verify_prepared_copy_with_limit_overrides, verify_ra_preparation_batch,
    verify_ra_preparation_batch_from,
};
#[cfg(feature = "ra-web-api")]
pub use ra_identity::{RaBatchCatalogPatch, RaPreparedPatchCatalog};
#[cfg(feature = "ra-public-html")]
pub use ra_library_game_membership::{
    RaLibraryGameMembership, RaLibraryGamePage, RaLibraryGameUndo,
};
pub use ra_library_shelves::{
    RaLibraryShelf, RaLibraryShelfGame, RaLibraryShelfGameMove, RaLibraryShelfGamePage,
    RaLibraryShelfMoveDirection, RaLibraryShelfNoteSave, RaLibraryShelfPage, RaLibraryShelfRename,
};
pub use ra_player_goals::{
    RaPlayerGoal, RaPlayerGoalAssessment, RaPlayerGoalClear, RaPlayerGoalEvidenceGap,
    RaPlayerGoalKind, RaPlayerGoalPage, RaPlayerGoalPageEntry, RaPlayerGoalSave,
    RaPlayerGoalSetEvidence,
};
pub use ra_provider::{
    AndroidNesCheck, AndroidPreparedCartridge, AndroidRaPreparation, PreparedAndroidNesCheck,
    PreparedAndroidRaCheck, PreparedAndroidRaOutput,
};
#[cfg(feature = "ra-public-html")]
pub use ra_public_set_routes::RaPublicSetRouteImport;
pub use ra_public_set_routes::{
    RaChecklistPageSetRoute, RaChecklistPageSetRouteStatus, RaChecklistSavedSetRoute,
    RaPublicAchievementGroup, RaPublicAchievementGroups, RaPublicGameAdvisory,
    RaPublicGameAdvisoryKind, RaPublicGameSetMembership, RaPublicSetRoutePage,
    RaSavedArtworkAdvisory, RaSavedPublicSetAchievements, RaSavedPublicSetAdvisories,
    RaSavedPublicSetGroups, RaSavedPublicSetRoute,
};
#[cfg(feature = "ra-public-html")]
pub use ra_public_system_catalog::RaPublicCatalogImport;
pub use ra_public_system_catalog::{
    RaCatalogAchievementFilter, RaPublicCatalogBrowsePage, RaPublicCatalogComparison,
    RaPublicCatalogComparisonEntry, RaPublicCatalogPage, RaPublicCatalogRequest,
    RaPublicCatalogSummary, RaPublicCatalogSystem, RaPublicCatalogSystems, RaSavedPublicCatalog,
};
#[cfg(feature = "ra-public-html")]
pub use ra_smart_library_shelves::{
    RaSmartLibraryShelf, RaSmartLibraryShelfEdit, RaSmartLibraryShelfMatches,
    RaSmartLibraryShelfPage,
};
pub use ra_subset_preferences::{
    RaEffectiveSubsetChoice, RaSubsetChoice, RaSubsetChoiceSource, RaSubsetDefault,
    RaSubsetPreference,
};
#[cfg(feature = "ra-web-api")]
pub use ra_supported_files::{RaPatchArchiveReceipt, RaPatchDownload, RaPatchTransferFailure};
pub use ra_supported_files::{
    RaPatchListing, RaPatchReference, RaSupportedFile, RaSupportedFileImport,
    RaSupportedFileSource, RaSupportedFiles,
};
pub use ra_system_roster::{RaSystemRoster, RaSystemRosterEntry, RaSystemRosterImport};
#[cfg(feature = "ra-web-api")]
pub use ra_tracked_login::TrackedRetroArchSetup;
pub use ra_working_on::{
    RaWorkingOnAdd, RaWorkingOnEntry, RaWorkingOnMove, RaWorkingOnMoveDirection,
    RaWorkingOnNoteSave, RaWorkingOnPage,
};
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub(crate) use save_snapshots::MAX_SAVE_BYTES;
#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) use save_snapshots::export_verified_recovery_save;
pub use save_snapshots::{
    CartridgeSaveHandoffReview, PracticeAttempt, PracticeAttemptPage, PracticePlan,
    PracticePlanPage, PracticePlanSummary, RetroArchSaveContext, SaveComparison, SaveFileExport,
    SaveHandoffOrigin, SaveHistoryCopyState, SaveHistoryEntry, SaveHistoryPage,
    SaveHistorySelection, SaveRestore, SaveSnapshot, SaveSnapshotComparison, SaveSnapshotPage,
    copy_restored_save, copy_reviewed_restored_save, verify_restored_save,
};
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub(crate) use save_snapshots::{
    LaunchOwner, LaunchSnapshot, SaveBytes, capture_verified_recovery_file,
};
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub(crate) use save_snapshots::{export_verified_linux_recovery_file, stage_snapshot_bytes};
pub use studio_projects::{
    StudioFixtureExpectation, StudioFixtureObservation, StudioFixtureStatus,
    StudioTriggerFixtureReplay, replay_studio_trigger_fixture,
};
pub use watch_root::DesktopWatchRoot;

async fn upsert_android_tree<'e>(
    executor: impl sqlx::SqliteExecutor<'e>,
    tree: &DocumentTree<'_>,
    display_name: Option<&str>,
) -> Result<String> {
    let locator = serde_json::to_string(tree)?;
    let added_at = jobs::now();
    Ok(sqlx::query_scalar!(
            r#"INSERT INTO library_roots (id, locator, added_at, storage_kind, android_display_name)
               VALUES (lower(hex(randomblob(16))), ?, ?, 'android_document_tree', ?)
               ON CONFLICT(locator) DO UPDATE
                 SET android_display_name = coalesce(excluded.android_display_name, android_display_name)
               WHERE storage_kind = 'android_document_tree'
               RETURNING id AS "id!: String""#,
            locator,
            added_at,
            display_name,
        )
        .fetch_one(executor)
        .await?)
}

async fn record_provider_document(
    connection: &mut sqlx::SqliteConnection,
    root_id: &str,
    document_id: &[u8],
    fingerprint: &LocalFingerprint,
) -> Result<String> {
    let size = i64::try_from(fingerprint.size_bytes).map_err(|_| {
        Error::InvalidStoredValue("Provider document size exceeds SQLite range".into())
    })?;
    let observed_at = jobs::now();
    sqlx::query_scalar!(
        r#"INSERT INTO provider_document_observations (root_id, document_id, copy_id, size_bytes, sha256, observed_at)
               SELECT id, ?, lower(hex(randomblob(16))), ?, ?, ? FROM library_roots
               WHERE id = ? AND storage_kind = 'android_document_tree'
               ON CONFLICT(root_id, document_id) DO UPDATE SET
                   size_bytes = excluded.size_bytes, sha256 = excluded.sha256, observed_at = excluded.observed_at
               RETURNING copy_id AS "copy_id!: String""#,
        document_id,
        size,
        fingerprint.sha256,
        observed_at,
        root_id,
    )
    .fetch_optional(connection)
    .await?
    .ok_or_else(|| Error::RootNotFound(root_id.into()))
}

fn provider_document_key(document_id: &[u16]) -> Result<Vec<u8>> {
    if document_id.is_empty() {
        return Err(Error::InvalidStoredValue(
            "Provider document ID is empty".into(),
        ));
    }
    Ok(document_id
        .iter()
        .flat_map(|unit| unit.to_le_bytes())
        .collect())
}

/// One local inventory. Clones share database and public HTTP connection pools.
#[derive(Clone)]
pub struct Library {
    pool: SqlitePool,
    database_path: PathBuf,
    scan_updates: broadcast::Sender<ScanUpdate>,
    ra_read_limits: ArchiveReadLimitOverrides,
    #[cfg(feature = "ra-web-api")]
    ra_public_http: crate::ra_web_api::RaPublicClient,
}

impl Library {
    pub async fn open(path: impl AsRef<Path>) -> Result<Self> {
        let requested = path.as_ref();
        let absolute = std::path::absolute(requested).map_err(|source| Error::Io {
            path: requested.into(),
            source,
        })?;
        let database_path = resolve_database_path(&absolute)?;
        schema::reject_backup_marker(&database_path).await?;
        let _schema_lock = claim_schema(&database_path).await?;
        schema::preflight(&database_path).await?;
        let options = SqliteConnectOptions::new()
            .filename(&database_path)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal)
            .busy_timeout(Duration::from_secs(30));
        let pool = SqlitePoolOptions::new()
            .max_connections(4)
            .connect_with(options)
            .await?;
        MIGRATIONS.run(&pool).await?;
        Ok(Self {
            pool,
            database_path,
            scan_updates: broadcast::Sender::new(16),
            ra_read_limits: ArchiveReadLimitOverrides::default(),
            #[cfg(feature = "ra-web-api")]
            ra_public_http: crate::ra_web_api::RaPublicClient::default(),
        })
    }

    pub fn database_path(&self) -> &Path {
        &self.database_path
    }

    /// Subscribe to updates from this core instance. The scan job list is authoritative.
    pub fn subscribe_scan_updates(&self) -> broadcast::Receiver<ScanUpdate> {
        self.scan_updates.subscribe()
    }

    /// Explicit desktop inventory export. Normal browsing should use overview and pages.
    pub async fn snapshot(&self) -> Result<LibrarySnapshot> {
        let mut transaction = self.pool.begin().await?;
        let roots = sqlx::query_as!(
            LibraryRoot,
            "SELECT id, locator AS path, added_at, last_scanned_at FROM library_roots WHERE storage_kind = 'desktop_directory' ORDER BY locator, id",
        )
        .fetch_all(&mut *transaction)
        .await?;
        let entries = inventory::snapshot_entries(&mut transaction).await?;
        let last_scan = inventory::latest_scan_report(&mut transaction).await?;
        transaction.commit().await?;
        Ok(LibrarySnapshot {
            schema_version: 1,
            roots,
            entries,
            last_scan,
        })
    }

    /// Persist a provider tree's logical root without persisting Android's grant.
    /// The platform must check access before registering or using the tree.
    pub async fn register_android_tree(
        &self,
        tree: &DocumentTree<'_>,
        display_name: Option<&str>,
    ) -> Result<String> {
        upsert_android_tree(&self.pool, tree, display_name).await
    }

    /// Record the bytes actually read from one provider document and return its logical copy ID.
    /// The caller verifies the provider's read result before recording it.
    pub async fn record_android_document(
        &self,
        root_id: &str,
        document_id: &[u16],
        fingerprint: &LocalFingerprint,
    ) -> Result<String> {
        let document_id = provider_document_key(document_id)?;
        record_provider_document(
            &mut *self.pool.acquire().await?,
            root_id,
            &document_id,
            fingerprint,
        )
        .await
    }

    /// Read counts and roots from a single published inventory revision.
    pub async fn library_overview(&self) -> Result<LibraryOverview> {
        inventory::overview(&self.pool).await
    }

    /// Read a bounded, consistently ordered page from the current inventory.
    pub async fn library_page(&self, request: LibraryPageRequest) -> Result<LibraryPage> {
        inventory::page(&self.pool, request).await
    }

    /// Read up to 200 persisted issues in observation order, including failed attempts.
    pub async fn scan_issues(&self, request: ScanIssuePageRequest) -> Result<ScanIssuePage> {
        issues::page(&self.pool, request).await
    }

    /// Inventory a directory without modifying its files. Every present file is
    /// rehashed. Unchanged counts compare content digests, not size/mtime hints.
    pub async fn scan(&self, root: impl AsRef<Path>) -> Result<ScanReport> {
        scan::schedule(
            &self.pool,
            &self.database_path,
            &self.scan_updates,
            ScanTarget::Path(root.as_ref().into()),
            None,
        )
        .await
    }

    /// Rescan the current location of a registered root without changing its binding.
    pub async fn refresh_root(&self, root_id: &str) -> Result<ScanReport> {
        scan::schedule(
            &self.pool,
            &self.database_path,
            &self.scan_updates,
            ScanTarget::Refresh {
                root_id: root_id.into(),
                reviewed_path: None,
            },
            None,
        )
        .await
    }

    /// Bind a portable desktop folder ID to a chosen local path without importing observations.
    pub async fn bind_portable_root(
        &self,
        artifact: impl AsRef<Path>,
        root: &str,
        folder: impl AsRef<Path>,
        fingerprint: Option<&str>,
    ) -> Result<PortableBinding> {
        transfer::bind_root(
            &self.pool,
            &self.database_path,
            artifact.as_ref(),
            root,
            folder.as_ref(),
            fingerprint,
        )
        .await
    }

    /// Recheck registered desktop roots independently of filesystem notifications.
    /// Each refresh keeps its own attempt, cancellation and publication boundary.
    pub async fn reconcile_desktop_roots(&self) -> Result<ReconciliationReport> {
        let mut report = ReconciliationReport::default();
        let mut after = String::new();
        loop {
            let roots = sqlx::query_scalar!(
                r#"SELECT id AS "id!: String" FROM library_roots
                   WHERE id > ? AND storage_kind = 'desktop_directory' ORDER BY id LIMIT 32"#,
                after,
            )
            .fetch_all(&self.pool)
            .await?;
            let Some(last) = roots.last().cloned() else {
                return Ok(report);
            };
            for root_id in roots {
                let problem = match self.refresh_root(&root_id).await {
                    Ok(scan) if scan.complete => {
                        report.completed_roots += 1;
                        continue;
                    }
                    Ok(scan) => {
                        report.partial_roots += 1;
                        ReconciliationProblem::Partial {
                            root_id,
                            job_id: scan.job_id,
                            issue_count: scan.issue_count,
                        }
                    }
                    Err(
                        error @ (Error::ScanSource { .. }
                        | Error::InvalidRoot(_)
                        | Error::RootBindingChanged
                        | Error::RootNotFound(_)
                        | Error::UnsupportedPath(_)),
                    ) => {
                        report.failed_roots += 1;
                        ReconciliationProblem::Failed {
                            root_id,
                            code: error.code(),
                            message: error.to_string(),
                        }
                    }
                    Err(error) => return Err(error),
                };
                report.first_problem.get_or_insert(problem);
            }
            after = last;
        }
    }

    /// Rebind a selected logical root to a folder and publish its complete scan.
    pub async fn rebind_root(
        &self,
        root_id: &str,
        replacement: impl AsRef<Path>,
    ) -> Result<ScanReport> {
        self.rebind_desktop_root(root_id.into(), None, replacement.as_ref())
            .await
    }

    /// Capture the current binding before presenting a picker for the displayed folder.
    pub async fn review_root_rebind(
        &self,
        root_id: &str,
        displayed_path: &str,
    ) -> Result<RootRebindReview> {
        let reviewed = scan::root_rebind_review(&self.pool, root_id).await?;
        if reviewed.path != displayed_path {
            return Err(Error::RootBindingChanged);
        }
        Ok(reviewed)
    }

    /// Move the saved root that was shown before the player chose a replacement.
    pub async fn rebind_reviewed_root(
        &self,
        reviewed: RootRebindReview,
        replacement: &Path,
    ) -> Result<ScanReport> {
        self.rebind_desktop_root(reviewed.root_id.clone(), Some(reviewed), replacement)
            .await
    }

    async fn rebind_desktop_root(
        &self,
        root_id: String,
        reviewed: Option<RootRebindReview>,
        replacement: &Path,
    ) -> Result<ScanReport> {
        scan::schedule(
            &self.pool,
            &self.database_path,
            &self.scan_updates,
            ScanTarget::Rebind {
                root_id,
                reviewed,
                replacement: replacement.into(),
            },
            None,
        )
        .await
    }

    /// Read one scan-history page, recovering an abandoned attempt on its first page.
    pub async fn scan_job_page(&self, request: ScanJobPageRequest) -> Result<ScanJobPage> {
        let page = jobs::page(&self.pool, &request).await?;
        if request.cursor.is_none()
            && page
                .jobs
                .first()
                .is_some_and(|job| job.state == ScanJobState::Running)
            && self.recover_abandoned_scan().await?
        {
            return jobs::page(&self.pool, &request).await;
        }
        Ok(page)
    }

    /// Reconcile the latest attempt and publication independently of history paging.
    pub async fn scan_activity(&self) -> Result<ScanActivity> {
        let activity = jobs::activity(&self.pool).await?;
        if activity
            .latest
            .as_ref()
            .is_some_and(|job| job.state == ScanJobState::Running)
            && self.recover_abandoned_scan().await?
        {
            return jobs::activity(&self.pool).await;
        }
        Ok(activity)
    }

    /// Request cancellation, or return the outcome if the scan has already ended.
    pub async fn cancel_scan(&self, id: &str) -> Result<ScanJob> {
        jobs::request_cancel(&self.pool, id).await?;
        let job = jobs::find(&self.pool, id).await?;
        if job.state == ScanJobState::Running && self.recover_abandoned_scan().await? {
            return jobs::find(&self.pool, id).await;
        }
        Ok(job)
    }

    /// Create a new attempt for an ended scan that did not publish inventory.
    pub async fn retry_scan(&self, id: &str) -> Result<ScanReport> {
        let job = jobs::find(&self.pool, id).await?;
        let job = if job.state == ScanJobState::Running && self.recover_abandoned_scan().await? {
            jobs::find(&self.pool, id).await?
        } else {
            job
        };
        if !jobs::can_retry(job.state) {
            return Err(Error::ScanJobNotRetryable(id.into()));
        }
        let target = if let Some(root_id) = job.refresh_root_id {
            ScanTarget::Refresh {
                root_id,
                reviewed_path: Some(job.root_path),
            }
        } else if let Some(root_id) = job.rebind_root_id {
            ScanTarget::Rebind {
                root_id,
                reviewed: None,
                replacement: job.root_path.into(),
            }
        } else {
            ScanTarget::Path(job.root_path.into())
        };
        scan::schedule(
            &self.pool,
            &self.database_path,
            &self.scan_updates,
            target,
            Some(job.id),
        )
        .await
    }

    async fn recover_abandoned_scan(&self) -> Result<bool> {
        let Some(_lock) = try_claim_scan(&self.database_path)? else {
            return Ok(false);
        };
        jobs::recover(&self.pool).await?;
        Ok(true)
    }
}

fn resolve_database_path(path: &Path) -> Result<PathBuf> {
    let io_error = |source| Error::Io {
        path: path.into(),
        source,
    };
    match fs::canonicalize(path) {
        Ok(database) => return Ok(database),
        Err(error) if error.kind() == io::ErrorKind::NotFound => (),
        Err(error) => return Err(io_error(error)),
    }
    let (Some(parent), Some(file)) = (path.parent(), path.file_name()) else {
        return Err(io_error(io::Error::other(
            "A database file path is required",
        )));
    };
    fs::create_dir_all(parent).map_err(io_error)?;
    let candidate = fs::canonicalize(parent).map_err(io_error)?.join(file);
    // Create only at this concrete path. Letting SQLite create a missing target
    // through a dangling link could put its data and coordination locks apart.
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    match options.open(&candidate) {
        Ok(_) => (),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => (),
        Err(error) => return Err(io_error(error)),
    }
    fs::canonicalize(candidate).map_err(io_error)
}

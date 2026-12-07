use serde::{Deserialize, Serialize};

// Specta exports u32 as a non-null TypeScript number. These overrides only
// describe the wire representation; Rust retains u64 and the scanner rejects
// values beyond JSON's exact integer range. Floating overrides allow null (NaN).

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryRoot {
    pub id: String,
    pub path: String,
    pub added_at: String,
    pub last_scanned_at: Option<String>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Compatibility {
    NotChecked,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Availability {
    Present,
    Missing,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryEntry {
    pub id: String,
    pub root_id: String,
    pub path: String,
    pub relative_path: String,
    pub file_name: String,
    pub extension: Option<String>,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub size_bytes: u64,
    pub sha256: String,
    pub compatibility: Compatibility,
    pub availability: Availability,
    pub first_seen_at: String,
    pub scanned_at: String,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ScanIssueCode {
    EntryUnreadable,
    RootNotDirectory,
    UnsupportedPath,
    OutsideRoot,
    FileUnreadable,
    FileChanged,
    SizeNotRepresentable,
    ScanCancelled,
}

impl std::fmt::Display for ScanIssueCode {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::EntryUnreadable => "entry_unreadable",
            Self::RootNotDirectory => "root_not_directory",
            Self::UnsupportedPath => "unsupported_path",
            Self::OutsideRoot => "outside_root",
            Self::FileUnreadable => "file_unreadable",
            Self::FileChanged => "file_changed",
            Self::SizeNotRepresentable => "size_not_representable",
            Self::ScanCancelled => "scan_cancelled",
        })
    }
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanIssue {
    pub path: String,
    pub code: ScanIssueCode,
    pub message: String,
}

/// A bounded detail query. The cursor is opaque and belongs to one scan job.
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanIssuePageRequest {
    pub job_id: String,
    pub page_size: u16,
    pub cursor: Option<String>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanIssuePage {
    pub job_id: String,
    pub issues: Vec<ScanIssue>,
    pub next_cursor: Option<String>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ScanJobState {
    Running,
    Completed,
    Cancelled,
    Interrupted,
    Failed,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanJob {
    pub id: String,
    pub root_path: String,
    pub rebind_root_id: Option<String>,
    pub refresh_root_id: Option<String>,
    pub retry_of: Option<String>,
    pub state: ScanJobState,
    pub cancel_requested: bool,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub files_examined: u64,
    pub started_at: String,
    pub updated_at: String,
    pub error_code: Option<crate::ErrorCode>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanJobPageRequest {
    pub page_size: u16,
    pub cursor: Option<String>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanJobPage {
    pub jobs: Vec<ScanJob>,
    pub next_cursor: Option<String>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanActivity {
    pub latest: Option<ScanJob>,
    pub last_completed_at: Option<String>,
}

/// A notification about a persisted scan attempt. Read the job list to reconcile missed updates.
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanUpdate {
    pub job_id: String,
    pub root_path: String,
    pub state: ScanJobState,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub files_examined: u64,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    pub job_id: String,
    pub root_id: String,
    pub root_path: String,
    pub started_at: String,
    pub completed_at: String,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub files_scanned: u64,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub files_added: u64,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub files_updated: u64,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub files_unchanged: u64,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub files_missing: u64,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub symlinks_skipped: u64,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub issue_count: u64,
    pub complete: bool,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibrarySnapshot {
    pub schema_version: u8,
    pub roots: Vec<LibraryRoot>,
    pub entries: Vec<LibraryEntry>,
    pub last_scan: Option<ScanReport>,
}

/// Counts describe the last published inventory, before search filters.
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryCounts {
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub files: u64,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub present: u64,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub missing: u64,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryRootOverview {
    pub root: LibraryRoot,
    pub counts: LibraryCounts,
}

/// Read navigation, inventory totals, and a small report from one publication.
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryOverview {
    pub revision: String,
    pub counts: LibraryCounts,
    pub roots: Vec<LibraryRootOverview>,
    pub last_scan: Option<ScanReport>,
}

/// Summary of one foreground reconciliation of registered desktop roots.
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconciliationReport {
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub completed_roots: u64,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub partial_roots: u64,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub failed_roots: u64,
    pub first_problem: Option<ReconciliationProblem>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ReconciliationProblem {
    Partial {
        root_id: String,
        job_id: String,
        #[cfg_attr(feature = "bindings", specta(type = u32))]
        issue_count: u64,
    },
    Failed {
        root_id: String,
        code: crate::ErrorCode,
        message: String,
    },
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryPageRequest {
    pub root_id: Option<String>,
    pub availability: Option<Availability>,
    pub query: Option<String>,
    pub page_size: u16,
    pub cursor: Option<String>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryPage {
    pub revision: String,
    pub entries: Vec<LibraryEntry>,
    pub next_cursor: Option<String>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceBackup {
    pub path: String,
    pub format_version: u16,
    pub schema_version: u32,
    pub created_at: String,
    pub source_channel: Option<crate::Channel>,
    pub source_platform: String,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub roots: u64,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub files: u64,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub scan_attempts: u64,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceRestoreStatus {
    Ready,
    DestinationInUse,
    ReservedDestination,
    DifferentPlatform,
    Restored,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceRestorePlan {
    pub backup: WorkspaceBackup,
    pub database_path: String,
    pub destination_channel: Option<crate::Channel>,
    pub status: WorkspaceRestoreStatus,
    pub fingerprint: Option<String>,
    pub inventory_comparison: Option<WorkspaceInventoryComparison>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceInventoryComparison {
    pub roots: InventoryDifferenceCounts,
    pub files: InventoryDifferenceCounts,
    pub save_snapshots: InventoryDifferenceCounts,
    pub practice_plans: InventoryDifferenceCounts,
    pub practice_attempts: InventoryDifferenceCounts,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InventoryDifferenceCounts {
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub only_in_backup: u64,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub only_in_destination: u64,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub changed: u64,
}

/// The local credential slot can hold a key before any server request uses it.
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RaCredentialStatus {
    Absent,
    Stored,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RetroArchSetupProfile {
    WindowsPortable,
    LinuxX11,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    pub local_inventory: bool,
    pub android_library: bool,
    pub ra_identification: bool,
    pub account_sync: bool,
    pub ra_web_api_credentials: bool,
    pub retroarch_setup: bool,
    pub retroarch_setup_profile: Option<RetroArchSetupProfile>,
    pub emulator_launch: bool,
    pub retroarch_game_boy_play: bool,
    pub retroarch_game_boy_color_temporary_play: bool,
    pub retroarch_super_nintendo_temporary_play: bool,
    pub retroarch_game_boy_advance_temporary_play: bool,
    pub retroarch_nes_temporary_play: bool,
    pub ppsspp_homebrew_play: bool,
    pub ppsspp_package: Option<PpssppPackage>,
    pub patching: bool,
    pub verified_nes_copy: bool,
    pub verified_game_boy_copy: bool,
    pub verified_super_nintendo_copy: bool,
    pub verified_nintendo_64_copy: bool,
    pub verified_mega_drive_copy: bool,
    pub verified_master_system_and_game_gear_copy: bool,
    pub verified_sega_32x_and_sg1000_copy: bool,
    pub verified_atari_copy: bool,
    pub verified_pocket_and_wonderswan_copy: bool,
    pub verified_virtual_boy_and_pokemon_mini_copy: bool,
    pub verified_nintendo_ds_copy: bool,
    pub verified_dedicated_cartridge_copy: bool,
    pub verified_famicom_disk_copy: bool,
    pub creator_studio: bool,
    pub offline_proxy: bool,
}

/// The qualified package format used by the host's PSP homebrew launch adapter.
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PpssppPackage {
    PortableZip,
    AppImage,
}

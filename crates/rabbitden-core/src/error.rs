use std::path::{Path, PathBuf};

/// Show a path in an error message in its plain Windows form when that names
/// the same file. Structured fields keep the stored path.
fn shown(path: &Path) -> String {
    crate::display_path(&path.to_string_lossy()).into_owned()
}

pub type Result<T> = std::result::Result<T, Error>;

/// Stable machine-readable application failures shared by CLI and native IPC.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    DataDirectoryUnavailable,
    InvalidRoot,
    RootNotFound,
    RootBindingChanged,
    RootPathInUse,
    RebindIncomplete,
    UnsupportedPath,
    FilesystemError,
    DatabaseError,
    MigrationError,
    InvalidStoredData,
    InvalidLibraryPage,
    InvalidRaLibraryShelf,
    InvalidRaGameWrapUp,
    InvalidStudioProject,
    InvalidNotificationProfile,
    NotificationProfileChanged,
    InvalidMemory,
    MemoryChanged,
    InvalidCopyRelink,
    InvalidScanJobPage,
    InvalidScanIssuePage,
    LibraryChanged,
    BackupDestinationInUse,
    InvalidSaveSnapshot,
    InvalidPracticePlan,
    InvalidDiscPlaylist,
    InvalidEmulatorInstallation,
    InvalidEmulatorContent,
    EmulatorWindowUnavailable,
    InvalidWorkspaceBackup,
    WorkspaceIsBackup,
    WorkspaceRestoreUnavailable,
    WorkspaceRestoreChanged,
    DiagnosticPreviewChanged,
    DiagnosticDestinationInUse,
    ScanInProgress,
    ScanCancelled,
    ScanJobNotFound,
    ScanJobNotRetryable,
    ScanTaskError,
    CredentialStoreUnavailable,
    InvalidCredentialInput,
    InvalidRaAccountIdentifier,
    InvalidRaIndexPage,
    InvalidRaSubsetChoice,
    InvalidRaChecklistLink,
    RaWebApiKeyMissing,
    RaWebApiAccessDenied,
    RaWebApiRateLimited,
    RaWebApiRecordUnavailable,
    RaWebApiUnavailable,
    RaWebApiInvalidResponse,
    RaLoginRejected,
    RaLoginAccountMismatch,
    RaLoginProfileChanged,
    RaAccountSelectionBusy,
}

impl std::fmt::Display for ErrorCode {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::DataDirectoryUnavailable => "data_directory_unavailable",
            Self::InvalidRoot => "invalid_root",
            Self::RootNotFound => "root_not_found",
            Self::RootBindingChanged => "root_binding_changed",
            Self::RootPathInUse => "root_path_in_use",
            Self::RebindIncomplete => "rebind_incomplete",
            Self::UnsupportedPath => "unsupported_path",
            Self::FilesystemError => "filesystem_error",
            Self::DatabaseError => "database_error",
            Self::MigrationError => "migration_error",
            Self::InvalidStoredData => "invalid_stored_data",
            Self::InvalidLibraryPage => "invalid_library_page",
            Self::InvalidRaLibraryShelf => "invalid_ra_library_shelf",
            Self::InvalidRaGameWrapUp => "invalid_ra_game_wrap_up",
            Self::InvalidStudioProject => "invalid_studio_project",
            Self::InvalidNotificationProfile => "invalid_notification_profile",
            Self::NotificationProfileChanged => "notification_profile_changed",
            Self::InvalidMemory => "invalid_memory",
            Self::MemoryChanged => "memory_changed",
            Self::InvalidCopyRelink => "invalid_copy_relink",
            Self::InvalidScanJobPage => "invalid_scan_job_page",
            Self::InvalidScanIssuePage => "invalid_scan_issue_page",
            Self::LibraryChanged => "library_changed",
            Self::BackupDestinationInUse => "backup_destination_in_use",
            Self::InvalidSaveSnapshot => "invalid_save_snapshot",
            Self::InvalidPracticePlan => "invalid_practice_plan",
            Self::InvalidDiscPlaylist => "invalid_disc_playlist",
            Self::InvalidEmulatorInstallation => "invalid_emulator_installation",
            Self::InvalidEmulatorContent => "invalid_emulator_content",
            Self::EmulatorWindowUnavailable => "emulator_window_unavailable",
            Self::InvalidWorkspaceBackup => "invalid_workspace_backup",
            Self::WorkspaceIsBackup => "workspace_is_backup",
            Self::WorkspaceRestoreUnavailable => "workspace_restore_unavailable",
            Self::WorkspaceRestoreChanged => "workspace_restore_changed",
            Self::DiagnosticPreviewChanged => "diagnostic_preview_changed",
            Self::DiagnosticDestinationInUse => "diagnostic_destination_in_use",
            Self::ScanInProgress => "scan_in_progress",
            Self::ScanCancelled => "scan_cancelled",
            Self::ScanJobNotFound => "scan_job_not_found",
            Self::ScanJobNotRetryable => "scan_job_not_retryable",
            Self::ScanTaskError => "scan_task_error",
            Self::CredentialStoreUnavailable => "credential_store_unavailable",
            Self::InvalidCredentialInput => "invalid_credential_input",
            Self::InvalidRaAccountIdentifier => "invalid_ra_account_identifier",
            Self::InvalidRaIndexPage => "invalid_ra_index_page",
            Self::InvalidRaSubsetChoice => "invalid_ra_subset_choice",
            Self::InvalidRaChecklistLink => "invalid_ra_checklist_link",
            Self::RaWebApiKeyMissing => "ra_web_api_key_missing",
            Self::RaWebApiAccessDenied => "ra_web_api_access_denied",
            Self::RaWebApiRateLimited => "ra_web_api_rate_limited",
            Self::RaWebApiRecordUnavailable => "ra_web_api_record_unavailable",
            Self::RaWebApiUnavailable => "ra_web_api_unavailable",
            Self::RaWebApiInvalidResponse => "ra_web_api_invalid_response",
            Self::RaLoginRejected => "ra_login_rejected",
            Self::RaLoginAccountMismatch => "ra_login_account_mismatch",
            Self::RaLoginProfileChanged => "ra_login_profile_changed",
            Self::RaAccountSelectionBusy => "ra_account_selection_busy",
        })
    }
}

#[derive(Clone, Copy, Debug, thiserror::Error)]
pub enum RaWebApiFailure {
    #[error("Store a RetroAchievements Web API key before refreshing")]
    KeyMissing,
    #[error("RetroAchievements denied access to this request")]
    AccessDenied,
    #[error("RetroAchievements rate-limited this request. Try again later")]
    RateLimited,
    #[error("RetroAchievements did not return the requested record")]
    RecordUnavailable,
    #[error("RetroAchievements did not complete the request")]
    Unavailable,
    #[error("RetroAchievements returned an invalid or oversized response")]
    InvalidResponse,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Cannot determine your application data directory; pass --data-dir explicitly")]
    DataDirectoryUnavailable,
    #[error("The native credential store is unavailable. Unlock or start it and try again")]
    CredentialStoreUnavailable,
    #[error("{0}")]
    InvalidCredentialInput(&'static str),
    #[error("{0}")]
    InvalidRaAccountIdentifier(&'static str),
    #[error("Choose a positive RetroAchievements system ID and a page size from 1 to 50")]
    InvalidRaIndexPage,
    #[error("Choose a Bonus or Challenge set from the saved catalog for this game")]
    InvalidRaSubsetChoice,
    #[error("{0}")]
    InvalidRaChecklistLink(&'static str),
    #[error(transparent)]
    RaWebApi(#[from] RaWebApiFailure),
    #[error("RetroAchievements did not accept this username and password. Nothing was stored")]
    RaLoginRejected,
    #[error(
        "This RetroAchievements sign-in does not match the selected profile. Select the matching profile and try again"
    )]
    RaLoginAccountMismatch,
    #[error(
        "The selected RetroAchievements profile changed. Choose a profile and start setup again"
    )]
    RaLoginProfileChanged,
    #[error(
        "Another operation is using the selected RetroAchievements profile. Try again when it finishes"
    )]
    RaAccountSelectionBusy,
    #[error("The scan root must be an existing directory: {}", shown(.0))]
    InvalidRoot(PathBuf),
    #[error("The library does not contain root {0}")]
    RootNotFound(String),
    #[error(
        "The saved folder location changed. Review its current location before scanning again."
    )]
    RootBindingChanged,
    #[error("Another library root already uses {}", shown(.0))]
    RootPathInUse(PathBuf),
    #[error(
        "Could not read the entire replacement folder {}. First issue: {issue}",
        shown(.path)
    )]
    RebindIncomplete { path: PathBuf, issue: String },
    #[error("This path cannot be represented as UTF-8 and was not indexed: {0:?}")]
    UnsupportedPath(PathBuf),
    #[error("Cannot access {}: {source}", shown(.path))]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("Cannot access {}: {source}", shown(.path))]
    ScanSource {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("Cannot read the selected provider document: {0}")]
    ProviderRead(#[source] std::io::Error),
    #[error("The local library database could not complete the operation: {0}")]
    Database(#[from] sqlx::Error),
    #[error("The prepared file was saved, but Library could not record its receipt: {0}")]
    PreparedReceiptCommit(#[source] sqlx::Error),
    #[error("A prepared file exists at {}, but Library could not save its receipt because the output folder could not be synced: {source}", shown(.path))]
    PreparedReceiptSync {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("The local library database could not apply its migrations: {0}")]
    Migration(#[from] sqlx::migrate::MigrateError),
    #[error("Cannot open the workspace schema: {0}")]
    InvalidWorkspaceSchema(&'static str),
    #[error("Stored scan metadata could not be read: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("The local library contains an unsupported value: {0}")]
    InvalidStoredValue(String),
    #[error("Cannot import RetroAchievements capture: {0}")]
    InvalidRaCapture(&'static str),
    #[error("Cannot read this library page: {0}")]
    InvalidLibraryPage(&'static str),
    #[error("{0}")]
    InvalidRaLibraryShelf(&'static str),
    #[error("{0}")]
    InvalidRaGameWrapUp(&'static str),
    #[error("{0}")]
    InvalidStudioProject(&'static str),
    #[error("{0}")]
    InvalidNotificationProfile(&'static str),
    #[error(
        "This notification profile changed after you opened it. Review the saved profile before changing it."
    )]
    NotificationProfileChanged,
    #[error("{0}")]
    InvalidMemory(&'static str),
    #[error("This memory changed after you read it. Read it again before changing it.")]
    MemoryChanged,
    #[error("{0}")]
    InvalidCopyRelink(&'static str),
    #[error("Cannot read this scan history page: {0}")]
    InvalidScanJobPage(&'static str),
    #[error("Cannot read this scan issue page: {0}")]
    InvalidScanIssuePage(&'static str),
    #[error("The library changed. Request the first page again")]
    LibraryChanged,
    #[error("Choose an unused destination. This path is in use: {}", shown(.0))]
    BackupDestinationInUse(PathBuf),
    #[error("{0}")]
    InvalidSaveSnapshot(&'static str),
    #[error("{0}")]
    InvalidPracticePlan(&'static str),
    #[error("{0}")]
    InvalidDiscPlaylist(&'static str),
    #[error("{0}")]
    InvalidEmulatorInstallation(&'static str),
    #[error("{0}")]
    InvalidEmulatorContent(&'static str),
    #[error("Could not read a PSP homebrew PBP from ZIP. {0}")]
    InvalidPspHomebrewZip(crate::ArchiveReadError),
    #[error("Could not access the RetroArch window: {0}")]
    EmulatorWindowUnavailable(#[source] std::io::Error),
    #[error("Cannot inspect workspace backup: {0}")]
    InvalidWorkspaceBackup(&'static str),
    #[error(
        "This file is a workspace backup. Use inspect-backup to verify it: {}",
        shown(.0)
    )]
    WorkspaceIsBackup(PathBuf),
    #[error("Cannot restore this workspace: {0}")]
    WorkspaceRestoreUnavailable(&'static str),
    #[error("The restore preview no longer matches. Review a new preview before restoring")]
    WorkspaceRestoreChanged,
    #[error("The diagnostic preview changed. Review it again before exporting")]
    DiagnosticPreviewChanged,
    #[error(
        "Choose an unused destination outside workspace database files: {}",
        shown(.0)
    )]
    DiagnosticDestinationInUse(PathBuf),
    #[error("Another scan is active in this workspace")]
    ScanInProgress,
    #[error("Scan {0} was cancelled before publication")]
    ScanCancelled(String),
    #[error("The workspace does not contain scan {0}")]
    ScanJobNotFound(String),
    #[error("Scan {0} must be cancelled, interrupted, or failed before it can be retried")]
    ScanJobNotRetryable(String),
    #[error("The filesystem scan could not finish: {0}")]
    ScanTask(#[from] tokio::task::JoinError),
    #[error("{original}; recording the failed scan also failed: {recording}")]
    ScanFailureRecording {
        #[source]
        original: Box<Error>,
        recording: Box<Error>,
    },
}

impl Error {
    /// Stable classification for CLI JSON and future native diagnostics.
    pub fn code(&self) -> ErrorCode {
        match self {
            Self::DataDirectoryUnavailable => ErrorCode::DataDirectoryUnavailable,
            Self::CredentialStoreUnavailable => ErrorCode::CredentialStoreUnavailable,
            Self::InvalidCredentialInput(_) => ErrorCode::InvalidCredentialInput,
            Self::InvalidRaAccountIdentifier(_) => ErrorCode::InvalidRaAccountIdentifier,
            Self::InvalidRaIndexPage => ErrorCode::InvalidRaIndexPage,
            Self::InvalidRaSubsetChoice => ErrorCode::InvalidRaSubsetChoice,
            Self::InvalidRaChecklistLink(_) => ErrorCode::InvalidRaChecklistLink,
            Self::RaWebApi(failure) => match failure {
                RaWebApiFailure::KeyMissing => ErrorCode::RaWebApiKeyMissing,
                RaWebApiFailure::AccessDenied => ErrorCode::RaWebApiAccessDenied,
                RaWebApiFailure::RateLimited => ErrorCode::RaWebApiRateLimited,
                RaWebApiFailure::RecordUnavailable => ErrorCode::RaWebApiRecordUnavailable,
                RaWebApiFailure::Unavailable => ErrorCode::RaWebApiUnavailable,
                RaWebApiFailure::InvalidResponse => ErrorCode::RaWebApiInvalidResponse,
            },
            Self::RaLoginRejected => ErrorCode::RaLoginRejected,
            Self::RaLoginAccountMismatch => ErrorCode::RaLoginAccountMismatch,
            Self::RaLoginProfileChanged => ErrorCode::RaLoginProfileChanged,
            Self::RaAccountSelectionBusy => ErrorCode::RaAccountSelectionBusy,
            Self::InvalidRoot(_) => ErrorCode::InvalidRoot,
            Self::RootNotFound(_) => ErrorCode::RootNotFound,
            Self::RootBindingChanged => ErrorCode::RootBindingChanged,
            Self::RootPathInUse(_) => ErrorCode::RootPathInUse,
            Self::RebindIncomplete { .. } => ErrorCode::RebindIncomplete,
            Self::UnsupportedPath(_) => ErrorCode::UnsupportedPath,
            Self::Io { .. }
            | Self::ScanSource { .. }
            | Self::ProviderRead(_)
            | Self::PreparedReceiptSync { .. } => ErrorCode::FilesystemError,
            Self::Database(_) | Self::PreparedReceiptCommit(_) => ErrorCode::DatabaseError,
            Self::Migration(_) | Self::InvalidWorkspaceSchema(_) => ErrorCode::MigrationError,
            Self::Serialization(_) | Self::InvalidStoredValue(_) | Self::InvalidRaCapture(_) => {
                ErrorCode::InvalidStoredData
            }
            Self::InvalidLibraryPage(_) => ErrorCode::InvalidLibraryPage,
            Self::InvalidRaLibraryShelf(_) => ErrorCode::InvalidRaLibraryShelf,
            Self::InvalidRaGameWrapUp(_) => ErrorCode::InvalidRaGameWrapUp,
            Self::InvalidStudioProject(_) => ErrorCode::InvalidStudioProject,
            Self::InvalidNotificationProfile(_) => ErrorCode::InvalidNotificationProfile,
            Self::NotificationProfileChanged => ErrorCode::NotificationProfileChanged,
            Self::InvalidMemory(_) => ErrorCode::InvalidMemory,
            Self::MemoryChanged => ErrorCode::MemoryChanged,
            Self::InvalidCopyRelink(_) => ErrorCode::InvalidCopyRelink,
            Self::InvalidScanJobPage(_) => ErrorCode::InvalidScanJobPage,
            Self::InvalidScanIssuePage(_) => ErrorCode::InvalidScanIssuePage,
            Self::LibraryChanged => ErrorCode::LibraryChanged,
            Self::BackupDestinationInUse(_) => ErrorCode::BackupDestinationInUse,
            Self::InvalidSaveSnapshot(_) => ErrorCode::InvalidSaveSnapshot,
            Self::InvalidPracticePlan(_) => ErrorCode::InvalidPracticePlan,
            Self::InvalidDiscPlaylist(_) => ErrorCode::InvalidDiscPlaylist,
            Self::InvalidEmulatorInstallation(_) => ErrorCode::InvalidEmulatorInstallation,
            Self::InvalidEmulatorContent(_) | Self::InvalidPspHomebrewZip(_) => {
                ErrorCode::InvalidEmulatorContent
            }
            Self::EmulatorWindowUnavailable(_) => ErrorCode::EmulatorWindowUnavailable,
            Self::InvalidWorkspaceBackup(_) => ErrorCode::InvalidWorkspaceBackup,
            Self::WorkspaceIsBackup(_) => ErrorCode::WorkspaceIsBackup,
            Self::WorkspaceRestoreUnavailable(_) => ErrorCode::WorkspaceRestoreUnavailable,
            Self::WorkspaceRestoreChanged => ErrorCode::WorkspaceRestoreChanged,
            Self::DiagnosticPreviewChanged => ErrorCode::DiagnosticPreviewChanged,
            Self::DiagnosticDestinationInUse(_) => ErrorCode::DiagnosticDestinationInUse,
            Self::ScanInProgress => ErrorCode::ScanInProgress,
            Self::ScanCancelled(_) => ErrorCode::ScanCancelled,
            Self::ScanJobNotFound(_) => ErrorCode::ScanJobNotFound,
            Self::ScanJobNotRetryable(_) => ErrorCode::ScanJobNotRetryable,
            Self::ScanTask(_) => ErrorCode::ScanTaskError,
            Self::ScanFailureRecording { original, .. } => original.code(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Error;
    use std::path::PathBuf;

    #[test]
    fn messages_show_paths_in_their_plain_windows_form() {
        let io = |path: &str| Error::Io {
            path: PathBuf::from(path),
            source: std::io::Error::other("denied"),
        };
        assert_eq!(
            io(r"\\?\C:\Games\a.gba").to_string(),
            r"Cannot access C:\Games\a.gba: denied"
        );
        assert_eq!(
            io(r"\\?\C:\Games\CON").to_string(),
            r"Cannot access \\?\C:\Games\CON: denied"
        );
        assert_eq!(
            Error::RootPathInUse(PathBuf::from(r"\\?\UNC\nas\games")).to_string(),
            r"Another library root already uses \\nas\games"
        );
    }
}

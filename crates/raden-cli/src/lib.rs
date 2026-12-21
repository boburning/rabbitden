use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum, error::ErrorKind};
use rabbitden_core::{
    Availability, Channel, DiagnosticSelection, Error, InventoryDifferenceCounts,
    LaunchModePreference, LibraryEntry, LibraryLocation, LibraryPageRequest, PlayMode,
    PortableCopyPage, PortableLibrary, RaAccountGameProgress, RaAccountProfile,
    RaAchievementProgressFilter, RaAchievementProgressPageState, RaAchievementProgressState,
    RaAchievementType, RaCatalogSourceKind, RaGameIndexImport, RaGameOwnership, RaGameSets,
    RaHashStatus, RaIdentity, RaIdentityState, RaOfficialAwardKind, RaOwnerState, RaPatchReference,
    RaPlayerGoal, RaPlayerGoalAssessment, RaPlayerGoalEvidenceGap, RaPlayerGoalKind,
    RaPlayerGoalSave, RaRankTracking, RaSavedGameSetProgress, RaSavedSetProgressGap,
    RaSavedSetProgressState, RaSetKind, RaSupportedFileImport, RaWebApi, ReconciliationProblem,
    ReconciliationReport, ScanIssuePageRequest, ScanJob, ScanJobPageRequest, ScanReport,
    WorkspaceBackup, WorkspaceInventoryComparison, WorkspaceReplacementReceipt,
    WorkspaceReplacementReview, WorkspaceRestorePlan, WorkspaceRestoreStatus,
    WorkspaceRestoreTarget, capabilities, inspect_portable_copies, inspect_portable_library,
    inspect_workspace_backup, preview_workspace_replacement, preview_workspace_replacement_undo,
    preview_workspace_restore, replace_workspace, restore_workspace_backup,
    undo_workspace_replacement,
};
use rabbitden_core::{
    DiscMemberVerification, DiscPlaylistTrackReview, DiscReference, RaPatchDownload, RaPreparation,
    inspect_retroarch,
};
use rabbitden_core::{RaSubsetChoice, RaSubsetChoiceSource, RaSubsetDefault, RaSubsetPreference};
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
use rabbitden_core::{RetroArchSelection, RetroArchSession};
use serde::Serialize;
#[cfg(any(target_os = "linux", windows))]
use std::path::Path;
use std::{
    io::{self, Write},
    num::NonZeroU32,
    path::PathBuf,
    process::ExitCode,
};

mod blind_mode;
mod cartridge_batch;
mod credentials;
#[cfg(any(target_os = "linux", windows))]
mod emulator_signals;
mod manual_unlock_draft;
mod memories;
mod nes_patch;
mod notification_profiles;
mod ppsspp;
mod prepared_copy_history;
mod ra_game_wrap_ups;
mod ra_library_shelf;
mod ra_read_limits;
mod ra_smart_library_shelf;
mod ra_working_on;
#[cfg(any(target_os = "linux", windows))]
mod retroarch;
mod retroarch_frontend_report;
mod saves;
mod studio_projects;
mod watch;

#[cfg(any(target_os = "linux", windows))]
#[derive(Args)]
struct RetroArchCopyArguments {
    copy_id: String,
    /// Game ID from the selected system’s imported Supported Game Hashes listing.
    #[arg(long)]
    page_game_id: NonZeroU32,
}

#[cfg(any(target_os = "linux", windows))]
impl RetroArchCopyArguments {
    fn selection<'a>(
        &'a self,
        executable: &'a Path,
        core: &'a Path,
    ) -> rabbitden_core::RetroArchSelection<'a> {
        rabbitden_core::RetroArchSelection {
            copy_id: &self.copy_id,
            expected_source_sha256: None,
            page_game_id: self.page_game_id.get(),
            executable,
            core,
            input_snapshot_id: None,
        }
    }
}

#[cfg(any(target_os = "linux", windows))]
#[derive(Args)]
struct RetroArchArguments {
    #[command(flatten)]
    copy: RetroArchCopyArguments,
    /// Path to the executable in a complete RetroArch installation you trust.
    #[arg(long)]
    executable: PathBuf,
    /// Path to the installed core.
    #[arg(long)]
    core: PathBuf,
}

#[cfg(any(target_os = "linux", windows))]
impl RetroArchArguments {
    fn selection(&self) -> rabbitden_core::RetroArchSelection<'_> {
        self.copy.selection(&self.executable, &self.core)
    }
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
#[derive(Args)]
struct RetroArchPathArguments {
    /// Path to the local RetroArch executable.
    #[arg(long, requires = "core")]
    executable: Option<PathBuf>,
    /// Path to the local libretro core for this system.
    #[arg(long, requires = "executable")]
    core: Option<PathBuf>,
}

#[derive(Parser)]
#[command(
    name = "raden",
    version,
    about = "RAbbitDen: your local game library",
    long_about = "RAbbitDen inventories local files without modifying them. SHA-256 fingerprints do not verify RetroAchievements compatibility. No network access or account is required."
)]
struct Arguments {
    /// Use the same storage as the stable or preview desktop application. Defaults to stable.
    #[arg(long, global = true, value_enum)]
    channel: Option<ChannelArgument>,
    /// Use this workspace directory instead of the default channel directory.
    #[arg(long, global = true, value_name = "DIRECTORY")]
    data_dir: Option<PathBuf>,
    /// Write JSON to stdout. watch-root writes one value per line.
    #[arg(long, global = true)]
    json: bool,
    #[command(flatten)]
    ra_read_limits: ra_read_limits::RaReadLimitArguments,
    #[command(subcommand)]
    command: Command,
}

#[derive(Clone, Copy, ValueEnum)]
enum ChannelArgument {
    Stable,
    Preview,
}

impl From<ChannelArgument> for Channel {
    fn from(value: ChannelArgument) -> Self {
        match value {
            ChannelArgument::Stable => Self::Stable,
            ChannelArgument::Preview => Self::Preview,
        }
    }
}

#[derive(Args)]
struct CartridgePatchArguments {
    /// Apply a local BPS file or a single patch in ZIP, 7z, or gzip.
    #[arg(long)]
    bps_patch: Option<PathBuf>,
    /// Download and apply a catalog BPS archive. Give the target RA hash if several targets match the listing.
    #[arg(long, conflicts_with = "bps_patch", value_name = "TARGET_MD5")]
    catalog_patch: Option<Option<String>>,
    /// Apply a local NES IPS file or a single IPS patch in ZIP, 7z, or gzip.
    #[arg(long, conflicts_with_all = ["bps_patch", "catalog_patch"], requires = "ips_source_sha256")]
    ips_patch: Option<PathBuf>,
    /// Expected SHA-256 of the decoded NES file the IPS patch was made for.
    #[arg(long, conflicts_with_all = ["bps_patch", "catalog_patch"], requires = "ips_patch", value_name = "SHA256")]
    ips_source_sha256: Option<String>,
}

#[derive(Args)]
struct RestoreDestination {
    /// Existing directory for the selected workspace.
    #[arg(required_unless_present = "to_channel")]
    directory: Option<PathBuf>,
    /// Select the default storage of this channel.
    #[arg(long, value_enum, conflicts_with_all = ["directory", "channel", "data_dir"])]
    to_channel: Option<ChannelArgument>,
}

impl RestoreDestination {
    fn target(&self) -> rabbitden_core::Result<WorkspaceRestoreTarget<'_>> {
        match (self.directory.as_deref(), self.to_channel) {
            (Some(directory), None) => Ok(WorkspaceRestoreTarget::Directory(directory)),
            (None, Some(channel)) => Ok(WorkspaceRestoreTarget::Channel(channel.into())),
            _ => Err(Error::WorkspaceRestoreUnavailable(
                "Choose a workspace directory or a destination channel",
            )),
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum AvailabilityArgument {
    Present,
    Missing,
}

#[derive(Clone, Copy, ValueEnum)]
enum DiagnosticSection {
    Runtime,
    Inventory,
    ScanJobs,
}

#[derive(Clone, Copy, ValueEnum)]
enum LaunchModeChoice {
    Casual,
    Hardcore,
    Clear,
}

#[derive(Clone, Copy, ValueEnum)]
enum SubsetChoiceArgument {
    Include,
    Exclude,
    Clear,
}

impl From<SubsetChoiceArgument> for Option<RaSubsetChoice> {
    fn from(choice: SubsetChoiceArgument) -> Self {
        match choice {
            SubsetChoiceArgument::Include => Some(RaSubsetChoice::Include),
            SubsetChoiceArgument::Exclude => Some(RaSubsetChoice::Exclude),
            SubsetChoiceArgument::Clear => None,
        }
    }
}

#[derive(Subcommand)]
enum RaAccountCommand {
    /// Show the locally selected RetroAchievements profile.
    Show,
    /// Choose a saved profile by its stable RetroAchievements account ULID.
    Select { account_ulid: String },
    /// Clear the local account choice.
    Clear,
}

#[derive(Clone, Copy, ValueEnum)]
enum PlayModeArgument {
    Casual,
    Hardcore,
}

impl From<PlayModeArgument> for PlayMode {
    fn from(mode: PlayModeArgument) -> Self {
        match mode {
            PlayModeArgument::Casual => Self::Casual,
            PlayModeArgument::Hardcore => Self::Hardcore,
        }
    }
}

#[derive(Subcommand)]
enum RaGoalCommand {
    /// Save a Beat goal for the selected set and mode.
    Beat {
        set_id: NonZeroU32,
        #[arg(long)]
        mode: PlayModeArgument,
    },
    /// Save a Complete goal for the selected set.
    Complete { set_id: NonZeroU32 },
    /// Save a Master goal for the selected set.
    Master { set_id: NonZeroU32 },
    /// Assess what remains against this profile’s saved achievement progress.
    Remaining,
    /// Clear this account's saved goal for the game.
    Clear,
}

#[derive(Subcommand)]
enum RaPublicSetRouteCommand {
    /// Read a saved route by parent game ID and set ID.
    Exact {
        game_id: NonZeroU32,
        set_id: NonZeroU32,
    },
    /// Read published achievement IDs from one saved parent game and set route.
    Achievements {
        game_id: NonZeroU32,
        set_id: NonZeroU32,
    },
    /// Read official Achievement Groups from one saved parent game and set route.
    Groups {
        game_id: NonZeroU32,
        set_id: NonZeroU32,
    },
    /// Read positive content advisories from one saved parent game and set route.
    Advisories {
        game_id: NonZeroU32,
        set_id: NonZeroU32,
    },
    /// List the saved parent game and set routes for a backing game.
    Backing {
        backing_game_id: NonZeroU32,
        #[arg(long, default_value_t = 50, value_parser = clap::value_parser!(u16).range(1..=100))]
        limit: u16,
        /// Continue from a cursor returned for this backing game.
        #[arg(long)]
        cursor: Option<String>,
    },
}

#[derive(Subcommand)]
enum RaLibraryGameCommand {
    /// Save a game from its default public page.
    Save {
        page: PathBuf,
        /// When you saved the page, including the time zone.
        #[arg(long, value_name = "TIMESTAMP")]
        captured_at: String,
    },
    /// Remove the game from Library and return a receipt for undo.
    Remove,
    /// Restore this game's exact removal using the receipt.
    Undo { removal_id: String },
}

impl From<LaunchModeChoice> for Option<PlayMode> {
    fn from(choice: LaunchModeChoice) -> Self {
        match choice {
            LaunchModeChoice::Casual => Some(PlayMode::Casual),
            LaunchModeChoice::Hardcore => Some(PlayMode::Hardcore),
            LaunchModeChoice::Clear => None,
        }
    }
}

impl From<AvailabilityArgument> for Availability {
    fn from(value: AvailabilityArgument) -> Self {
        match value {
            AvailabilityArgument::Present => Self::Present,
            AvailabilityArgument::Missing => Self::Missing,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum CatalogAchievements {
    Any,
    Published,
    None,
}

impl From<CatalogAchievements> for rabbitden_core::RaCatalogAchievementFilter {
    fn from(value: CatalogAchievements) -> Self {
        match value {
            CatalogAchievements::Any => Self::Any,
            CatalogAchievements::Published => Self::Published,
            CatalogAchievements::None => Self::None,
        }
    }
}

#[derive(Subcommand)]
#[command(defer = true)]
enum Command {
    /// Read and fingerprint every regular file below a directory. Sources stay untouched.
    Scan { path: PathBuf },
    /// Rescan a registered library folder under its existing root ID.
    RefreshRoot { root_id: String },
    /// Recheck every registered desktop folder regardless of filesystem notifications.
    Reconcile,
    /// Calculate an official RetroAchievements hash for a selected library copy.
    ProbeRaHash {
        copy_id: String,
        /// RetroAchievements system ID. Use 1 for Mega Drive / Genesis, 2 for Nintendo 64, 3 for Super Nintendo, 4 for Game Boy, 5 for Game Boy Advance, 6 for Game Boy Color, 7 for NES/Famicom, 8 for PC Engine HuCard, 10 for Sega 32X, 11 for Master System, 13 for Atari Lynx, 14 for Neo Geo Pocket / Color, 15 for Game Gear, 17 for Atari Jaguar, 18 for Nintendo DS, 23 for Odyssey2 / Videopac+, 24 for Pokémon Mini, 25 for Atari 2600, 27 for Arcade (.neo Neo Geo cartridge), 28 for Virtual Boy, 29 for MSX cartridge or CAS cassette, 33 for SG-1000, 37 for Amstrad CPC disk, 38 for Apple II DOS 3.3 or ProDOS floppy, 44 for ColecoVision, 45 for Intellivision ROM, 46 for Vectrex, 47 for PC-8000 / PC-8800 D88 disk, 51 for Atari 7800, 53 for WonderSwan / Color, 57 for Fairchild Channel F, 63 for Watara Supervision, 69 for Mega Duck / Cougar Boy, 71 for Arduboy, 72 for WASM-4, 73 for Arcadia 2001, 74 for Interton VC 4000, 75 for Elektor TV Games Computer, 78 for Nintendo DSi, 80 for Uzebox, or 81 for Famicom Disk System.
        #[arg(long)]
        system_id: u32,
    },
    /// Import a complete supported-hash listing for one supported cartridge game.
    ImportRaCapture { capture: PathBuf },
    /// Import the supported hashes from a saved public RetroAchievements HTML page.
    ImportRaHashPage {
        page: PathBuf,
        /// When you saved the page, including the time zone.
        #[arg(long, value_name = "TIMESTAMP")]
        captured_at: String,
        /// Candidate SHA-256 from the hash-page review.
        #[arg(long, requires = "reviewed_previous", value_name = "SHA256")]
        reviewed_capture: Option<String>,
        /// Saved SHA-256 from the review, or 'absent' for a first import.
        #[arg(long, requires = "reviewed_capture", value_name = "SHA256_OR_ABSENT")]
        reviewed_previous: Option<String>,
    },
    /// Review changes in a saved public Supported Game Hashes page before import.
    ReviewRaHashPage {
        page: PathBuf,
        /// When you saved the page, including the time zone.
        #[arg(long, value_name = "TIMESTAMP")]
        captured_at: String,
    },
    /// Preview the account, headings and IDs in an official RetroAchievements checklist link.
    PreviewRaChecklist {
        /// Game or achievement checklist HTTPS link.
        url: String,
        /// Read saved public evidence about exact game and set pairs.
        #[arg(long)]
        saved_set_routes: bool,
        /// Compare an achievement checklist with one exact set already in the workspace.
        #[arg(
            long,
            num_args = 2,
            value_names = ["GAME_ID", "SET_ID"],
            action = clap::ArgAction::Set,
            conflicts_with_all = ["saved_set_routes", "saved_set_page", "captured_at"]
        )]
        saved_set: Vec<NonZeroU32>,
        /// Compare an achievement checklist with a saved selected-set page.
        #[arg(
            long,
            value_name = "HTML",
            requires = "captured_at",
            conflicts_with = "saved_set_routes"
        )]
        saved_set_page: Option<PathBuf>,
        /// When you saved the selected-set page, including the time zone.
        #[arg(long, value_name = "TIMESTAMP", requires = "saved_set_page")]
        captured_at: Option<String>,
    },
    /// Inspect a saved public RetroAchievements game page.
    InspectRaGameOverview {
        page: PathBuf,
        /// When you saved the page, including the time zone.
        #[arg(long, value_name = "TIMESTAMP")]
        captured_at: String,
    },
    /// Inspect the parent game, backing game and selected set from a saved public page.
    InspectRaGameSetPage {
        page: PathBuf,
        /// When you saved the page, including the time zone.
        #[arg(long, value_name = "TIMESTAMP")]
        captured_at: String,
    },
    /// Save the route from a signed-out public game page with a selected set.
    ImportRaPublicSetRoute {
        page: PathBuf,
        /// When you saved the page, including the time zone.
        #[arg(long, value_name = "TIMESTAMP")]
        captured_at: String,
    },
    /// Look up saved public RetroAchievements set routes.
    RaPublicSetRoute {
        #[command(subcommand)]
        command: RaPublicSetRouteCommand,
    },
    /// Inspect the first page of a saved public RetroAchievements system catalog.
    InspectRaSystemGamePage {
        page: PathBuf,
        /// When you saved the page, including the time zone.
        #[arg(long, value_name = "TIMESTAMP")]
        captured_at: String,
    },
    /// Inspect all saved pages of one displayed RetroAchievements system catalog.
    InspectRaSystemGameCatalog {
        /// Saved system Games HTML pages, in any order.
        #[arg(required = true, num_args = 1..=32)]
        pages: Vec<PathBuf>,
        /// Read saved pages from the All Games view, including games without achievements.
        #[arg(long)]
        all_games: bool,
        /// When you collected these pages, including the time zone.
        #[arg(long, value_name = "TIMESTAMP")]
        captured_at: String,
    },
    /// Save a complete set of public All Games catalog pages in the workspace.
    ImportRaPublicCatalog {
        #[arg(required = true, num_args = 1..)]
        pages: Vec<PathBuf>,
        /// When you collected these pages, including the time zone.
        #[arg(long, value_name = "TIMESTAMP")]
        captured_at: String,
    },
    /// Search or page through the saved public catalog for a system.
    RaPublicCatalog {
        #[arg(long)]
        system_id: NonZeroU32,
        /// Search titles or enter the exact RetroAchievements game ID.
        #[arg(long)]
        query: Option<String>,
        /// Filter by whether games have published achievements.
        #[arg(long, value_enum, default_value = "any")]
        achievements: CatalogAchievements,
        #[arg(long, default_value = "50", value_parser = clap::value_parser!(u16).range(1..=100))]
        limit: u16,
        /// Continue with the cursor from the previous page.
        #[arg(long)]
        cursor: Option<String>,
        /// Draw one game from the complete filtered saved result.
        #[arg(long, conflicts_with_all = ["limit", "cursor"])]
        random: bool,
    },
    /// Compare selected game IDs in one saved public system catalog.
    RaPublicCatalogCompare {
        #[arg(long)]
        system_id: NonZeroU32,
        /// Compare these RetroAchievements game IDs in selection order.
        #[arg(required = true, num_args = 1..=100)]
        game_ids: Vec<NonZeroU32>,
    },
    /// Read the private cache for one saved RetroAchievements game icon.
    RaGameIcon {
        game_id: NonZeroU32,
        #[arg(long)]
        system_id: NonZeroU32,
        /// Fetch the official icon if the cache needs a refresh.
        #[arg(long, conflicts_with = "revalidate")]
        refresh: bool,
        /// Ask RetroAchievements to validate the icon even if it is still fresh.
        #[arg(long)]
        revalidate: bool,
    },
    /// Import a saved, unfiltered RetroAchievements Get Console IDs response.
    ImportRaSystems { capture: PathBuf },
    /// Show the saved RetroAchievements system roster.
    RaSystems,
    /// Import one captured game-index page for a RetroAchievements system, within the import limits.
    ImportRaGameIndex { capture: PathBuf },
    /// Refresh one page of a system's games and compatible hashes with the saved Web API key.
    RefreshRaGameIndex {
        system_id: u32,
        #[arg(long, default_value_t = 0)]
        offset: u32,
        #[arg(long, default_value_t = 50)]
        count: u16,
    },
    /// Import a complete captured achievement-set list for one RetroAchievements game.
    ImportRaGameSets { capture: PathBuf },
    /// Refresh the achievement sets for one game using the saved Web API key.
    RefreshRaGameSets { game_id: u32 },
    /// Show the saved achievement sets for one RetroAchievements game.
    RaGameSets { game_id: u32 },
    /// Review saved account progress for the canonical sets of a RetroAchievements game.
    RaGameSetProgress {
        game_id: NonZeroU32,
        /// Use this saved profile instead of the local account selection.
        #[arg(long, value_name = "ULID")]
        account: Option<String>,
    },
    /// Read saved set progress for the indexed owner of a Library copy.
    RaCopySetProgress {
        copy_id: String,
        /// RetroAchievements system ID used for the saved hash.
        #[arg(long)]
        system_id: NonZeroU32,
        /// Use this saved profile instead of the local account selection.
        #[arg(long, value_name = "ULID")]
        account: Option<String>,
    },
    /// Read the saved achievement sets for the game that owns a scanned copy.
    RaCopyGameSets {
        copy_id: String,
        /// RetroAchievements system ID used for the saved hash.
        #[arg(long)]
        system_id: NonZeroU32,
    },
    /// Show or save the local Bonus set default for an account.
    RaSubsetDefault {
        account_ulid: String,
        /// Include Bonus sets, exclude them, or clear the default.
        choice: Option<SubsetChoiceArgument>,
    },
    /// Show or save a local Bonus or Challenge set choice for one game.
    RaSubsetChoice {
        account_ulid: String,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
        /// Include the set, exclude it, or clear the game override.
        choice: Option<SubsetChoiceArgument>,
    },
    /// Manage a RetroAchievements Web API key in this device's credential store.
    RaCredentials {
        #[command(subcommand)]
        command: credentials::Command,
    },
    /// Import one captured RetroAchievements Supported Game Files response.
    ImportRaSupportedFiles { capture: PathBuf },
    /// Fetch one game's supported-file metadata using the stored Web API key.
    RefreshRaSupportedFiles { game_id: u32 },
    /// Download the listed BPS or IPS archive for one target hash.
    DownloadRaPatch {
        game_id: NonZeroU32,
        /// Target RetroAchievements hash from the imported Supported Game Files record.
        #[arg(long)]
        target_ra_hash: String,
        /// Path for the new ZIP or 7z file.
        #[arg(long)]
        output: PathBuf,
    },
    /// Look up and cache a RetroAchievements profile by name or account ULID.
    RefreshRaAccountProfile { identifier: String },
    /// Read a saved RetroAchievements profile by its stable account ULID.
    RaAccountProfile { account_ulid: String },
    /// Choose which saved profile RADen uses for progress.
    RaAccount {
        #[command(subcommand)]
        command: RaAccountCommand,
    },
    /// Refresh RetroAchievements progress and the highest game award for one account and game.
    RefreshRaGameProgress {
        game_id: u32,
        /// Use this account ULID instead of the local account selection.
        #[arg(long, value_name = "ULID")]
        account: Option<String>,
    },
    /// Show saved RetroAchievements progress for one account and game.
    RaGameProgress {
        game_id: u32,
        /// Use this account ULID instead of the local account selection.
        #[arg(long, value_name = "ULID")]
        account: Option<String>,
    },
    /// Read the saved earned dates for one RetroAchievements achievement.
    RaAchievementProgress {
        game_id: NonZeroU32,
        achievement_id: NonZeroU32,
        /// Use this account ULID instead of the local account selection.
        #[arg(long, value_name = "ULID")]
        account: Option<String>,
    },
    /// Browse saved achievement dates for one RetroAchievements game.
    RaAchievementProgressPage {
        game_id: NonZeroU32,
        /// Use this account ULID instead of the local account selection.
        #[arg(long, value_name = "ULID")]
        account: Option<String>,
        /// Number of achievements per page (1 to 100).
        #[arg(long, default_value_t = 50, value_parser = clap::value_parser!(u32).range(1..=100))]
        page_size: u32,
        /// Continue from the cursor printed by the previous page.
        #[arg(long)]
        cursor: Option<String>,
        /// Show earned achievements that have no saved Hardcore date.
        #[arg(long)]
        casual_to_hardcore: bool,
    },
    /// Read or change the local goal for a RetroAchievements game.
    RaGoal {
        game_id: NonZeroU32,
        /// Use this account ULID instead of the local account selection.
        #[arg(long, value_name = "ULID")]
        account: Option<String>,
        #[command(subcommand)]
        change: Option<RaGoalCommand>,
    },
    /// Manage Working on objectives for one profile and exact achievement set.
    RaWorkingOn(ra_working_on::Request),
    /// Save and read private wrap-ups for one profile and game.
    RaGameWrapUps(ra_game_wrap_ups::Request),
    /// Save local achievement notification choices for Everywhere, a device, a game, or a game on a device.
    NotificationProfiles {
        #[command(subcommand)]
        request: notification_profiles::Request,
    },
    /// Turn the global Blind spoiler choice on or off.
    Blind {
        #[command(subcommand)]
        request: blind_mode::Request,
    },
    /// Save private memories: a day, a title, a note, and an optional image.
    Memories {
        #[command(subcommand)]
        request: memories::Request,
    },
    /// Create, browse, archive, and restore local Studio drafts.
    StudioProjects {
        #[command(subcommand)]
        request: studio_projects::Request,
    },
    /// Browse one saved profile's RetroAchievements finish goals.
    RaGoals {
        /// Use this account ULID instead of the local account selection.
        #[arg(long, value_name = "ULID")]
        account: Option<String>,
        #[arg(long, default_value_t = 50, value_parser = clap::value_parser!(u16).range(1..=100))]
        limit: u16,
        /// Continue after the game ID printed by the previous page.
        #[arg(long)]
        after: Option<NonZeroU32>,
        /// Find a literal saved title substring or an exact RetroAchievements game ID.
        #[arg(long)]
        query: Option<String>,
    },
    /// Browse current Library membership for RetroAchievements games.
    RaLibraryGames {
        #[arg(long, default_value_t = 50, value_parser = clap::value_parser!(u16).range(1..=100))]
        limit: u16,
        /// Continue after the game ID returned by the previous page.
        #[arg(long)]
        after: Option<NonZeroU32>,
        /// Find a literal title substring or an exact RetroAchievements game ID.
        #[arg(long)]
        query: Option<String>,
        /// Preview matches in one exact RetroAchievements system without writing the workspace.
        #[arg(long)]
        system_id: Option<NonZeroU32>,
    },
    /// Save or read a smart shelf over active Library games.
    RaSmartLibraryShelf {
        #[command(subcommand)]
        command: ra_smart_library_shelf::Command,
    },
    /// Read or change Library membership for a RetroAchievements game.
    RaLibraryGame {
        game_id: NonZeroU32,
        #[command(subcommand)]
        change: Option<RaLibraryGameCommand>,
    },
    /// Organize saved Library games on named manual shelves.
    RaLibraryShelf {
        #[command(subcommand)]
        command: ra_library_shelf::Command,
    },
    /// Show the saved launch mode preference.
    LaunchMode {
        /// Use this RetroAchievements game ID to check for an override.
        #[arg(long)]
        game_id: Option<NonZeroU32>,
    },
    /// Save a launch mode preference in this workspace.
    SetLaunchMode {
        /// Choose a mode or clear the saved choice in the selected scope.
        mode: LaunchModeChoice,
        /// Save an override for this RetroAchievements game ID.
        #[arg(long)]
        game_id: Option<NonZeroU32>,
    },
    /// Read a game's supported hashes, labels, and declared patch references.
    RaSupportedFiles { game_id: u32 },
    /// Show the game owner recorded for a saved RetroAchievements hash.
    RaGameOwnership {
        copy_id: String,
        /// RetroAchievements system ID. Use 1 for Mega Drive / Genesis, 2 for Nintendo 64, 3 for Super Nintendo, 4 for Game Boy, 5 for Game Boy Advance, 6 for Game Boy Color, 7 for NES/Famicom, 8 for PC Engine HuCard, 10 for Sega 32X, 11 for Master System, 13 for Atari Lynx, 14 for Neo Geo Pocket / Color, 15 for Game Gear, 17 for Atari Jaguar, 18 for Nintendo DS, 23 for Odyssey2 / Videopac+, 24 for Pokémon Mini, 25 for Atari 2600, 27 for Arcade (.neo Neo Geo cartridge), 28 for Virtual Boy, 29 for MSX cartridge or CAS cassette, 33 for SG-1000, 37 for Amstrad CPC disk, 38 for Apple II DOS 3.3 or ProDOS floppy, 44 for ColecoVision, 45 for Intellivision ROM, 46 for Vectrex, 47 for PC-8000 / PC-8800 D88 disk, 51 for Atari 7800, 53 for WonderSwan / Color, 57 for Fairchild Channel F, 63 for Watara Supervision, 69 for Mega Duck / Cougar Boy, 71 for Arduboy, 72 for WASM-4, 73 for Arcadia 2001, 74 for Interton VC 4000, 75 for Elektor TV Games Computer, 78 for Nintendo DSi, 80 for Uzebox, or 81 for Famicom Disk System.
        #[arg(long)]
        system_id: u32,
    },
    /// Verify and save one local RetroAchievements hash, then check the imported catalog.
    IdentifyRaCopy {
        copy_id: String,
        /// RetroAchievements system ID. Use 1 for Mega Drive / Genesis, 2 for Nintendo 64, 3 for Super Nintendo, 4 for Game Boy, 5 for Game Boy Advance, 6 for Game Boy Color, 7 for NES/Famicom, 8 for PC Engine HuCard, 10 for Sega 32X, 11 for Master System, 13 for Atari Lynx, 14 for Neo Geo Pocket / Color, 15 for Game Gear, 17 for Atari Jaguar, 18 for Nintendo DS, 23 for Odyssey2 / Videopac+, 24 for Pokémon Mini, 25 for Atari 2600, 27 for Arcade (.neo Neo Geo cartridge), 28 for Virtual Boy, 29 for MSX cartridge or CAS cassette, 33 for SG-1000, 37 for Amstrad CPC disk, 38 for Apple II DOS 3.3 or ProDOS floppy, 44 for ColecoVision, 45 for Intellivision ROM, 46 for Vectrex, 47 for PC-8000 / PC-8800 D88 disk, 51 for Atari 7800, 53 for WonderSwan / Color, 57 for Fairchild Channel F, 63 for Watara Supervision, 69 for Mega Duck / Cougar Boy, 71 for Arduboy, 72 for WASM-4, 73 for Arcadia 2001, 74 for Interton VC 4000, 75 for Elektor TV Games Computer, 78 for Nintendo DSi, 80 for Uzebox, or 81 for Famicom Disk System.
        #[arg(long)]
        system_id: u32,
    },
    /// Write a separate image that matches a selected imported RA listing.
    PrepareRaCopy {
        copy_id: String,
        /// RetroAchievements system ID. Use 1 for Mega Drive / Genesis, 2 for Nintendo 64, 3 for Super Nintendo, 4 for Game Boy, 5 for Game Boy Advance, 6 for Game Boy Color, 7 for NES/Famicom, 8 for PC Engine HuCard, 10 for Sega 32X, 11 for Master System, 13 for Atari Lynx, 14 for Neo Geo Pocket / Color, 15 for Game Gear, 17 for Atari Jaguar, 18 for Nintendo DS, 23 for Odyssey2 / Videopac+, 24 for Pokémon Mini, 25 for Atari 2600, 27 for Arcade (.neo Neo Geo cartridge), 28 for Virtual Boy, 29 for MSX cartridge or CAS cassette, 33 for SG-1000, 37 for Amstrad CPC disk, 38 for Apple II DOS 3.3 or ProDOS floppy, 44 for ColecoVision, 45 for Intellivision ROM, 46 for Vectrex, 47 for PC-8000 / PC-8800 D88 disk, 51 for Atari 7800, 53 for WonderSwan / Color, 57 for Fairchild Channel F, 63 for Watara Supervision, 69 for Mega Duck / Cougar Boy, 71 for Arduboy, 72 for WASM-4, 73 for Arcadia 2001, 74 for Interton VC 4000, 75 for Elektor TV Games Computer, 78 for Nintendo DSi, 80 for Uzebox, or 81 for Famicom Disk System.
        #[arg(long)]
        system_id: u32,
        /// Game ID from the imported public Supported Game Hashes listing.
        #[arg(long)]
        page_game_id: NonZeroU32,
        /// Path for the new prepared image.
        #[arg(long)]
        output: PathBuf,
        #[command(flatten)]
        patch: CartridgePatchArguments,
    },
    /// Prepare selected cartridges and report the result of each item.
    PrepareRaBatch {
        /// JSON file with copy IDs, listings, outputs and optional local IPS, local BPS or catalog BPS patches.
        request: PathBuf,
        /// Recheck a saved JSON result and retry only unfinished items.
        #[arg(long, value_name = "REPORT")]
        retry_from: Option<PathBuf>,
        /// Save each completed item in a new checkpoint file.
        #[arg(long, value_name = "FILE")]
        checkpoint: Option<PathBuf>,
        /// Recheck the completed records in a saved checkpoint and continue the batch.
        #[arg(long, conflicts_with = "retry_from", value_name = "FILE")]
        resume_checkpoint: Option<PathBuf>,
    },
    /// Check the saved outputs of a preparation batch without retrying it.
    VerifyPreparedBatch {
        /// The original JSON batch request.
        request: PathBuf,
        /// A full saved JSON report or an interrupted checkpoint for that batch.
        report: PathBuf,
        /// Read the saved file as a checkpoint.
        #[arg(long)]
        from_checkpoint: bool,
    },
    /// Compare a selected cartridge with the bytes and RA hash in a saved preparation receipt.
    VerifyPreparedCopy {
        /// JSON result from a successful `prepare-ra-copy` or one batch item's `preparation`.
        receipt: PathBuf,
        /// Path to the prepared file to check.
        output: PathBuf,
    },
    /// Review a local NES patch and save a verified copy to preparation history.
    NesPatch {
        #[command(subcommand)]
        request: nes_patch::Request,
    },
    /// See saved preparation receipts and recover their copies.
    PreparedCopyHistory(prepared_copy_history::Request),
    /// Rebuild a missing copy from its recorded desktop preparation. Supply a patch option when the receipt used a patch.
    RebuildPreparedCopy {
        /// The exported desktop preparation receipt from this workspace.
        receipt: PathBuf,
        #[command(flatten)]
        patch: prepared_copy_history::RebuildPatchArguments,
    },
    /// Check that a listed cartridge runs in a local RetroArch installation.
    #[cfg(any(target_os = "linux", windows))]
    ProbeRetroarch {
        /// Use Game Boy and Gambatte on Linux. The default is NES/Famicom and FCEUmm.
        #[arg(long)]
        game_boy: bool,
        #[command(flatten)]
        selection: RetroArchArguments,
        #[command(flatten)]
        patch: CartridgePatchArguments,
    },
    /// Play a listed NES cartridge in an isolated RetroArch session without achievements.
    #[cfg(any(windows, all(target_os = "linux", target_arch = "x86_64")))]
    PlayRetroarch {
        #[command(flatten)]
        selection: RetroArchArguments,
        /// Keep a new SRAM snapshot in the workspace if RetroArch writes a save.
        #[arg(long)]
        keep_local_save: bool,
        /// Start with a save from this copy's RetroArch snapshot history.
        #[arg(
            long,
            requires = "keep_local_save",
            conflicts_with = "keep_checkpoint",
            value_name = "SNAPSHOT_ID"
        )]
        use_snapshot: Option<String>,
        /// Keep a new in-game checkpoint after a verified session.
        #[arg(long, conflicts_with = "keep_local_save")]
        keep_checkpoint: bool,
        /// Continue from an exact checkpoint for this copy and emulator build.
        #[arg(
            long,
            requires = "keep_checkpoint",
            conflicts_with = "keep_local_save",
            value_name = "SNAPSHOT_ID"
        )]
        use_checkpoint: Option<String>,
    },
    /// Play a verified Game Boy cartridge on Linux X11 or Windows x64.
    #[cfg(any(target_os = "linux", all(windows, target_arch = "x86_64")))]
    PlayRetroarchGameBoy {
        #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
        #[command(flatten)]
        selection: RetroArchArguments,
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        #[command(flatten)]
        copy: RetroArchCopyArguments,
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        #[command(flatten)]
        files: RetroArchPathArguments,
        /// Download and apply a catalog BPS archive. Give the target RA hash if several targets match.
        #[arg(long, value_name = "TARGET_MD5")]
        catalog_patch: Option<Option<String>>,
        /// Keep a battery save with the verified Linux x64 Gambatte setup.
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        #[arg(long, conflicts_with = "catalog_patch")]
        keep_local_save: bool,
        /// Load a saved snapshot for this copy and emulator setup.
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        #[arg(long, requires = "keep_local_save", conflicts_with_all = ["keep_checkpoint", "catalog_patch"], value_name = "SNAPSHOT_ID")]
        use_snapshot: Option<String>,
        /// Keep a checkpoint with the verified x64 Gambatte setup.
        #[cfg(all(any(target_os = "linux", windows), target_arch = "x86_64"))]
        #[arg(long, conflicts_with = "catalog_patch")]
        #[cfg_attr(target_os = "linux", arg(conflicts_with = "keep_local_save"))]
        keep_checkpoint: bool,
        /// Continue from an exact checkpoint for this copy and emulator build.
        #[cfg(all(any(target_os = "linux", windows), target_arch = "x86_64"))]
        #[arg(
            long,
            requires = "keep_checkpoint",
            conflicts_with = "catalog_patch",
            value_name = "SNAPSHOT_ID"
        )]
        #[cfg_attr(target_os = "linux", arg(conflicts_with = "keep_local_save"))]
        use_checkpoint: Option<String>,
        /// Play in Casual with the stored tracked sign-in (ADR 0007). RetroArch's
        /// own client signs in and submits unlocks; nothing is saved.
        #[cfg(all(windows, target_arch = "x86_64"))]
        #[arg(long, conflicts_with_all = ["catalog_patch", "keep_checkpoint"])]
        tracked: bool,
    },
    /// Play a verified raw Game Boy Color cartridge on Linux x64 X11 or Windows x64.
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    PlayRetroarchGameBoyColor {
        #[command(flatten)]
        selection: RetroArchArguments,
        /// Keep a battery save with the verified x64 Gambatte setup.
        #[arg(long)]
        keep_local_save: bool,
        /// Load a saved snapshot for this Game Boy Color copy and emulator setup.
        #[arg(
            long,
            requires = "keep_local_save",
            conflicts_with = "keep_checkpoint",
            value_name = "SNAPSHOT_ID"
        )]
        use_snapshot: Option<String>,
        /// Keep a checkpoint with the verified x64 Gambatte setup.
        #[arg(long, conflicts_with = "keep_local_save")]
        keep_checkpoint: bool,
        /// Continue from an exact checkpoint for this copy and emulator build.
        #[arg(
            long,
            requires = "keep_checkpoint",
            conflicts_with = "keep_local_save",
            value_name = "SNAPSHOT_ID"
        )]
        use_checkpoint: Option<String>,
    },
    /// Play a verified raw Super Nintendo cartridge on Linux x64 X11 or Windows x64.
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    PlayRetroarchSuperNintendo {
        #[command(flatten)]
        copy: RetroArchCopyArguments,
        #[command(flatten)]
        files: RetroArchPathArguments,
        /// Keep a checkpoint with the verified Snes9x setup.
        #[arg(long)]
        keep_checkpoint: bool,
        /// Continue from an exact checkpoint for this copy and emulator build.
        #[arg(long, requires = "keep_checkpoint", value_name = "SNAPSHOT_ID")]
        use_checkpoint: Option<String>,
    },
    /// Play a verified raw Game Boy Advance cartridge on Linux x64 X11 or Windows x64.
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    PlayRetroarchGameBoyAdvance {
        #[command(flatten)]
        copy: RetroArchCopyArguments,
        #[command(flatten)]
        files: RetroArchPathArguments,
        /// Keep a checkpoint with the verified mGBA setup.
        #[arg(long)]
        keep_checkpoint: bool,
        /// Continue from an exact checkpoint for this copy and emulator build.
        #[arg(long, requires = "keep_checkpoint", value_name = "SNAPSHOT_ID")]
        use_checkpoint: Option<String>,
    },
    /// Show or save the Linux x64 RetroArch and mGBA setup.
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    RetroarchGameBoyAdvanceSetup {
        #[command(flatten)]
        files: RetroArchPathArguments,
    },
    /// Show or save the Linux x64 RetroArch and Snes9x setup.
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    RetroarchSuperNintendoSetup {
        #[command(flatten)]
        files: RetroArchPathArguments,
    },
    /// Show or save the Linux x64 Debian RetroArch and Gambatte setup for managed Game Boy play.
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    RetroarchGameBoySetup {
        #[command(flatten)]
        files: RetroArchPathArguments,
    },
    /// Draft a website manual-unlock request for one RetroAchievements achievement.
    RaManualUnlockDraft(manual_unlock_draft::Request),
    /// Show local RetroArch observations and their saved listing context for a report.
    RetroarchSupportContext {
        /// Library copy ID whose current saved fingerprint to compare.
        copy_id: String,
    },
    /// Draft an issue you isolated to the RetroArch frontend.
    RetroarchFrontendReportDraft(retroarch_frontend_report::Request),
    /// Show the last verified RetroArch play for a copy's saved fingerprint.
    LastRetroarchPlay {
        /// ID of the library copy whose play record to read.
        copy_id: String,
    },
    /// Show the most recent verified RetroArch play for a current copy.
    RecentRetroarchPlay,
    /// Inspect a scanned PSP homebrew and a verified PPSSPP release without running either.
    InspectPpsspp {
        copy_id: String,
        /// The official PPSSPP 1.20.4 Windows x64 portable ZIP.
        #[arg(
            long,
            required_unless_present = "appimage",
            conflicts_with = "appimage"
        )]
        portable: Option<PathBuf>,
        /// The official PPSSPP 1.20.4 Linux x64 AppImage.
        #[arg(long)]
        appimage: Option<PathBuf>,
    },
    /// Play a verified raw PSP homebrew PBP or one PBP in a ZIP temporarily.
    #[cfg(all(any(target_os = "linux", windows), target_arch = "x86_64"))]
    PlayPpsspp {
        copy_id: String,
        #[cfg(windows)]
        #[arg(
            long = "portable",
            help = "The official PPSSPP 1.20.4 Windows x64 portable ZIP."
        )]
        release: PathBuf,
        #[cfg(target_os = "linux")]
        #[arg(
            long = "appimage",
            help = "The official Linux x64 AppImage for this session."
        )]
        release: Option<PathBuf>,
    },
    /// Show or save this channel's verified Linux PPSSPP AppImage.
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    PpssppAppimage { appimage: Option<PathBuf> },
    /// Save a copy of a local save file in the workspace.
    SaveSnapshot {
        /// ID of the library copy associated with the save.
        copy_id: String,
        /// Local save file of 8 MiB or less.
        path: PathBuf,
    },
    /// List the saved snapshots for one library copy.
    SaveSnapshots {
        copy_id: String,
        /// Continue with the next-before ID from the previous page.
        #[arg(long)]
        before: Option<String>,
    },
    /// Keep local Casual practice plans and attempt notes.
    PracticePlan {
        #[command(subcommand)]
        command: saves::practice::Request,
    },
    /// Compare a local file with a saved snapshot.
    CompareSaveSnapshot { snapshot_id: String, path: PathBuf },
    /// Verify and compare two saved snapshots.
    CompareSaveSnapshots { first_id: String, second_id: String },
    /// Verify a received save against a RAbbitDen handoff or restore receipt.
    VerifyRestoredSave { receipt: PathBuf, save: PathBuf },
    /// Verify a received save against a restore receipt and write it to an unused path.
    CopyRestoredSave {
        receipt: PathBuf,
        save: PathBuf,
        output: PathBuf,
    },
    /// Export or receive a reviewed RetroArch cartridge save.
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    CartridgeSaveHandoff {
        #[command(subcommand)]
        command: saves::handoff::Command,
    },
    /// Export or receive a selected checkpoint from your own qualified NES setup.
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    CheckpointHandoff {
        #[command(subcommand)]
        command: saves::handoff::Command,
    },
    /// Read or save the selected Linux channel's NES RetroArch and FCEUmm setup.
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    RetroarchNesSetup {
        #[command(flatten)]
        files: RetroArchPathArguments,
    },
    /// Find or export verified RetroArch files kept after a workspace save failed.
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    RetroarchRecovery {
        #[command(subcommand)]
        command: saves::RecoveryCommand,
    },
    /// Restore a saved snapshot to an unused path.
    RestoreSaveSnapshot {
        snapshot_id: String,
        output: PathBuf,
    },
    /// Write a new M3U from verified scanned disc files in the supplied order.
    ExportDiscPlaylist {
        /// Unused .m3u path in a folder containing all selected discs.
        output: PathBuf,
        /// Copy IDs for the discs, in order.
        #[arg(required = true, num_args = 1..=64)]
        copy_ids: Vec<String>,
    },
    /// Review the ordered disc references in a scanned M3U playlist.
    InspectDiscPlaylist {
        copy_id: String,
        /// Compare each indexed CCD, CUE, GDI, MDS, TOC or CHD file with its saved fingerprint.
        #[arg(long)]
        verify_members: bool,
        /// Also check CCD sidecars, CUE/GDI/TOC track files, declared MDF files, and CHD headers.
        #[arg(long)]
        verify_tracks: bool,
    },
    /// Review the files, tracks and indexes declared in a scanned CUE sheet.
    InspectDiscCue {
        copy_id: String,
        /// Compare each indexed file with its saved fingerprint.
        #[arg(long)]
        verify_files: bool,
    },
    /// Review the tracks named in a scanned Dreamcast GDI file.
    InspectDiscGdi {
        copy_id: String,
        /// Compare each indexed track file with its saved fingerprint.
        #[arg(long)]
        verify_files: bool,
    },
    /// Review the tracks and file references in a scanned cdrdao TOC.
    InspectDiscToc {
        copy_id: String,
        /// Compare each indexed file with its saved fingerprint.
        #[arg(long)]
        verify_files: bool,
    },
    /// Review the data and subchannel files for a scanned CloneCD control file.
    InspectDiscCcd {
        copy_id: String,
        /// Compare each indexed sidecar with its saved fingerprint.
        #[arg(long)]
        verify_files: bool,
    },
    /// Review the MDF data file declared by a scanned MDS version 1 descriptor.
    InspectDiscMds {
        copy_id: String,
        /// Compare the indexed data file with its saved fingerprint.
        #[arg(long)]
        verify_files: bool,
    },
    /// Review the declared length and continuation files of a scanned WBFS image.
    InspectDiscWbfs {
        copy_id: String,
        /// Compare each indexed continuation with its saved fingerprint.
        #[arg(long)]
        verify_files: bool,
    },
    /// Review USBExtreme split ISO entries from a scanned ul.cfg.
    InspectDiscUsbExtreme {
        copy_id: String,
        /// Select one numbered entry to review its part files.
        #[arg(long, value_name = "NUMBER")]
        entry: Option<usize>,
        /// Compare each indexed part with its saved fingerprint.
        #[arg(long, requires = "entry")]
        verify_files: bool,
    },
    /// Review the declared disc order of a scanned PlayStation PBP.
    InspectDiscPbp { copy_id: String },
    /// Review the declared geometry and parent requirement of a scanned CHD v5 image.
    InspectDiscChd {
        copy_id: String,
        /// Compare the required parent SHA-1 with a second scanned CHD copy.
        #[arg(long, value_name = "COPY_ID")]
        parent_copy: Option<String>,
    },
    /// Read the version of a trusted RetroArch executable and inspect the selected core files.
    InspectRetroarch {
        #[arg(long)]
        executable: PathBuf,
        #[arg(long)]
        core: PathBuf,
        #[arg(long)]
        core_info: PathBuf,
    },
    /// Match a saved RetroAchievements hash against the current imported catalog.
    RaIdentity {
        copy_id: String,
        /// RetroAchievements system ID. Use 1 for Mega Drive / Genesis, 2 for Nintendo 64, 3 for Super Nintendo, 4 for Game Boy, 5 for Game Boy Advance, 6 for Game Boy Color, 7 for NES/Famicom, 8 for PC Engine HuCard, 10 for Sega 32X, 11 for Master System, 13 for Atari Lynx, 14 for Neo Geo Pocket / Color, 15 for Game Gear, 17 for Atari Jaguar, 18 for Nintendo DS, 23 for Odyssey2 / Videopac+, 24 for Pokémon Mini, 25 for Atari 2600, 27 for Arcade (.neo Neo Geo cartridge), 28 for Virtual Boy, 29 for MSX cartridge or CAS cassette, 33 for SG-1000, 37 for Amstrad CPC disk, 38 for Apple II DOS 3.3 or ProDOS floppy, 44 for ColecoVision, 45 for Intellivision ROM, 46 for Vectrex, 47 for PC-8000 / PC-8800 D88 disk, 51 for Atari 7800, 53 for WonderSwan / Color, 57 for Fairchild Channel F, 63 for Watara Supervision, 69 for Mega Duck / Cougar Boy, 71 for Arduboy, 72 for WASM-4, 73 for Arcadia 2001, 74 for Interton VC 4000, 75 for Elektor TV Games Computer, 78 for Nintendo DSi, 80 for Uzebox, or 81 for Famicom Disk System.
        #[arg(long)]
        system_id: u32,
    },
    /// Review saved RetroAchievements identities for 1 to 50 selected copies.
    RaIdentityBatch {
        /// Copy IDs in the order you want to review them.
        #[arg(required = true, num_args = 1..=50)]
        copy_ids: Vec<String>,
        /// RetroAchievements system ID shared by these copies.
        #[arg(long)]
        system_id: NonZeroU32,
    },
    /// Inspect all saved public listings that match one RetroAchievements system and hash.
    RaListingMatches {
        ra_hash: String,
        #[arg(long)]
        system_id: NonZeroU32,
        /// Number of listings per page, from 1 to 50.
        #[arg(long, default_value_t = 50)]
        page_size: u16,
        /// Continue with the nextCursor value from the previous page.
        #[arg(long)]
        cursor: Option<String>,
    },
    /// Find current saved raw copies matching one RetroAchievements system and hash.
    RaRawCopyMatches {
        ra_hash: String,
        #[arg(long)]
        system_id: NonZeroU32,
        /// Number of copies per page, from 1 to 50.
        #[arg(long, default_value_t = 50)]
        page_size: u16,
        /// Continue with the nextCursor value from the previous page.
        #[arg(long)]
        cursor: Option<String>,
    },
    /// Review saved RetroAchievements identities in a registered desktop folder.
    RaIdentityFolder {
        /// Folder ID from library-overview.
        root_id: String,
        /// RetroAchievements system ID to use for this review.
        #[arg(long)]
        system_id: NonZeroU32,
        /// Number of files to review per page, from 1 to 50.
        #[arg(long, default_value_t = 50)]
        page_size: u16,
        /// Continue from the previous page's inventory cursor.
        #[arg(long)]
        cursor: Option<String>,
    },
    /// Keep one registered desktop folder current while this command runs.
    WatchRoot {
        root_id: String,
        /// Seconds between full checks even when the filesystem sends no events.
        #[arg(long, default_value = "900")]
        reconcile_seconds: std::num::NonZeroU32,
        /// Use periodic checks without subscribing to filesystem notifications.
        #[arg(long)]
        periodic_only: bool,
    },
    /// Rebind a library root to its new folder and scan it under the same root ID.
    Rebind { root_id: String, path: PathBuf },
    /// Locate missing media in its registered folder. ZIP support covers originals from saved preparations and PSP homebrew archives.
    RelinkCartridge {
        copy_id: String,
        source_sha256: String,
        path: PathBuf,
    },
    /// Read one page of scan attempts, newest first.
    ScanJobs {
        /// Number of attempts per page.
        #[arg(long, default_value_t = 50)]
        page_size: u16,
        /// Continue from the previous page's cursor in this workspace.
        #[arg(long)]
        cursor: Option<String>,
    },
    /// Read one page of saved diagnostics for a scan attempt.
    ScanIssues {
        job_id: String,
        /// Number of diagnostics per page.
        #[arg(long, default_value_t = 50)]
        page_size: u16,
        /// Continue from the previous page's cursor for the same attempt.
        #[arg(long)]
        cursor: Option<String>,
    },
    /// Request cancellation before a scan publishes its inventory.
    CancelScan { job_id: String },
    /// Start a new attempt for a cancelled, interrupted or failed scan.
    RetryScan { job_id: String },
    /// Show saved inventory, including history for missing files.
    Library,
    /// Summarize saved file counts by library root.
    LibraryOverview,
    /// Write a private local recovery backup to a new file.
    BackupWorkspace { destination: PathBuf },
    /// Produce an official checklist link from an explicit selection and preview its public contents.
    ExportRaChecklistLink {
        /// JSON file containing the checklist kind, target account, headings and chosen references.
        selection: PathBuf,
    },
    /// Verify a local workspace backup and show its origin and inventory counts.
    InspectBackup { path: PathBuf },
    /// Export desktop folder and copy identities without device paths or scan results.
    ExportLibrary { destination: PathBuf },
    /// Verify a portable library file and list its desktop folder IDs.
    InspectLibraryExport {
        path: PathBuf,
        /// Show the relative copy paths under this folder ID.
        #[arg(long)]
        root: Option<String>,
        /// Continue from the ID printed by the preceding page.
        #[arg(long)]
        after: Option<String>,
        /// Require the export to match a previously reviewed fingerprint.
        #[arg(long)]
        fingerprint: Option<String>,
    },
    /// Bind a folder from a portable export to a local directory before scanning.
    BindLibraryRoot {
        export: PathBuf,
        root_id: String,
        directory: PathBuf,
        /// Require the export to match a previously reviewed fingerprint.
        #[arg(long)]
        fingerprint: Option<String>,
    },
    /// Preview restoring a backup into an unused workspace.
    PreviewRestore {
        path: PathBuf,
        #[command(flatten)]
        destination: RestoreDestination,
    },
    /// Restore a backup into an unused workspace using its reviewed fingerprint.
    RestoreWorkspace {
        path: PathBuf,
        #[command(flatten)]
        destination: RestoreDestination,
        /// Fingerprint printed by preview-restore for this backup and destination.
        #[arg(long)]
        fingerprint: String,
    },
    /// Review a replacement for an occupied workspace against that workspace's saved backup.
    PreviewReplace {
        path: PathBuf,
        #[command(flatten)]
        destination: RestoreDestination,
        /// Backup of the occupied workspace's current contents.
        #[arg(long)]
        preserved_backup: PathBuf,
    },
    /// Replace an occupied workspace only if the reviewed destination still matches its backup.
    ReplaceWorkspace {
        path: PathBuf,
        #[command(flatten)]
        destination: RestoreDestination,
        /// Backup of the occupied workspace used in the review.
        #[arg(long)]
        preserved_backup: PathBuf,
        /// Fingerprint printed by preview-replace for these backups and this destination.
        #[arg(long)]
        fingerprint: String,
    },
    /// Review undoing the latest occupied workspace replacement.
    PreviewUndoReplacement {
        previous_backup: PathBuf,
        #[command(flatten)]
        destination: RestoreDestination,
        /// Backup installed by the replacement.
        #[arg(long)]
        installed_backup: PathBuf,
    },
    /// Undo the latest reviewed replacement while the workspace remains unchanged.
    UndoReplacement {
        previous_backup: PathBuf,
        #[command(flatten)]
        destination: RestoreDestination,
        /// Backup installed by the replacement.
        #[arg(long)]
        installed_backup: PathBuf,
        /// Fingerprint printed by preview-undo-replacement.
        #[arg(long)]
        fingerprint: String,
    },
    /// Preview redacted diagnostics or save the exact preview to a new local file.
    Diagnostics {
        /// Groups to include in the diagnostic report.
        #[arg(long, value_enum, value_delimiter = ',', default_value = "runtime")]
        include: Vec<DiagnosticSection>,
        /// New JSON file to create after review.
        #[arg(long, requires = "fingerprint")]
        output: Option<PathBuf>,
        /// Fingerprint returned by the diagnostic preview.
        #[arg(long, requires = "output")]
        fingerprint: Option<String>,
    },
    /// Read one indexed page of the inventory.
    LibraryPage {
        /// Number of files per page.
        #[arg(long, default_value_t = 50)]
        page_size: u16,
        /// Continue from the previous page's cursor with the same filters.
        #[arg(long)]
        cursor: Option<String>,
        /// Show files from one logical library root.
        #[arg(long)]
        root: Option<String>,
        /// Restrict the page to present or missing files.
        #[arg(long, value_enum)]
        availability: Option<AvailabilityArgument>,
        /// Find a literal filename or relative-path fragment, ignoring case.
        #[arg(long)]
        query: Option<String>,
    },
    /// Show implemented capabilities and the local database location without creating a database.
    Doctor,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DoctorReport {
    application: &'static str,
    version: &'static str,
    platform: &'static str,
    channel: Option<&'static str>,
    application_id: Option<&'static str>,
    data_directory: String,
    config_directory: Option<String>,
    cache_directory: Option<String>,
    database_path: String,
    database_exists: bool,
    capabilities: rabbitden_core::Capabilities,
    network_required: bool,
    telemetry: bool,
}

pub fn main_entry() -> ExitCode {
    let args = match Arguments::try_parse() {
        Ok(args) => args,
        Err(error) => {
            if !matches!(
                error.kind(),
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
            ) && let Some(command) = std::env::args_os().skip(1).find(|argument| {
                argument == "ra-credentials"
                    || argument == "refresh-ra-supported-files"
                    || argument == "refresh-ra-account-profile"
                    || argument == "ra-account-profile"
                    || argument == "refresh-ra-game-progress"
                    || argument == "refresh-ra-game-sets"
                    || argument == "refresh-ra-game-index"
                    || argument == "ra-game-progress"
                    || argument == "ra-account"
                    || argument == "ra-subset-default"
                    || argument == "ra-subset-choice"
            }) {
                // Clap's normal diagnostic includes unexpected arguments verbatim.
                let hint = if command == "ra-subset-default" {
                    "Invalid subset preference command. Use raden ra-subset-default --help for syntax."
                } else if command == "ra-subset-choice" {
                    "Invalid subset preference command. Use raden ra-subset-choice --help for syntax."
                } else if command == "refresh-ra-game-sets" {
                    "Invalid game set refresh. Use raden refresh-ra-game-sets --help for syntax."
                } else if command == "refresh-ra-game-index" {
                    "Invalid game index refresh. Use raden refresh-ra-game-index --help for syntax."
                } else {
                    "Invalid credential command. Use raden --help for syntax."
                };
                eprintln!("{hint}");
                return ExitCode::from(2);
            }
            error.exit();
        }
    };
    if args.channel.is_some() && args.data_dir.is_some() {
        Arguments::command()
            .error(
                ErrorKind::ArgumentConflict,
                "Choose either --channel or --data-dir",
            )
            .exit();
    }
    let json_output = args.json;
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("Could not initialize the local runtime: {error}");
            return ExitCode::FAILURE;
        }
    };
    let streaming = matches!(args.command, Command::WatchRoot { .. });
    match runtime.block_on(run(args)) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            if json_output {
                let recording_code = match &error {
                    Error::ScanFailureRecording { recording, .. } => Some(recording.code()),
                    _ => None,
                };
                let result = serde_json::json!({"error": {
                    "code": error.code(),
                    "message": error.to_string(),
                    "recordingCode": recording_code,
                }});
                // stdout stays a parseable JSON result even for application errors.
                let _ = write_json(&result, streaming);
            } else {
                let message = error.to_string();
                let message = if matches!(
                    error,
                    Error::Io { .. } | Error::BackupDestinationInUse(_) | Error::UnsupportedPath(_)
                ) {
                    terminal_label(&message)
                } else {
                    message
                };
                eprintln!("{}: {message}", error.code());
            }
            ExitCode::FAILURE
        }
    }
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
async fn run_raw_play(
    library: &rabbitden_core::Library,
    channel: Option<Channel>,
    copy: &RetroArchCopyArguments,
    raw_play: Option<&(retroarch::RawPlay, (PathBuf, PathBuf))>,
    session: RetroArchSession,
    input_snapshot_id: Option<&str>,
    json: bool,
) -> rabbitden_core::Result<u8> {
    let (system, (executable, core)) = raw_play.ok_or(Error::InvalidEmulatorInstallation(
        "Choose a RetroArch setup first",
    ))?;
    retroarch::run_raw(
        library,
        channel,
        RetroArchSelection {
            input_snapshot_id,
            ..copy.selection(executable, core)
        },
        *system,
        session,
        json,
    )
    .await
}

async fn run(args: Arguments) -> rabbitden_core::Result<u8> {
    let ra_read_limits = args.ra_read_limits.overrides();
    match &args.command {
        Command::StudioProjects {
            request: studio_projects::Request::ReplayTrigger { trigger, fixture },
        } => return studio_projects::replay_trigger(trigger, fixture, args.json).await,
        Command::RaManualUnlockDraft(request) => {
            return manual_unlock_draft::run(request, args.json);
        }
        Command::StudioProjects {
            request: studio_projects::Request::ValidateTrigger { file },
        } => return studio_projects::validate_trigger(file, args.json).await,
        Command::StudioProjects {
            request: studio_projects::Request::ReviewUserTrigger(selection),
        } => return studio_projects::review_user_trigger(selection, args.json).await,
        Command::StudioProjects {
            request:
                studio_projects::Request::ExportUserTrigger {
                    selection,
                    output,
                    source_sha256,
                    output_sha256,
                },
        } => {
            return studio_projects::export_user_trigger(
                selection,
                output,
                source_sha256,
                output_sha256,
                args.json,
            )
            .await;
        }
        Command::VerifyPreparedBatch {
            request,
            report,
            from_checkpoint,
        } => {
            use rabbitden_core::RaPreparationBatchResume as Resume;
            let previous = if *from_checkpoint {
                Resume::Checkpoint(report.clone())
            } else {
                Resume::Report(report.clone())
            };
            return cartridge_batch::verify(request, previous, ra_read_limits, args.json).await;
        }
        Command::ExportRaChecklistLink { selection } => {
            let preview = rabbitden_core::export_ra_checklist_link(selection).await?;
            if args.json {
                emit_json(&preview)?;
            } else {
                print_ra_checklist(&preview, None);
                println!("\nShare link");
                println!("{}", preview.source_url);
            }
            return Ok(0);
        }
        Command::VerifyPreparedCopy { receipt, output } => {
            use rabbitden_core::RaPreparedVerificationState as State;

            let report = rabbitden_core::verify_prepared_copy_with_limit_overrides(
                receipt,
                output,
                ra_read_limits,
            )
            .await?;
            if args.json {
                emit_json(&report)?;
            } else {
                print_prepared_verification(&report.state);
            }
            return Ok(u8::from(!matches!(report.state, State::Verified { .. })));
        }
        Command::RetroarchFrontendReportDraft(request) => {
            let location = match &args.data_dir {
                Some(directory) => LibraryLocation::Explicit(directory.join("library.sqlite3")),
                None => {
                    LibraryLocation::Channel(args.channel.map_or(Channel::Stable, Channel::from))
                }
            };
            return retroarch_frontend_report::run(&location, request, args.json).await;
        }
        Command::VerifyRestoredSave { receipt, save } => {
            return saves::verify_restored(receipt, save, args.json).await;
        }
        Command::PreviewRaChecklist {
            url,
            saved_set_routes,
            saved_set,
            saved_set_page,
            captured_at,
        } => {
            if let (Some(page), Some(captured_at)) = (saved_set_page, captured_at.as_deref()) {
                let review = rabbitden_core::preview_ra_achievement_checklist_in_saved_set(
                    url,
                    page,
                    captured_at,
                )
                .await?;
                if args.json {
                    emit_json(&review)?;
                } else {
                    print_achievement_checklist_set_review(&review);
                }
                return Ok(0);
            }
            let location = match &args.data_dir {
                Some(directory) => LibraryLocation::Explicit(directory.join("library.sqlite3")),
                None => {
                    LibraryLocation::Channel(args.channel.map_or(Channel::Stable, Channel::from))
                }
            };
            if let [game_id, set_id] = saved_set.as_slice() {
                let review = location
                    .preview_ra_achievement_checklist_in_stored_set(url, *game_id, *set_id)
                    .await?;
                if args.json {
                    emit_json(&review)?;
                } else {
                    print_achievement_checklist_stored_set_review(&review);
                }
                return Ok(0);
            }
            let preview = rabbitden_core::preview_ra_checklist(url)?;
            let routes = if *saved_set_routes {
                Some(
                    location
                        .preview_saved_checklist_set_routes(&preview)
                        .await?,
                )
            } else {
                None
            };
            if args.json {
                if let Some(routes) = &routes {
                    #[derive(Serialize)]
                    #[serde(rename_all = "camelCase")]
                    struct AmbiguousSetGroup {
                        group_number: usize,
                        set_ids: std::collections::BTreeSet<u32>,
                    }

                    #[derive(Serialize)]
                    #[serde(rename_all = "camelCase")]
                    struct PreviewWithRoutes<'a> {
                        #[serde(flatten)]
                        preview: &'a rabbitden_core::RaChecklistPreview,
                        saved_set_routes: &'a [rabbitden_core::RaChecklistSavedSetRoute],
                        #[serde(skip_serializing_if = "Vec::is_empty")]
                        ambiguous_set_groups: Vec<AmbiguousSetGroup>,
                    }
                    let ambiguous_set_groups = preview
                        .groups
                        .iter()
                        .enumerate()
                        .filter_map(|(index, group)| {
                            let set_ids = group.ambiguous_set_ids();
                            (!set_ids.is_empty()).then_some(AmbiguousSetGroup {
                                group_number: index + 1,
                                set_ids,
                            })
                        })
                        .collect();
                    emit_json(&PreviewWithRoutes {
                        preview: &preview,
                        saved_set_routes: routes,
                        ambiguous_set_groups,
                    })?;
                } else {
                    emit_json(&preview)?;
                }
            } else {
                print_ra_checklist(&preview, routes.as_deref());
            }
            return Ok(0);
        }
        Command::InspectRaGameOverview { page, captured_at } => {
            let game = rabbitden_core::inspect_ra_public_game_overview(page, captured_at).await?;
            if args.json {
                emit_json(&game)?;
            } else {
                print_public_game_overview(game);
            }
            return Ok(0);
        }
        Command::InspectRaGameSetPage { page, captured_at } => {
            let report = rabbitden_core::inspect_ra_public_game_set_page(page, captured_at).await?;
            if args.json {
                emit_json(&report)?;
            } else {
                println!(
                    "Selected set {} uses backing game {}.",
                    report.selected_set_id, report.backing_game_id
                );
                if let Some(ids) = report.published_achievement_ids {
                    println!(
                        "Saved selected set contains {} published achievement IDs.",
                        ids.len()
                    );
                } else {
                    println!("Published achievement IDs are unavailable in this capture.");
                }
                if let Some(grouping) = report.achievement_groups {
                    print_public_achievement_groups(&grouping);
                } else {
                    println!("Achievement Groups are unavailable in this capture.");
                }
                print_public_game_overview(report.game);
            }
            return Ok(0);
        }
        Command::InspectRaSystemGamePage { page, captured_at } => {
            let catalog =
                rabbitden_core::inspect_ra_public_system_game_page(page, captured_at).await?;
            if args.json {
                emit_json(&catalog)?;
            } else {
                println!(
                    "{} (RetroAchievements system {})",
                    catalog.system_name, catalog.system_id
                );
                println!(
                    "First page of {}. {} games shown here, {} in the displayed list.",
                    catalog.last_page,
                    catalog.games.len(),
                    catalog.displayed_total,
                );
                if let Some(total) = catalog.unfiltered_total {
                    println!("{total} games before filtering.");
                }
                println!(
                    "Captured {} from {}",
                    catalog.captured_at, catalog.source_url
                );
                for game in catalog.games {
                    print_public_catalog_game(&game);
                }
            }
            return Ok(0);
        }
        Command::InspectRaSystemGameCatalog {
            pages,
            all_games,
            captured_at,
        } => {
            use rabbitden_core::RaPublicSystemCatalogScope;

            let scope = if *all_games {
                RaPublicSystemCatalogScope::AllGames
            } else {
                RaPublicSystemCatalogScope::Published
            };
            let catalog =
                rabbitden_core::inspect_ra_public_system_game_catalog(pages, captured_at, scope)
                    .await?;
            if args.json {
                emit_json(&catalog)?;
            } else {
                println!(
                    "{} (RetroAchievements system {})",
                    catalog.system_name, catalog.system_id
                );
                let scope_description = match scope {
                    RaPublicSystemCatalogScope::Published => "games with published achievements",
                    RaPublicSystemCatalogScope::AllGames => "games in the All Games view",
                };
                println!(
                    "{} {} across {} saved pages.",
                    catalog.displayed_total,
                    scope_description,
                    catalog.pages.len()
                );
                if scope == RaPublicSystemCatalogScope::Published
                    && let Some(total) = catalog.unfiltered_total
                {
                    println!("{total} games before filtering.");
                }
                println!(
                    "Captured {} from {}",
                    catalog.captured_at, catalog.source_url
                );
                for game in catalog.games {
                    print_public_catalog_game(&game);
                }
            }
            return Ok(0);
        }
        Command::CopyRestoredSave {
            receipt,
            save,
            output,
        } => {
            return saves::copy_restored(receipt, save, output, args.json).await;
        }
        Command::InspectRetroarch {
            executable,
            core,
            core_info,
        } => {
            let evidence =
                inspect_retroarch(executable.clone(), core.clone(), core_info.clone()).await?;
            if args.json {
                emit_json(&evidence)?;
            } else {
                println!(
                    "RetroArch {} on {} {}",
                    evidence.build.version, evidence.host_os, evidence.host_architecture
                );
                if let Some(revision) = evidence.build.git_revision {
                    println!("Reported Git revision {revision}");
                }
                println!("Executable SHA-256 {}", evidence.executable_sha256);
                println!("Core SHA-256 {}", evidence.core_sha256);
                println!("Core metadata SHA-256 {}", evidence.core_info_sha256);
                println!(
                    "Core metadata declares {:?} for {:?}",
                    evidence.core_declaration.core_name, evidence.core_declaration.system_id
                );
                println!(
                    "Declared extensions {}",
                    evidence.core_declaration.supported_extensions.join(", ")
                );
            }
            return Ok(0);
        }
        Command::RaCredentials { command } => {
            let location = match (&args.data_dir, args.channel) {
                (Some(path), _) => LibraryLocation::Explicit(path.join("library.sqlite3")),
                (None, channel) => {
                    LibraryLocation::Channel(channel.map_or(Channel::Stable, Channel::from))
                }
            };
            return credentials::run(command, &location, args.json).await;
        }
        Command::InspectBackup { path } => {
            return backup_output(&inspect_workspace_backup(path).await?, args.json);
        }
        Command::InspectLibraryExport {
            path,
            root,
            after,
            fingerprint,
        } => {
            if let Some(root) = root {
                return portable_copies_output(
                    &inspect_portable_copies(path, root, after.as_deref(), fingerprint.as_deref())
                        .await?,
                    args.json,
                );
            }
            return portable_output(
                &inspect_portable_library(path, after.as_deref(), fingerprint.as_deref()).await?,
                args.json,
            );
        }
        Command::PreviewRestore { path, destination } => {
            return restore_output(
                &preview_workspace_restore(path, destination.target()?).await?,
                args.json,
            );
        }
        Command::RestoreWorkspace {
            path,
            destination,
            fingerprint,
        } => {
            return restore_output(
                &restore_workspace_backup(path, destination.target()?, fingerprint).await?,
                args.json,
            );
        }
        Command::PreviewReplace {
            path,
            destination,
            preserved_backup,
        } => {
            return replacement_review_output(
                &preview_workspace_replacement(path, preserved_backup, destination.target()?)
                    .await?,
                "Replacement fingerprint",
                args.json,
            );
        }
        Command::ReplaceWorkspace {
            path,
            destination,
            preserved_backup,
            fingerprint,
        } => {
            return replacement_receipt_output(
                &replace_workspace(path, preserved_backup, destination.target()?, fingerprint)
                    .await?,
                "Replaced workspace",
                args.json,
            );
        }
        Command::PreviewUndoReplacement {
            previous_backup,
            destination,
            installed_backup,
        } => {
            return replacement_review_output(
                &preview_workspace_replacement_undo(
                    previous_backup,
                    installed_backup,
                    destination.target()?,
                )
                .await?,
                "Undo fingerprint",
                args.json,
            );
        }
        Command::UndoReplacement {
            previous_backup,
            destination,
            installed_backup,
            fingerprint,
        } => {
            return replacement_receipt_output(
                &undo_workspace_replacement(
                    previous_backup,
                    installed_backup,
                    destination.target()?,
                    fingerprint,
                )
                .await?,
                "Undid workspace replacement",
                args.json,
            );
        }
        _ => {}
    }
    let channel = args
        .data_dir
        .is_none()
        .then_some(args.channel.map_or(Channel::Stable, Channel::from));
    if let Command::Diagnostics {
        include,
        output,
        fingerprint,
    } = &args.command
    {
        let location = match &args.data_dir {
            Some(data_dir) => LibraryLocation::Explicit(data_dir.join("library.sqlite3")),
            None => LibraryLocation::Channel(channel.unwrap_or(Channel::Stable)),
        };
        let selection = DiagnosticSelection {
            runtime: include
                .iter()
                .any(|section| matches!(section, DiagnosticSection::Runtime)),
            inventory: include
                .iter()
                .any(|section| matches!(section, DiagnosticSection::Inventory)),
            scan_jobs: include
                .iter()
                .any(|section| matches!(section, DiagnosticSection::ScanJobs)),
        };
        let preview =
            if let Some((output, fingerprint)) = output.as_ref().zip(fingerprint.as_deref()) {
                location
                    .export_diagnostics(selection, fingerprint, output)
                    .await?
            } else {
                location.preview_diagnostics(selection).await?
            };
        emit_json(&preview)?;
        return Ok(0);
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    if let Command::PpssppAppimage { appimage } = &args.command {
        let channel = channel.ok_or(rabbitden_core::Error::InvalidEmulatorInstallation(
            "Choose the Stable or Preview channel to save a PPSSPP AppImage",
        ))?;
        let selected = if let Some(path) = appimage {
            Some(rabbitden_core::save_ppsspp_appimage(channel, path.clone()).await?)
        } else {
            rabbitden_core::read_ppsspp_appimage(channel).await?
        };
        if args.json {
            emit_json(&selected)?;
        } else if let Some(path) = selected {
            println!("PPSSPP AppImage for {}: {path}", channel.name());
        } else {
            println!("No PPSSPP AppImage is saved for {}.", channel.name());
        }
        return Ok(0);
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    if let Command::RetroarchGameBoySetup { files } = &args.command {
        return retroarch::linux_setup(channel, files, retroarch::LinuxSetup::GameBoy, args.json)
            .await;
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    if let Command::RetroarchSuperNintendoSetup { files } = &args.command {
        return retroarch::linux_setup(
            channel,
            files,
            retroarch::LinuxSetup::SuperNintendo,
            args.json,
        )
        .await;
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    if let Command::RetroarchGameBoyAdvanceSetup { files } = &args.command {
        return retroarch::linux_setup(
            channel,
            files,
            retroarch::LinuxSetup::GameBoyAdvance,
            args.json,
        )
        .await;
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    let linux_game_boy_paths = if let Command::PlayRetroarchGameBoy {
        files,
        keep_local_save,
        keep_checkpoint,
        ..
    } = &args.command
    {
        Some(
            retroarch::linux_game_boy_play_paths(
                channel,
                files,
                *keep_local_save || *keep_checkpoint,
            )
            .await?,
        )
    } else {
        None
    };
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    let raw_play = match &args.command {
        Command::PlayRetroarchSuperNintendo { files, .. } => {
            let system = retroarch::RawPlay::SuperNintendo;
            Some((
                system,
                retroarch::raw_play_paths(channel, files, system).await?,
            ))
        }
        Command::PlayRetroarchGameBoyAdvance { files, .. } => {
            let system = retroarch::RawPlay::GameBoyAdvance;
            Some((
                system,
                retroarch::raw_play_paths(channel, files, system).await?,
            ))
        }
        _ => None,
    };
    let directories = channel.and_then(Channel::directories);
    let data_dir = args
        .data_dir
        .or_else(|| directories.as_ref().map(|paths| paths.data.clone()))
        .ok_or(Error::DataDirectoryUnavailable)?;
    let database = data_dir.join("library.sqlite3");
    if matches!(args.command, Command::Doctor) {
        let report = DoctorReport {
            application: "RAbbitDen",
            version: env!("CARGO_PKG_VERSION"),
            platform: std::env::consts::OS,
            channel: channel.map(Channel::name),
            application_id: channel.map(Channel::application_id),
            data_directory: data_dir.to_string_lossy().into_owned(),
            config_directory: directories
                .as_ref()
                .map(|paths| paths.config.to_string_lossy().into_owned()),
            cache_directory: directories
                .as_ref()
                .map(|paths| paths.cache.to_string_lossy().into_owned()),
            database_path: database.to_string_lossy().into_owned(),
            database_exists: database.is_file(),
            capabilities: capabilities(),
            network_required: false,
            telemetry: false,
        };
        if args.json {
            emit_json(&report)?;
        } else {
            println!("RAbbitDen {} ({})", report.version, report.platform);
            if let Some(channel_name) = report.channel {
                println!("Channel: {channel_name}");
            }
            println!(
                "Database: {}",
                rabbitden_core::display_path(&report.database_path)
            );
            println!(
                "Local file inventory: {}",
                if report.capabilities.local_inventory {
                    "available"
                } else {
                    "unavailable on this platform"
                }
            );
            println!("Available platform commands: raden --help");
            println!("Supported cartridge systems: raden probe-ra-hash --help");
            println!("Network required: no. Telemetry: none.");
        }
        return Ok(0);
    }
    let location = match channel {
        Some(channel) => LibraryLocation::Channel(channel),
        None => LibraryLocation::Explicit(database),
    };
    let ra_web_api = RaWebApi::default();
    if let Command::RefreshRaGameIndex {
        system_id,
        offset,
        count,
    } = args.command
    {
        return game_index_output(
            location
                .refresh_ra_game_index(&ra_web_api, system_id, offset, count)
                .await?,
            args.json,
        );
    }
    if let Command::RefreshRaGameSets { game_id } = args.command {
        return game_sets_output(
            Some(location.refresh_ra_game_sets(&ra_web_api, game_id).await?),
            args.json,
        );
    }
    if let Command::RefreshRaGameProgress { game_id, account } = &args.command {
        let account = match account {
            Some(account) => account.clone(),
            None => require_selected_account(&location.open().await?).await?,
        };
        let progress = location
            .refresh_ra_account_game_progress(&ra_web_api, &account, *game_id)
            .await?;
        return game_progress_output(Some(progress), args.json);
    }
    if let Command::RefreshRaAccountProfile { identifier } = &args.command {
        return profile_output(
            Some(
                location
                    .refresh_ra_account_profile(&ra_web_api, identifier)
                    .await?,
            ),
            args.json,
        );
    }
    if let Command::RefreshRaSupportedFiles { game_id } = args.command {
        return supported_file_import_output(
            location
                .refresh_ra_supported_files(&ra_web_api, game_id)
                .await?,
            args.json,
        );
    }
    if let Command::BackupWorkspace { destination } = &args.command {
        let backup = location.backup_workspace(destination).await?;
        return backup_output(&backup, args.json);
    }
    if let Command::ExportLibrary { destination } = &args.command {
        return portable_output(
            &location.export_portable_library(destination).await?,
            args.json,
        );
    }
    if let Command::RaPublicSetRoute {
        command: RaPublicSetRouteCommand::Achievements { game_id, set_id },
    } = &args.command
    {
        let evidence = location
            .ra_saved_public_set_achievements(*game_id, *set_id)
            .await?;
        if args.json {
            emit_json(&evidence)?;
        } else if let Some(evidence) = evidence {
            print_public_set_route(&evidence.route);
            if let Some(ids) = evidence.published_achievement_ids {
                println!("{} published achievement IDs in the saved set.", ids.len());
            } else {
                println!("Published membership is unavailable for this saved set.");
            }
        } else {
            println!("No route is saved for game {game_id} and set {set_id}.");
        }
        return Ok(0);
    }
    if let Command::RaPublicSetRoute {
        command: RaPublicSetRouteCommand::Groups { game_id, set_id },
    } = &args.command
    {
        let evidence = location
            .ra_saved_public_set_groups(*game_id, *set_id)
            .await?;
        if args.json {
            emit_json(&evidence)?;
        } else if let Some(evidence) = evidence {
            print_public_set_route(&evidence.route);
            if let Some(grouping) = evidence.achievement_groups {
                print_public_achievement_groups(&grouping);
            } else {
                println!("Achievement Groups are unavailable in this saved capture.");
            }
        } else {
            println!("No route is saved for game {game_id} and set {set_id}.");
        }
        return Ok(0);
    }
    if let Command::RaPublicSetRoute {
        command: RaPublicSetRouteCommand::Advisories { game_id, set_id },
    } = &args.command
    {
        let evidence = location
            .ra_saved_public_set_advisories(*game_id, *set_id)
            .await?;
        if args.json {
            emit_json(&evidence)?;
        } else if let Some(evidence) = evidence {
            print_public_set_route(&evidence.route);
            if let Some(advisories) = evidence.advisories {
                print_public_game_advisories(&advisories);
            } else {
                println!("Content advisory status is unavailable in this saved capture.");
            }
        } else {
            println!("No route is saved for game {game_id} and set {set_id}.");
        }
        return Ok(0);
    }
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    if let Command::RetroarchRecovery { command } = &args.command {
        return Box::pin(saves::recover(location, command, args.json)).await;
    }
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    if let Command::CartridgeSaveHandoff { command } = &args.command {
        return Box::pin(saves::handoff::run(
            &location,
            command,
            saves::handoff::Kind::Cartridge,
            ra_read_limits,
            args.json,
        ))
        .await;
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    if let Command::RetroarchNesSetup { files } = &args.command {
        return retroarch::linux_setup(channel, files, retroarch::LinuxSetup::Nes, args.json).await;
    }
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    if let Command::CheckpointHandoff { command } = &args.command {
        return Box::pin(saves::handoff::run(
            &location,
            command,
            saves::handoff::Kind::Checkpoint,
            ra_read_limits,
            args.json,
        ))
        .await;
    }
    if let Command::PracticePlan { command } = &args.command {
        return Box::pin(saves::practice::run(&location, command, args.json)).await;
    }
    if let Command::RetroarchSupportContext { copy_id } = &args.command {
        let context = location.retroarch_support_context(copy_id).await?;
        if args.json {
            emit_json(&context)?;
        } else {
            print_retroarch_support_context(context);
        }
        return Ok(0);
    }
    if let Command::RaGameWrapUps(request) = args.command {
        return ra_game_wrap_ups::run(&location, request, args.json).await;
    }
    if let Command::NesPatch { request } = args.command {
        return nes_patch::run(&location, request, ra_read_limits, args.json).await;
    }
    if let Command::PreparedCopyHistory(request) = args.command {
        return prepared_copy_history::run(&location, request, ra_read_limits, args.json).await;
    }
    if let Command::NotificationProfiles { request } = args.command {
        return notification_profiles::run(&location, request, args.json).await;
    }
    if let Command::Blind { request } = args.command {
        return blind_mode::run(&location, request, args.json).await;
    }
    if let Command::Memories { request } = args.command {
        return memories::run(&location, request, args.json).await;
    }
    if let Command::StudioProjects { request } = args.command {
        return studio_projects::run(&location, request, args.json).await;
    }
    if let Command::RaWorkingOn(request) = &args.command {
        return ra_working_on::run(&location, request, args.json).await;
    }
    if let Command::RaCopySetProgress {
        copy_id,
        system_id,
        account,
    } = &args.command
    {
        use rabbitden_core::RaSavedCopySetProgressState as State;
        let review = location
            .ra_saved_copy_set_progress(copy_id, *system_id, account.as_deref())
            .await?;
        if args.json {
            emit_json(&review)?;
        } else {
            print_game_ownership(&review.game_ownership);
            match review.state {
                State::Resolved { progress } => print_ra_game_set_progress(&progress),
                State::OwnershipUnavailable => {
                    println!("Set progress needs one owning game from the saved index.");
                }
                State::AccountUnavailable => {
                    println!("Choose a saved RetroAchievements profile or provide --account.");
                }
            }
        }
        return Ok(0);
    }
    if let Command::RaGameSetProgress { game_id, account } = &args.command {
        let review = location
            .ra_saved_game_set_progress(account.as_deref(), *game_id)
            .await?;
        if args.json {
            emit_json(&review)?;
        } else {
            print_ra_game_set_progress(&review);
        }
        return Ok(0);
    }
    if let Command::ReviewRaHashPage { page, captured_at } = &args.command {
        let review = location.review_ra_hash_page(page, captured_at).await?;
        if args.json {
            emit_json(&review)?;
        } else {
            print_ra_hash_page_review(&review);
        }
        return Ok(0);
    }
    if let Command::RaListingMatches {
        ra_hash,
        system_id,
        page_size,
        cursor,
    } = &args.command
    {
        let page = location
            .ra_listing_matches(system_id.get(), ra_hash, *page_size, cursor.as_deref())
            .await?;
        if args.json {
            emit_json(&page)?;
        } else {
            if page.listings.is_empty() {
                println!("No saved listings match on this page.");
            }
            for listing in &page.listings {
                println!(
                    "{} (RA game {})",
                    terminal_label(&listing.title),
                    listing.page_game_id
                );
                println!("  {}", listing.source_url);
                println!(
                    "  Captured {} (SHA-256 {})",
                    terminal_label(&listing.captured_at),
                    terminal_label(&listing.capture_sha256)
                );
            }
            if let Some(cursor) = page.next_cursor {
                println!("Next page cursor · {cursor}");
            }
        }
        return Ok(0);
    }
    if let Command::RaRawCopyMatches {
        ra_hash,
        system_id,
        page_size,
        cursor,
    } = &args.command
    {
        let page = location
            .ra_raw_copy_matches(system_id.get(), ra_hash, *page_size, cursor.as_deref())
            .await?;
        if args.json {
            emit_json(&page)?;
        } else {
            if page.entries.is_empty() {
                println!("No matching saved raw copies on this page.");
            }
            for copy in &page.entries {
                println!(
                    "{} ({})",
                    terminal_label(&copy.path),
                    terminal_label(&copy.copy_id)
                );
            }
            if let Some(cursor) = page.next_cursor {
                println!("Next page cursor · {cursor}");
            }
        }
        return Ok(0);
    }
    if let Command::RaGoal {
        game_id,
        account,
        change: Some(RaGoalCommand::Remaining),
    } = &args.command
    {
        let assessment = location
            .ra_player_goal_assessment(account.as_deref(), *game_id)
            .await?;
        if args.json {
            emit_json(&assessment)?;
        } else {
            print_ra_player_goal_assessment(&assessment);
        }
        return Ok(0);
    }
    if let Command::RaGoals {
        account,
        limit,
        after,
        query,
    } = &args.command
    {
        let page = location
            .ra_player_goal_page(account.as_deref(), *after, *limit, query.as_deref())
            .await?;
        if args.json {
            emit_json(&page)?;
        } else if page.goals.is_empty() {
            if query
                .as_deref()
                .is_some_and(|query| !query.trim().is_empty())
            {
                println!("No matching saved finish goals on this page.");
            } else {
                println!("No saved finish goals on this page.");
            }
        } else {
            for entry in page.goals {
                let id = entry.goal.game_id;
                if let Some(title) = entry.title {
                    println!("{} (RetroAchievements game {id})", terminal_label(&title));
                } else {
                    println!("RetroAchievements game {id}");
                }
                print_ra_player_goal(&entry.goal);
            }
            if let Some(after) = page.next_after_game_id {
                println!(
                    "Use --after {after} with the same profile and search to read the next goal page."
                );
            }
        }
        return Ok(0);
    }
    if let Command::InspectDiscWbfs {
        copy_id,
        verify_files,
    } = &args.command
    {
        let review = location.inspect_disc_wbfs(copy_id, *verify_files).await?;
        if args.json {
            emit_json(&review)?;
        } else {
            print_disc_wbfs(review);
        }
        return Ok(0);
    }
    if let Command::InspectDiscUsbExtreme {
        copy_id,
        entry,
        verify_files,
    } = &args.command
    {
        let review = location
            .inspect_disc_usb_extreme(copy_id, *entry, *verify_files)
            .await?;
        if args.json {
            emit_json(&review)?;
        } else {
            print_disc_usb_extreme(review);
        }
        return Ok(0);
    }
    if matches!(
        args.command,
        Command::SaveSnapshot { .. }
            | Command::SaveSnapshots { .. }
            | Command::CompareSaveSnapshot { .. }
            | Command::CompareSaveSnapshots { .. }
            | Command::RestoreSaveSnapshot { .. }
    ) {
        return Box::pin(saves::run(location, args.command, args.json)).await;
    }
    if let Command::RaLibraryShelf {
        command:
            ra_library_shelf::Command::AdoptRevision {
                shelf_id,
                link,
                from,
            },
    } = &args.command
    {
        return ra_library_shelf::adopt_revision(&location, shelf_id, link, from, args.json).await;
    }
    if let Command::RaLibraryShelf {
        command: ra_library_shelf::Command::CompareChecklist { shelf_id, link },
    } = &args.command
    {
        return ra_library_shelf::compare_checklist(&location, shelf_id, link, args.json).await;
    }
    if let Command::RaLibraryShelf {
        command:
            ra_library_shelf::Command::ExportReadingReference {
                shelf_id,
                output,
                revision,
                include_private_note,
            },
    } = &args.command
    {
        return ra_library_shelf::export_reading_reference(
            &location,
            shelf_id,
            output,
            *revision,
            *include_private_note,
            args.json,
        )
        .await;
    }
    if let Command::RaLibraryGames {
        limit,
        after,
        query,
        system_id,
    } = &args.command
    {
        let after = after.map(NonZeroU32::get);
        let page = if let Some(system_id) = system_id {
            location
                .preview_ra_library_games(*system_id, query.as_deref(), after, *limit)
                .await?
        } else {
            location
                .open()
                .await?
                .ra_library_games(*limit, after, query.as_deref())
                .await?
        };
        if args.json {
            emit_json(&page)?;
        } else if page.games.is_empty() {
            if system_id.is_some() || query.as_deref().is_some_and(|text| !text.trim().is_empty()) {
                println!("No saved Library games match this search on this page.");
            } else {
                println!("No saved Library games on this page.");
            }
        } else {
            for game in page.games {
                println!("{} (RetroAchievements game {})", game.title, game.game_id);
            }
            if let Some(after) = page.next_after_game_id {
                let scope = system_id.map_or("search", |_| "search and system filter");
                println!("Use --after {after} with the same {scope} for the next page.");
            }
        }
        return Ok(0);
    }
    if let Command::RaSmartLibraryShelf { command } = &args.command {
        return ra_smart_library_shelf::run(&location, command, args.json).await;
    }
    let library = location
        .open()
        .await?
        .with_ra_read_limit_overrides(ra_read_limits);
    match args.command {
        Command::SaveSnapshot { .. }
        | Command::SaveSnapshots { .. }
        | Command::CompareSaveSnapshot { .. }
        | Command::CompareSaveSnapshots { .. }
        | Command::RestoreSaveSnapshot { .. } => {
            unreachable!("save commands use their own workspace access")
        }
        Command::BackupWorkspace { .. } => unreachable!("backup reads an existing workspace"),
        Command::ExportLibrary { .. } => unreachable!("export reads an existing workspace"),
        Command::RaGoals { .. } => unreachable!("goal pages read an existing workspace"),
        Command::RaGameSetProgress { .. } | Command::RaCopySetProgress { .. } => {
            unreachable!("set progress reads an existing workspace")
        }
        Command::ReviewRaHashPage { .. }
        | Command::RaRawCopyMatches { .. }
        | Command::RaListingMatches { .. } => {
            unreachable!("hash page review and saved match reads use read-only access")
        }
        #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
        Command::RetroarchRecovery { .. } => {
            unreachable!("recovery files use their own workspace access")
        }
        Command::RaManualUnlockDraft(_) => unreachable!("manual unlock drafts use no workspace"),
        #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
        Command::CartridgeSaveHandoff { .. } => {
            unreachable!("cartridge save handoff uses its own workspace access")
        }
        #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
        Command::CheckpointHandoff { .. } => {
            unreachable!("checkpoint handoff uses its own workspace access")
        }
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        Command::RetroarchNesSetup { .. } => {
            unreachable!("saved NES setup uses channel settings")
        }
        Command::PracticePlan { .. } => {
            unreachable!("practice plans use their own workspace access")
        }
        Command::RetroarchSupportContext { .. } => {
            unreachable!("support context reads an existing workspace")
        }
        Command::RetroarchFrontendReportDraft(_) => {
            unreachable!("frontend report drafts can run without a workspace")
        }
        Command::RaWorkingOn(_) => unreachable!("Working on uses its own workspace access"),
        Command::RaGameWrapUps(_) => unreachable!("wrap-ups use their own workspace access"),
        Command::NesPatch { .. } => unreachable!("patch review uses its own workspace access"),
        Command::PreparedCopyHistory(_) => unreachable!("receipt history opens its own workspace"),
        Command::NotificationProfiles { .. } => {
            unreachable!("notification profiles use their own workspace access")
        }
        Command::Blind { .. } => unreachable!("Blind uses its own workspace access"),
        Command::Memories { .. } => unreachable!("memories use their own workspace access"),
        Command::StudioProjects { .. } => {
            unreachable!("Studio projects use their own workspace access")
        }
        Command::InspectDiscWbfs { .. } => unreachable!("WBFS review reads an existing workspace"),
        Command::InspectDiscUsbExtreme { .. } => {
            unreachable!("USBExtreme review reads an existing workspace")
        }
        Command::BindLibraryRoot {
            export,
            root_id,
            directory,
            fingerprint,
        } => {
            let binding = library
                .bind_portable_root(export, &root_id, directory, fingerprint.as_deref())
                .await?;
            if args.json {
                emit_json(&binding)?;
            } else {
                println!(
                    "Bound {} to {}",
                    binding.root_id,
                    rabbitden_core::display_path(&binding.folder)
                );
                println!("{} copy identities await a local scan", binding.copy_count);
                println!(
                    "Run refresh-root {} with the same workspace options.",
                    binding.root_id
                );
            }
            Ok(0)
        }
        Command::Scan { path } => scan_output(library.scan(path).await?, args.json),
        Command::RefreshRoot { root_id } => {
            scan_output(library.refresh_root(&root_id).await?, args.json)
        }
        Command::Reconcile => {
            reconciliation_output(library.reconcile_desktop_roots().await?, args.json)
        }
        Command::ProbeRaHash { copy_id, system_id } => {
            let probe = library.probe_ra_hash(&copy_id, system_id).await?;
            if args.json {
                emit_json(&probe)?;
            } else {
                print_ra_probe(&probe.result);
            }
            Ok(0)
        }
        Command::ImportRaCapture { capture } => {
            ra_capture_output(library.import_ra_capture(capture).await?, args.json)
        }
        Command::ImportRaHashPage {
            page,
            captured_at,
            reviewed_capture,
            reviewed_previous,
        } => {
            let result = match reviewed_capture
                .as_deref()
                .zip(reviewed_previous.as_deref())
            {
                Some((candidate_sha256, previous)) => {
                    let guard = rabbitden_core::RaHashPageImportGuard {
                        candidate_sha256,
                        previous_sha256: (previous != "absent").then_some(previous),
                    };
                    library
                        .import_reviewed_ra_hash_page(page, &captured_at, guard)
                        .await?
                }
                None => library.import_ra_hash_page(page, &captured_at).await?,
            };
            ra_capture_output(result, args.json)
        }
        Command::ImportRaPublicSetRoute { page, captured_at } => {
            let imported = library
                .import_ra_public_set_route(page, &captured_at)
                .await?;
            if args.json {
                emit_json(&imported)?;
            } else {
                println!(
                    "{}",
                    if imported.updated {
                        "Route saved."
                    } else {
                        "Route already saved."
                    }
                );
                print_public_set_route(&imported.route);
            }
            Ok(0)
        }
        Command::RaPublicSetRoute { command } => match command {
            RaPublicSetRouteCommand::Achievements { .. }
            | RaPublicSetRouteCommand::Groups { .. }
            | RaPublicSetRouteCommand::Advisories { .. } => {
                unreachable!("published set evidence reads an existing workspace")
            }
            RaPublicSetRouteCommand::Exact { game_id, set_id } => {
                let route = library
                    .ra_public_set_route(game_id.get(), set_id.get())
                    .await?;
                if args.json {
                    emit_json(&route)?;
                } else if let Some(route) = route {
                    print_public_set_route(&route);
                } else {
                    println!("No route is saved for game {game_id} and set {set_id}.");
                }
                Ok(0)
            }
            RaPublicSetRouteCommand::Backing {
                backing_game_id,
                limit,
                cursor,
            } => {
                let page = library
                    .ra_public_set_routes_for_backing_game(
                        backing_game_id.get(),
                        limit,
                        cursor.as_deref(),
                    )
                    .await?;
                if args.json {
                    emit_json(&page)?;
                } else if page.routes.is_empty() {
                    println!("No saved routes on this page for backing game {backing_game_id}.");
                } else {
                    for route in &page.routes {
                        print_public_set_route(route);
                    }
                    if let Some(cursor) = page.next_cursor {
                        println!("Next page cursor");
                        println!("{cursor}");
                    }
                }
                Ok(0)
            }
        },
        Command::ImportRaPublicCatalog { pages, captured_at } => {
            let imported = library
                .import_ra_public_system_catalog(&pages, &captured_at)
                .await?;
            if args.json {
                emit_json(&imported)?;
            } else {
                let action = if imported.updated {
                    "Saved"
                } else {
                    "Already saved"
                };
                println!(
                    "{action} {} games for {}.",
                    imported.catalog.game_count, imported.catalog.system_name,
                );
            }
            Ok(0)
        }
        Command::RaPublicCatalog {
            system_id,
            query,
            achievements,
            limit,
            cursor,
            random,
        } => {
            let page = if random {
                library
                    .draw_ra_public_catalog_game(system_id.get(), query, achievements.into())
                    .await?
            } else {
                library
                    .ra_public_catalog_page(rabbitden_core::RaPublicCatalogRequest {
                        system_id: system_id.get(),
                        query,
                        achievements: achievements.into(),
                        page_size: limit,
                        cursor,
                    })
                    .await?
            };
            if args.json {
                emit_json(&page)?;
            } else if let Some(page) = page {
                println!(
                    "{} of {} games match in {}.",
                    page.matching_games, page.catalog.game_count, page.catalog.system_name,
                );
                println!(
                    "Captured {} from {}",
                    page.catalog.captured_at, page.catalog.source_url
                );
                if random && page.games.is_empty() {
                    println!("No saved catalog games match this draw.");
                }
                for game in page.games {
                    print_public_catalog_game(&game);
                }
                if let Some(cursor) = page.next_cursor {
                    println!("Next page cursor");
                    println!("{cursor}");
                }
            } else {
                println!("No public catalog is saved for system {system_id}.");
            }
            Ok(0)
        }
        Command::RaPublicCatalogCompare {
            system_id,
            game_ids,
        } => {
            let game_ids = game_ids
                .into_iter()
                .map(NonZeroU32::get)
                .collect::<Vec<_>>();
            let comparison = library
                .compare_ra_public_catalog_games(system_id.get(), &game_ids)
                .await?;
            if args.json {
                emit_json(&comparison)?;
            } else if let Some(comparison) = comparison {
                println!("Saved catalog for {}", comparison.catalog.system_name);
                println!(
                    "Captured {} from {}",
                    comparison.catalog.captured_at, comparison.catalog.source_url
                );
                for selection in comparison.selections {
                    if let Some(game) = selection.game {
                        print_public_catalog_game(&game);
                    } else {
                        println!("{} · Absent from this saved catalog", selection.game_id);
                    }
                }
            } else {
                println!("No public catalog is saved for system {system_id}.");
            }
            Ok(0)
        }
        Command::RaGameIcon {
            game_id,
            system_id,
            refresh,
            revalidate,
        } => {
            use rabbitden_core::GameIconMode;
            let mode = if revalidate {
                GameIconMode::Revalidate
            } else if refresh {
                GameIconMode::Refresh
            } else {
                GameIconMode::CacheOnly
            };
            let icon = library
                .ra_game_icon(channel, system_id.get(), game_id.get(), mode)
                .await?;
            if args.json {
                emit_json(&icon)?;
            } else {
                println!("{}", icon.state.message());
            }
            Ok(0)
        }
        Command::ImportRaSystems { capture } => {
            let imported = library.import_ra_system_roster(capture).await?;
            if args.json {
                emit_json(&imported)?;
            } else {
                let action = if imported.updated {
                    "Imported"
                } else {
                    "Already saved"
                };
                println!(
                    "{action} {} systems from {}.",
                    imported.roster.systems.len(),
                    imported.roster.source_url,
                );
            }
            Ok(0)
        }
        Command::RaSystems => {
            let roster = library.ra_system_roster().await?;
            if args.json {
                emit_json(&roster)?;
            } else if let Some(roster) = roster {
                println!("Captured {} from {}", roster.captured_at, roster.source_url);
                for system in roster.systems {
                    let activity = if system.active { "active" } else { "inactive" };
                    let kind = if system.is_game_system {
                        "game system"
                    } else {
                        "non-game entry"
                    };
                    println!("{} · {} · {activity} · {kind}", system.id, system.name);
                }
            } else {
                println!("No RetroAchievements system roster is saved.");
            }
            Ok(0)
        }
        Command::ImportRaGameIndex { capture } => {
            game_index_output(library.import_ra_game_index(capture).await?, args.json)
        }
        Command::ImportRaGameSets { capture } => {
            game_sets_output(Some(library.import_ra_game_sets(capture).await?), args.json)
        }
        Command::RaGameSets { game_id } => {
            game_sets_output(library.ra_game_sets(game_id).await?, args.json)
        }
        Command::RaCopyGameSets { copy_id, system_id } => {
            let result = library.ra_copy_game_sets(&copy_id, system_id.get()).await?;
            if args.json {
                emit_json(&result)?;
            } else {
                print_game_ownership(&result.game_ownership);
                if matches!(
                    result.game_ownership.ownership,
                    RaOwnerState::Matched { .. }
                ) {
                    return game_sets_output(result.catalog, false);
                }
            }
            Ok(0)
        }
        Command::RaSubsetDefault {
            account_ulid,
            choice,
        } => {
            if let Some(choice) = choice {
                library
                    .save_ra_subset_default(&account_ulid, choice.into())
                    .await?;
            }
            subset_default_output(library.ra_subset_default(&account_ulid).await?, args.json)
        }
        Command::RaSubsetChoice {
            account_ulid,
            game_id,
            set_id,
            choice,
        } => {
            if let Some(choice) = choice {
                library
                    .save_ra_subset_choice(&account_ulid, game_id, set_id, choice.into())
                    .await?;
            }
            subset_choice_output(
                library
                    .ra_subset_preference(&account_ulid, game_id, set_id)
                    .await?,
                args.json,
            )
        }
        Command::ImportRaSupportedFiles { capture } => supported_file_import_output(
            library.import_ra_supported_files(capture).await?,
            args.json,
        ),
        Command::RaGameProgress { game_id, account } => {
            let progress = match account {
                Some(account) => library.ra_account_game_progress(&account, game_id).await?,
                None => library.selected_ra_account_game_progress(game_id).await?,
            };
            game_progress_output(progress, args.json)
        }
        Command::RaAchievementProgress {
            game_id,
            achievement_id,
            account,
        } => {
            let account = match account {
                Some(account) => account,
                None => require_selected_account(&library).await?,
            };
            let progress = library
                .ra_achievement_progress(&account, game_id.get(), achievement_id.get())
                .await?;
            if args.json {
                emit_json(&progress)?;
            } else {
                match progress.state {
                    RaAchievementProgressState::SnapshotUnavailable => {
                        println!("No achievement details are saved for this game and account.");
                    }
                    RaAchievementProgressState::Unlisted => {
                        println!(
                            "Achievement {} was absent from the saved response.",
                            progress.achievement_id
                        );
                    }
                    RaAchievementProgressState::Listed {
                        title,
                        earned_at,
                        hardcore_earned_at,
                        achievement_type,
                    } => {
                        if let Some(title) = title {
                            println!("Achievement {} · {title}", progress.achievement_id);
                        }
                        println!("{}", achievement_type_label(achievement_type));
                        if let Some(earned) = earned_at {
                            println!("Earned {earned}");
                        } else {
                            println!("No unlock was reported for this achievement.");
                        }
                        if let Some(earned) = hardcore_earned_at {
                            println!("Hardcore unlock {earned}");
                        }
                    }
                }
                if let Some(source) = progress.source {
                    println!("Captured {}", source.fetched_at);
                }
            }
            Ok(0)
        }
        Command::RaAchievementProgressPage {
            game_id,
            account,
            page_size,
            cursor,
            casual_to_hardcore,
        } => {
            let account = match account {
                Some(account) => account,
                None => require_selected_account(&library).await?,
            };
            let filter = if casual_to_hardcore {
                RaAchievementProgressFilter::CasualToHardcore
            } else {
                RaAchievementProgressFilter::All
            };
            let page = library
                .ra_achievement_progress_page(
                    &account,
                    game_id.get(),
                    page_size,
                    filter,
                    cursor.as_deref(),
                )
                .await?;
            if args.json {
                emit_json(&page)?;
            } else {
                match page.state {
                    RaAchievementProgressPageState::SnapshotUnavailable => {
                        println!("No achievement details are saved for this game and account.");
                    }
                    RaAchievementProgressPageState::SnapshotChanged => {
                        println!(
                            "The saved capture or achievement filter changed. Run again without --cursor."
                        );
                    }
                    RaAchievementProgressPageState::Captured {
                        source,
                        entries,
                        next_cursor,
                    } => {
                        println!("Captured {}", source.fetched_at);
                        if entries.is_empty() {
                            println!("No achievements on this page.");
                        }
                        for entry in entries {
                            print!("Achievement {}", entry.achievement_id);
                            if let Some(title) = entry.title {
                                print!(" · {title}");
                            }
                            print!(" · {}", achievement_type_label(entry.achievement_type));
                            if let Some(earned) = entry.earned_at {
                                print!(" · Earned {earned}");
                            } else {
                                print!(" · No unlock reported");
                            }
                            if let Some(earned) = entry.hardcore_earned_at {
                                print!(" · Hardcore unlock {earned}");
                            }
                            println!();
                        }
                        if let Some(cursor) = next_cursor {
                            println!("Use --cursor {cursor} for the next page.");
                        }
                    }
                }
            }
            Ok(0)
        }
        Command::RaAccountProfile { account_ulid } => {
            profile_output(library.ra_account_profile(&account_ulid).await?, args.json)
        }
        Command::RaAccount { command } => {
            let profile = match command {
                RaAccountCommand::Show => library.selected_ra_account().await?,
                RaAccountCommand::Select { account_ulid } => {
                    library.select_ra_account(Some(&account_ulid)).await?
                }
                RaAccountCommand::Clear => library.select_ra_account(None).await?,
            };
            if !args.json {
                if profile.is_some() {
                    println!("Selected RetroAchievements account for progress");
                } else {
                    println!("No RetroAchievements account selected for progress.");
                    return Ok(0);
                }
            }
            profile_output(profile, args.json)
        }
        Command::RaLibraryShelf { command } => {
            ra_library_shelf::run(&library, command, args.json).await
        }
        Command::RaSmartLibraryShelf { .. } => {
            unreachable!("smart shelves use their own workspace access")
        }
        Command::RaLibraryGames { .. } => {
            unreachable!("Library game pages use their own workspace access")
        }
        Command::RaLibraryGame { game_id, change } => {
            use rabbitden_core::RaLibraryGameUndo;

            let game_id = game_id.get();
            let membership = match change {
                None => library.ra_library_game_membership(game_id).await?,
                Some(RaLibraryGameCommand::Save { page, captured_at }) => Some(
                    library
                        .save_ra_library_game(game_id, page, &captured_at)
                        .await?,
                ),
                Some(RaLibraryGameCommand::Remove) => {
                    library.remove_ra_library_game(game_id).await?
                }
                Some(RaLibraryGameCommand::Undo { removal_id }) => {
                    let outcome = library
                        .undo_ra_library_game_removal(game_id, &removal_id)
                        .await?;
                    let restored = matches!(outcome, RaLibraryGameUndo::Restored { .. });
                    if args.json {
                        emit_json(&outcome)?;
                    } else if let RaLibraryGameUndo::Restored { membership } = outcome {
                        println!("Restored {} to Library.", membership.title);
                    } else {
                        println!("This Library removal is no longer available to undo.");
                    }
                    return Ok(u8::from(!restored));
                }
            };
            if args.json {
                emit_json(&membership)?;
            } else if let Some(membership) = membership {
                if let Some(receipt) = membership.removal_id {
                    println!("{} is out of Library.", membership.title);
                    println!(
                        "With the same workspace options, run the ra-library-game {game_id} undo {receipt} subcommand."
                    );
                } else {
                    println!("{} is in Library.", membership.title);
                }
            } else {
                println!("Game {game_id} has no saved Library membership.");
            }
            Ok(0)
        }
        Command::RaGoal {
            game_id,
            account,
            change,
        } => {
            let account = match account {
                Some(account) => account,
                None => require_selected_account(&library).await?,
            };
            let (set_id, kind, mode) = match change {
                None => {
                    let goal = library.ra_player_goal(&account, game_id).await?;
                    if args.json {
                        emit_json(&goal)?;
                    } else if let Some(goal) = goal {
                        print_ra_player_goal(&goal);
                    } else {
                        println!("No local goal saved for this game.");
                    }
                    return Ok(0);
                }
                Some(RaGoalCommand::Remaining) => {
                    unreachable!("assessment reads an existing workspace")
                }
                Some(RaGoalCommand::Clear) => {
                    let cleared = library.clear_ra_player_goal(&account, game_id).await?;
                    if args.json {
                        emit_json(&cleared)?;
                    } else if cleared {
                        println!("Cleared the local goal.");
                    } else {
                        println!("No local goal saved for this game.");
                    }
                    return Ok(0);
                }
                Some(RaGoalCommand::Beat { set_id, mode }) => {
                    (set_id, RaPlayerGoalKind::Beat, mode.into())
                }
                Some(RaGoalCommand::Complete { set_id }) => {
                    (set_id, RaPlayerGoalKind::Complete, PlayMode::Casual)
                }
                Some(RaGoalCommand::Master { set_id }) => {
                    (set_id, RaPlayerGoalKind::Master, PlayMode::Hardcore)
                }
            };
            let result = library
                .save_ra_player_goal(&account, game_id, set_id, kind, mode)
                .await?;
            if args.json {
                emit_json(&result)?;
            } else {
                match &result {
                    RaPlayerGoalSave::Saved { goal } => print_ra_player_goal(goal),
                    RaPlayerGoalSave::TargetUnavailable => {
                        println!("Choose a published set from the saved catalog for this game.")
                    }
                    RaPlayerGoalSave::InvalidGoalMode => {
                        println!("Choose a mode supported by this goal.")
                    }
                }
            }
            Ok(u8::from(!matches!(result, RaPlayerGoalSave::Saved { .. })))
        }
        Command::LaunchMode { game_id } => {
            launch_mode_output(library.launch_mode_preference(game_id).await?, args.json)
        }
        Command::SetLaunchMode { game_id, mode } => {
            library.save_launch_mode(game_id, mode.into()).await?;
            launch_mode_output(library.launch_mode_preference(game_id).await?, args.json)
        }
        Command::DownloadRaPatch {
            game_id,
            target_ra_hash,
            output,
        } => {
            let download = library
                .download_ra_patch(game_id.get(), &target_ra_hash, &output)
                .await?;
            if args.json {
                emit_json(&download)?;
            } else {
                match &download {
                    RaPatchDownload::NoQualifiedReference => {
                        eprintln!(
                            "No qualified RAPatches reference is saved for this game and target hash."
                        );
                    }
                    RaPatchDownload::InvalidOutputExtension { expected } => {
                        eprintln!("Choose an output path ending in .{expected}.");
                    }
                    RaPatchDownload::OutputExists { output } => {
                        eprintln!(
                            "The output already exists at {}.",
                            rabbitden_core::display_path(&output.to_string_lossy())
                        );
                    }
                    RaPatchDownload::UnsupportedArchive => {
                        eprintln!(
                            "The downloaded archive needs one BPS or IPS file with the matching extension and signature."
                        );
                    }
                    RaPatchDownload::DownloadFailed { reason } => eprintln!("{reason}"),
                    RaPatchDownload::Downloaded { archive } => {
                        println!(
                            "Downloaded {}",
                            rabbitden_core::display_path(&archive.output.to_string_lossy())
                        );
                        println!("Patch format {}", archive.patch_format.to_ascii_uppercase());
                        println!("Archive SHA-256 {}", archive.archive_sha256);
                        if let Some(error) = &archive.directory_sync_error {
                            eprintln!(
                                "The archive was created. The operating system could not sync its directory. {error}"
                            );
                        }
                    }
                }
            }
            let completed = matches!(download, RaPatchDownload::Downloaded { archive } if archive.directory_sync_error.is_none());
            Ok(u8::from(!completed))
        }
        Command::RaSupportedFiles { game_id } => {
            let result = library.ra_supported_files(game_id).await?;
            if args.json {
                emit_json(&result)?;
            } else if let Some(result) = result {
                println!(
                    "{} supported files for RetroAchievements game {}.",
                    result.files.len(),
                    result.source.game_id
                );
                let origin = catalog_source_label(result.source.source_kind);
                println!(
                    "{origin} from {} on {}.",
                    result.source.source_url, result.source.captured_at
                );
                for file in result.files {
                    println!("{}  {}", file.ra_hash, file.name);
                    if !file.labels.is_empty() {
                        println!("  Labels {}", file.labels.join(", "));
                    }
                    match file.patch {
                        RaPatchReference::Rapatches { archive_url } => {
                            println!("  Declared RAPatches archive {archive_url}");
                        }
                        RaPatchReference::Unqualified => {
                            println!(
                                "  A patch reference was reported outside the supported archive forms."
                            );
                        }
                        RaPatchReference::Absent => {}
                    }
                }
            } else {
                println!("No supported-file capture for RetroAchievements game {game_id}.");
            }
            Ok(0)
        }
        Command::RaGameOwnership { copy_id, system_id } => {
            let match_result = library.ra_game_ownership(&copy_id, system_id).await?;
            if args.json {
                emit_json(&match_result)?;
            } else {
                print_game_ownership(&match_result);
            }
            Ok(0)
        }
        Command::IdentifyRaCopy { copy_id, system_id } => {
            let checked = library.identify_ra_copy(&copy_id, system_id).await?;
            if args.json {
                emit_json(&checked)?;
            } else if let Some(identity) = &checked.identity {
                print_ra_identity(identity);
            } else {
                print_ra_probe(&checked.probe.result);
            }
            Ok(0)
        }
        Command::PrepareRaCopy {
            copy_id,
            system_id,
            page_game_id,
            output,
            patch:
                CartridgePatchArguments {
                    bps_patch,
                    catalog_patch,
                    ips_patch,
                    ips_source_sha256,
                },
        } => {
            let preparation = if let Some(hash) = catalog_patch {
                library
                    .prepare_ra_copy_with_catalog_patch(
                        &copy_id,
                        system_id,
                        page_game_id.get(),
                        &output,
                        hash.as_deref(),
                    )
                    .await?
            } else if let Some(patch) = bps_patch {
                library
                    .prepare_ra_copy_with_bps(
                        &copy_id,
                        system_id,
                        page_game_id.get(),
                        &output,
                        &patch,
                    )
                    .await?
            } else if let Some((patch, source_sha256)) = ips_patch.zip(ips_source_sha256) {
                library
                    .prepare_ra_copy_with_ips(
                        &copy_id,
                        system_id,
                        page_game_id.get(),
                        &output,
                        &patch,
                        &source_sha256,
                    )
                    .await?
            } else {
                library
                    .prepare_ra_copy(&copy_id, system_id, page_game_id.get(), &output)
                    .await?
            };
            report_ra_preparation(&preparation, args.json)
        }
        Command::RebuildPreparedCopy { receipt, patch } => {
            let input = patch.recovery_input()?;
            let preparation = library.rebuild_prepared_copy(&receipt, input).await?;
            report_ra_preparation(&preparation, args.json)
        }
        Command::PrepareRaBatch {
            request,
            retry_from,
            checkpoint,
            resume_checkpoint,
        } => {
            use rabbitden_core::RaPreparationBatchResume as Resume;
            let previous = retry_from
                .map(Resume::Report)
                .or_else(|| resume_checkpoint.map(Resume::Checkpoint));
            cartridge_batch::run(
                &library,
                &request,
                previous,
                checkpoint.as_deref(),
                args.json,
            )
            .await
        }
        #[cfg(any(target_os = "linux", windows))]
        Command::ProbeRetroarch {
            game_boy,
            selection,
            patch:
                CartridgePatchArguments {
                    bps_patch,
                    catalog_patch,
                    ips_patch,
                    ips_source_sha256,
                },
        } => {
            use rabbitden_core::{RetroArchProbe, RetroArchProbePatch, RetroArchSystem};

            let patch = bps_patch
                .as_deref()
                .map(RetroArchProbePatch::Local)
                .or_else(|| {
                    catalog_patch
                        .as_ref()
                        .map(|target| RetroArchProbePatch::Catalog {
                            target_ra_hash: target.as_deref(),
                        })
                })
                .or_else(|| {
                    ips_patch.as_deref().zip(ips_source_sha256.as_deref()).map(
                        |(path, source_sha256)| RetroArchProbePatch::LocalIps {
                            path,
                            source_sha256,
                        },
                    )
                });
            retroarch::run(
                &library,
                channel,
                selection.selection(),
                rabbitden_core::RetroArchSession::HeadlessProbe,
                Some(RetroArchProbe {
                    system: if game_boy {
                        RetroArchSystem::GameBoy
                    } else {
                        RetroArchSystem::NesFamicom
                    },
                    patch,
                }),
                args.json,
            )
            .await
        }
        #[cfg(any(windows, all(target_os = "linux", target_arch = "x86_64")))]
        Command::PlayRetroarch {
            selection,
            keep_local_save,
            use_snapshot,
            keep_checkpoint,
            use_checkpoint,
        } => {
            let session = if keep_checkpoint {
                rabbitden_core::RetroArchSession::RecordCheckpoint
            } else if keep_local_save {
                rabbitden_core::RetroArchSession::RecordLocalSave
            } else {
                rabbitden_core::RetroArchSession::TemporaryPlay
            };
            let input_snapshot_id = use_checkpoint.as_deref().or(use_snapshot.as_deref());
            retroarch::run(
                &library,
                channel,
                rabbitden_core::RetroArchSelection {
                    input_snapshot_id,
                    ..selection.selection()
                },
                session,
                None,
                args.json,
            )
            .await
        }
        #[cfg(any(target_os = "linux", all(windows, target_arch = "x86_64")))]
        Command::PlayRetroarchGameBoy {
            #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
            selection,
            #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
            copy,
            #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
                files: _,
            catalog_patch,
            #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
            keep_local_save,
            #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
            use_snapshot,
            #[cfg(all(any(target_os = "linux", windows), target_arch = "x86_64"))]
            keep_checkpoint,
            #[cfg(all(any(target_os = "linux", windows), target_arch = "x86_64"))]
            use_checkpoint,
            #[cfg(all(windows, target_arch = "x86_64"))]
            tracked,
        } => {
            use rabbitden_core::{
                RetroArchProbe, RetroArchProbePatch, RetroArchSelection, RetroArchSession,
                RetroArchSystem,
            };
            #[cfg(all(any(target_os = "linux", windows), target_arch = "x86_64"))]
            let (session, input_snapshot_id) = match keep_checkpoint {
                true => (
                    RetroArchSession::RecordCheckpoint,
                    use_checkpoint.as_deref(),
                ),
                #[cfg(target_os = "linux")]
                false if keep_local_save => {
                    (RetroArchSession::RecordLocalSave, use_snapshot.as_deref())
                }
                false => (RetroArchSession::TemporaryPlay, None),
            };
            #[cfg(all(windows, target_arch = "x86_64"))]
            let session = if tracked {
                RetroArchSession::TrackedCasual
            } else {
                session
            };
            #[cfg(all(target_os = "linux", not(target_arch = "x86_64")))]
            let (session, input_snapshot_id) = (RetroArchSession::TemporaryPlay, None);
            #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
            let selection = selection.selection();
            #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
            let Some((executable, core)) = linux_game_boy_paths else {
                unreachable!("Resolved Linux Game Boy paths before opening the workspace");
            };
            #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
            let selection = copy.selection(&executable, &core);
            retroarch::run(
                &library,
                channel,
                RetroArchSelection {
                    input_snapshot_id,
                    ..selection
                },
                session,
                Some(RetroArchProbe {
                    system: RetroArchSystem::GameBoy,
                    patch: catalog_patch
                        .as_ref()
                        .map(|target| RetroArchProbePatch::Catalog {
                            target_ra_hash: target.as_deref(),
                        }),
                }),
                args.json,
            )
            .await
        }
        #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
        Command::PlayRetroarchGameBoyColor {
            selection,
            keep_local_save,
            use_snapshot,
            keep_checkpoint,
            use_checkpoint,
        } => {
            use rabbitden_core::{RetroArchSelection, RetroArchSession};
            let (session, input_snapshot_id) = match keep_checkpoint {
                true => (
                    RetroArchSession::RecordCheckpoint,
                    use_checkpoint.as_deref(),
                ),
                false if keep_local_save => {
                    (RetroArchSession::RecordLocalSave, use_snapshot.as_deref())
                }
                false => (RetroArchSession::TemporaryPlay, None),
            };
            retroarch::run_game_boy_color(
                &library,
                channel,
                RetroArchSelection {
                    input_snapshot_id,
                    ..selection.selection()
                },
                session,
                args.json,
            )
            .await
        }
        #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
        Command::PlayRetroarchSuperNintendo {
            copy,
            keep_checkpoint,
            use_checkpoint,
            ..
        }
        | Command::PlayRetroarchGameBoyAdvance {
            copy,
            keep_checkpoint,
            use_checkpoint,
            ..
        } => {
            let (session, checkpoint) = if keep_checkpoint {
                (RetroArchSession::RecordCheckpoint, use_checkpoint)
            } else {
                (RetroArchSession::TemporaryPlay, None)
            };
            run_raw_play(
                &library,
                channel,
                &copy,
                raw_play.as_ref(),
                session,
                checkpoint.as_deref(),
                args.json,
            )
            .await
        }
        Command::LastRetroarchPlay { copy_id } => {
            let play = library.last_retroarch_play(&copy_id).await?;
            if args.json {
                emit_json(&play)?;
            } else if let Some(play) = play {
                println!(
                    "Last verified RetroArch play started at {}.",
                    play.started_at
                );
                println!("Session {}", play.session_id);
                println!("Public listing page {}", play.page_game_id);
            } else {
                println!("No verified RetroArch play for the current copy.");
            }
            Ok(0)
        }
        Command::RecentRetroarchPlay => {
            let play = library.recent_retroarch_play(None).await?;
            if args.json {
                emit_json(&play)?;
            } else if let Some(play) = play {
                println!("Last verified RetroArch play: {}", play.file_name);
                println!("Copy {}", play.copy_id);
                println!("Public listing page {}", play.page_game_id);
            } else {
                println!("No verified RetroArch play for a present library copy.");
            }
            Ok(0)
        }
        Command::InspectPpsspp {
            copy_id,
            portable,
            appimage,
        } => {
            let result = ppsspp::inspect(&library, &copy_id, portable, appimage).await?;
            if args.json {
                emit_json(&result)?;
            } else {
                result.print();
            }
            Ok(0)
        }
        #[cfg(all(any(target_os = "linux", windows), target_arch = "x86_64"))]
        Command::PlayPpsspp { copy_id, release } => {
            #[cfg(target_os = "linux")]
            let release = match release {
                Some(path) => path,
                None => {
                    let channel =
                        channel.ok_or(rabbitden_core::Error::InvalidEmulatorInstallation(
                            "Pass --appimage when playing from an explicit data directory",
                        ))?;
                    let selected = rabbitden_core::read_ppsspp_appimage(channel).await?.ok_or(
                        rabbitden_core::Error::InvalidEmulatorInstallation(
                            "Pass --appimage or save a release with raden ppsspp-appimage",
                        ),
                    )?;
                    PathBuf::from(selected)
                }
            };
            ppsspp::play(&library, &copy_id, &release, channel, args.json).await
        }
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        Command::PpssppAppimage { .. } => unreachable!("PPSSPP setup uses channel configuration"),
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        Command::RetroarchGameBoySetup { .. }
        | Command::RetroarchSuperNintendoSetup { .. }
        | Command::RetroarchGameBoyAdvanceSetup { .. } => {
            unreachable!("Linux RetroArch setup uses channel configuration")
        }
        Command::ExportDiscPlaylist { output, copy_ids } => {
            let exported = library.export_disc_playlist(copy_ids, output).await?;
            if args.json {
                emit_json(&exported)?;
            } else {
                println!(
                    "Wrote {} with {} discs (SHA-256 {}).",
                    rabbitden_core::display_path(&exported.output),
                    exported.members.len(),
                    exported.sha256
                );
                if let Some(error) = &exported.directory_sync_error {
                    eprintln!("Could not sync the destination folder. {error}");
                }
            }
            Ok(u8::from(exported.directory_sync_error.is_some()))
        }
        Command::InspectDiscPlaylist {
            copy_id,
            verify_members,
            verify_tracks,
        } => {
            let review = if verify_tracks {
                library.verify_disc_playlist_tracks(&copy_id).await?
            } else if verify_members {
                library.verify_disc_playlist_members(&copy_id).await?
            } else {
                library.inspect_disc_playlist(&copy_id).await?
            };
            if args.json {
                emit_json(&review)?;
            } else {
                println!(
                    "M3U playlist {} (SHA-256 {})",
                    review.copy_id, review.sha256
                );
                let mut track_reviews = review.track_reviews.unwrap_or_default();
                for member in review.members {
                    let tracks = match &member.reference {
                        DiscReference::RecordedPresent { copy_id, .. } => {
                            track_reviews.remove(copy_id)
                        }
                        _ => None,
                    };
                    let path = member
                        .relative_path
                        .map_or_else(|| "Unusable path".to_owned(), |path| format!("{path:?}"));
                    println!(
                        "Disc {} (line {}) · {path}",
                        member.disc_number, member.line_number
                    );
                    print_disc_reference(
                        member.reference,
                        member.verification,
                        "Use a path inside the playlist folder.",
                        "This review accepts CCD, CUE, GDI, MDS, TOC and CHD files.",
                    );
                    match tracks {
                        Some(DiscPlaylistTrackReview::Ccd { review }) => print_disc_ccd(review),
                        Some(DiscPlaylistTrackReview::Cue { review }) => print_disc_cue(review),
                        Some(DiscPlaylistTrackReview::Gdi { review }) => print_disc_gdi(review),
                        Some(DiscPlaylistTrackReview::Mds { review }) => print_disc_mds(review),
                        Some(DiscPlaylistTrackReview::Toc { review }) => print_disc_toc(review),
                        Some(DiscPlaylistTrackReview::Chd { review }) => print_disc_chd(review),
                        Some(DiscPlaylistTrackReview::DescriptorChanged) => {
                            println!(
                                "  The descriptor changed during the review. Rescan and review it again."
                            );
                        }
                        Some(DiscPlaylistTrackReview::Failed { message, .. }) => {
                            println!("  Disc review failed. {message}");
                        }
                        None => {}
                    }
                }
            }
            Ok(0)
        }
        Command::InspectDiscCue {
            copy_id,
            verify_files,
        } => {
            let review = library.inspect_disc_cue(&copy_id, verify_files).await?;
            if args.json {
                emit_json(&review)?;
            } else {
                print_disc_cue(review);
            }
            Ok(0)
        }
        Command::InspectDiscToc {
            copy_id,
            verify_files,
        } => {
            let review = library.inspect_disc_toc(&copy_id, verify_files).await?;
            if args.json {
                emit_json(&review)?;
            } else {
                print_disc_toc(review);
            }
            Ok(0)
        }
        Command::InspectDiscCcd {
            copy_id,
            verify_files,
        } => {
            let review = library.inspect_disc_ccd(&copy_id, verify_files).await?;
            if args.json {
                emit_json(&review)?;
            } else {
                print_disc_ccd(review);
            }
            Ok(0)
        }
        Command::InspectDiscMds {
            copy_id,
            verify_files,
        } => {
            let review = library.inspect_disc_mds(&copy_id, verify_files).await?;
            if args.json {
                emit_json(&review)?;
            } else {
                print_disc_mds(review);
            }
            Ok(0)
        }
        Command::InspectDiscChd {
            copy_id,
            parent_copy,
        } => {
            if let Some(candidate_id) = parent_copy {
                let review = library
                    .compare_disc_chd_parent(&copy_id, &candidate_id)
                    .await?;
                if args.json {
                    emit_json(&review)?;
                } else {
                    print_disc_chd_parent(review);
                }
            } else {
                let review = library.inspect_disc_chd(&copy_id).await?;
                if args.json {
                    emit_json(&review)?;
                } else {
                    print_disc_chd(review);
                }
            }
            Ok(0)
        }
        Command::InspectDiscPbp { copy_id } => {
            let review = library.inspect_disc_pbp(&copy_id).await?;
            if args.json {
                emit_json(&review)?;
            } else {
                println!(
                    "PlayStation PBP {} (SHA-256 {})",
                    review.copy_id, review.sha256
                );
                println!("{} stored bytes", review.stored_bytes);
                for (index, offset) in review.disc_header_offsets.iter().enumerate() {
                    println!("Disc {} header at byte {offset}", index + 1);
                }
            }
            Ok(0)
        }
        Command::InspectDiscGdi {
            copy_id,
            verify_files,
        } => {
            let review = library.inspect_disc_gdi(&copy_id, verify_files).await?;
            if args.json {
                emit_json(&review)?;
            } else {
                print_disc_gdi(review);
            }
            Ok(0)
        }
        Command::RaIdentity { copy_id, system_id } => {
            let identity = library.ra_identity(&copy_id, system_id).await?;
            if args.json {
                emit_json(&identity)?;
            } else {
                print_ra_identity(&identity);
            }
            Ok(0)
        }
        Command::RaIdentityBatch {
            copy_ids,
            system_id,
        } => {
            let identities = library.ra_identities(&copy_ids, system_id.get()).await?;
            if args.json {
                emit_json(&identities)?;
            } else {
                for identity in &identities {
                    println!("Copy {}", identity.copy_id);
                    print_ra_identity(identity);
                }
            }
            Ok(0)
        }
        Command::RaIdentityFolder {
            root_id,
            system_id,
            page_size,
            cursor,
        } => {
            let page = library
                .ra_identity_folder(&root_id, system_id.get(), page_size, cursor)
                .await?;
            if args.json {
                emit_json(&page)?;
            } else {
                for entry in &page.entries {
                    let availability = match entry.availability {
                        Availability::Present => "present",
                        Availability::Missing => "missing",
                    };
                    println!(
                        "{} ({}, {availability})",
                        terminal_label(&entry.relative_path),
                        entry.identity.copy_id
                    );
                    print_ra_identity(&entry.identity);
                }
                println!("{} files on this page", page.entries.len());
                if let Some(cursor) = &page.next_cursor {
                    println!("Next page cursor: {cursor}");
                }
            }
            Ok(0)
        }
        Command::WatchRoot {
            root_id,
            reconcile_seconds,
            periodic_only,
        } => {
            watch::run(
                &library,
                &root_id,
                std::time::Duration::from_secs(u64::from(reconcile_seconds.get())),
                periodic_only,
                args.json,
            )
            .await
        }
        Command::Rebind { root_id, path } => {
            scan_output(library.rebind_root(&root_id, path).await?, args.json)
        }
        Command::RelinkCartridge {
            copy_id,
            source_sha256,
            path,
        } => {
            let relink = library
                .relink_cartridge(&copy_id, &source_sha256, path)
                .await?;
            if args.json {
                emit_json(&relink)?;
            } else {
                println!(
                    "Relinked {} to {}",
                    relink.copy_id,
                    rabbitden_core::display_path(&relink.path)
                );
            }
            Ok(0)
        }
        Command::ScanJobs { page_size, cursor } => {
            let page = library
                .scan_job_page(ScanJobPageRequest { page_size, cursor })
                .await?;
            if args.json {
                emit_json(&page)?;
            } else if page.jobs.is_empty() {
                println!("No scan attempts yet.");
            } else {
                for job in &page.jobs {
                    print_job(job);
                }
                if let Some(cursor) = &page.next_cursor {
                    println!("For older attempts, use --cursor {cursor}");
                }
            }
            Ok(0)
        }
        Command::CancelScan { job_id } => {
            let job = library.cancel_scan(&job_id).await?;
            if args.json {
                emit_json(&job)?;
            } else {
                print_job(&job);
            }
            Ok(0)
        }
        Command::ScanIssues {
            job_id,
            page_size,
            cursor,
        } => {
            let page = library
                .scan_issues(ScanIssuePageRequest {
                    job_id,
                    page_size,
                    cursor,
                })
                .await?;
            if args.json {
                emit_json(&page)?;
            } else {
                for issue in &page.issues {
                    println!(
                        "{}: {} ({})",
                        issue.code,
                        rabbitden_core::display_path(&issue.path),
                        issue.message
                    );
                }
                println!("{} diagnostics on this page", page.issues.len());
                if let Some(cursor) = &page.next_cursor {
                    println!("Next page cursor: {cursor}");
                }
            }
            Ok(0)
        }
        Command::RetryScan { job_id } => scan_output(library.retry_scan(&job_id).await?, args.json),
        Command::LibraryPage {
            page_size,
            cursor,
            root,
            availability,
            query,
        } => {
            let page = library
                .library_page(LibraryPageRequest {
                    root_id: root,
                    availability: availability.map(Availability::from),
                    query,
                    page_size,
                    cursor,
                })
                .await?;
            if args.json {
                emit_json(&page)?;
            } else {
                for entry in &page.entries {
                    print_entry(entry);
                }
                println!("{} files on this page", page.entries.len());
                if let Some(cursor) = &page.next_cursor {
                    println!("Next page cursor: {cursor}");
                }
            }
            Ok(0)
        }
        Command::LibraryOverview => {
            let overview = library.library_overview().await?;
            if args.json {
                emit_json(&overview)?;
            } else {
                for root in &overview.roots {
                    println!(
                        "{} ({} files, {} missing)",
                        rabbitden_core::display_path(&root.root.path),
                        root.counts.files,
                        root.counts.missing
                    );
                }
                println!(
                    "{} files across {} folders ({} present, {} missing)",
                    overview.counts.files,
                    overview.roots.len(),
                    overview.counts.present,
                    overview.counts.missing
                );
            }
            Ok(0)
        }
        Command::Library => {
            let snapshot = library.snapshot().await?;
            if args.json {
                emit_json(&snapshot)?;
            } else if snapshot.entries.is_empty() {
                println!("Your library is empty. Run: raden scan <directory>");
            } else {
                for entry in &snapshot.entries {
                    print_entry(entry);
                }
                println!(
                    "{} files across {} roots",
                    snapshot.entries.len(),
                    snapshot.roots.len()
                );
            }
            Ok(0)
        }
        Command::Doctor => unreachable!("doctor returns before database initialization"),
        Command::VerifyPreparedCopy { .. }
        | Command::VerifyPreparedBatch { .. }
        | Command::VerifyRestoredSave { .. }
        | Command::CopyRestoredSave { .. } => {
            unreachable!("receipt verification uses explicit paths")
        }
        Command::ExportRaChecklistLink { .. } => {
            unreachable!("checklist export uses an explicit selection")
        }
        Command::InspectRetroarch { .. }
        | Command::PreviewRaChecklist { .. }
        | Command::InspectRaGameOverview { .. }
        | Command::InspectRaGameSetPage { .. }
        | Command::InspectRaSystemGamePage { .. }
        | Command::InspectRaSystemGameCatalog { .. } => {
            unreachable!("inspection uses explicit paths")
        }
        Command::Diagnostics { .. } => unreachable!(
            "diagnostics can read an existing workspace without opening it for updates"
        ),
        Command::RaCredentials { .. }
        | Command::RefreshRaSupportedFiles { .. }
        | Command::RefreshRaAccountProfile { .. }
        | Command::RefreshRaGameProgress { .. }
        | Command::RefreshRaGameSets { .. }
        | Command::RefreshRaGameIndex { .. }
        | Command::InspectBackup { .. }
        | Command::InspectLibraryExport { .. }
        | Command::PreviewRestore { .. }
        | Command::RestoreWorkspace { .. }
        | Command::PreviewReplace { .. }
        | Command::ReplaceWorkspace { .. }
        | Command::PreviewUndoReplacement { .. }
        | Command::UndoReplacement { .. } => unreachable!("recovery commands use explicit paths"),
    }
}

fn ra_capture_output(
    imported: rabbitden_core::RaCaptureImport,
    json: bool,
) -> rabbitden_core::Result<u8> {
    if json {
        emit_json(&imported)?;
    } else {
        let action = if imported.updated {
            "Imported"
        } else {
            "Already saved"
        };
        println!(
            "{action} {} hashes from {}",
            imported.hash_count, imported.source_url
        );
        println!(
            "Captured {} (SHA-256 {})",
            imported.captured_at, imported.capture_sha256
        );
    }
    Ok(0)
}

fn print_ra_hash_page_review(review: &rabbitden_core::RaHashPageReview) {
    use rabbitden_core::RaHashPageRawCopyMatches as RawMatches;

    println!(
        "{} · System {} · Game page {}",
        terminal_label(&review.candidate.title),
        review.system_id,
        review.page_game_id
    );
    println!("{}", review.source_url);
    println!(
        "Candidate captured {} (SHA-256 {})",
        review.candidate.captured_at, review.candidate.capture_sha256
    );
    if let Some(previous) = &review.previous {
        println!(
            "Saved capture {} (SHA-256 {})",
            previous.captured_at, previous.capture_sha256
        );
        if previous.title != review.candidate.title {
            println!("Saved title {}", terminal_label(&previous.title));
        }
    } else {
        println!("There is no saved listing for this system and game page.");
    }
    if !review.would_update && !matches!(&review.raw_copy_matches, RawMatches::SystemUnavailable) {
        println!("This capture is already saved.");
        return;
    }
    println!(
        "{} added, {} removed and {} changed supported hashes.",
        review.added.len(),
        review.removed.len(),
        review.changed.len()
    );
    let count = match &review.raw_copy_matches {
        RawMatches::Available { counts_by_hash } => Some(counts_by_hash),
        RawMatches::WorkspaceUnavailable => {
            println!("A workspace is required to compare saved raw copies.");
            None
        }
        RawMatches::SystemUnavailable => {
            println!("Import and saved raw-copy comparison are unavailable for this system.");
            None
        }
    };
    let raw_copies = |row: &rabbitden_core::RaSupportedHash| {
        count.and_then(|counts| counts.get(&row.ra_hash).copied())
    };
    for row in &review.added {
        print_supported_hash_change("Added", row, raw_copies(row));
    }
    for row in &review.removed {
        print_supported_hash_change("Removed", row, raw_copies(row));
    }
    for change in &review.changed {
        print_supported_hash_change("Before", &change.before, None);
        print_supported_hash_change("After", &change.after, raw_copies(&change.after));
    }
}

fn print_supported_hash_change(
    label: &str,
    row: &rabbitden_core::RaSupportedHash,
    raw_copies: Option<u64>,
) {
    let labels = if row.labels.is_empty() {
        "none".to_owned()
    } else {
        row.labels.join(", ")
    };
    let patch = row.patch_url.as_deref().unwrap_or("none");
    let matched = raw_copies.map_or_else(String::new, |count| {
        let noun = if count == 1 { "copy" } else { "copies" };
        format!(" · {count} saved raw {noun}")
    });
    println!(
        "{label} {} with labels {labels} and patch {patch}{matched}",
        row.ra_hash
    );
}

fn game_index_output(result: RaGameIndexImport, json: bool) -> rabbitden_core::Result<u8> {
    if json {
        emit_json(&result)?;
    } else {
        println!(
            "Updated {} games from {} records.",
            result.updated_games, result.received_games
        );
        println!(
            "{} on {} (SHA-256 {})",
            catalog_source_label(result.source_kind),
            result.captured_at,
            result.capture_sha256
        );
    }
    Ok(0)
}

fn print_ra_checklist(
    preview: &rabbitden_core::RaChecklistPreview,
    routes: Option<&[rabbitden_core::RaChecklistSavedSetRoute]>,
) {
    let status = if routes.is_some() {
        "Preview with saved set-route evidence. Player progress is unverified."
    } else {
        "Preview of the link’s list. Identity and progress are unverified."
    };
    print_ra_checklist_definition(preview, routes, status);
}

fn print_ra_checklist_definition(
    preview: &rabbitden_core::RaChecklistPreview,
    routes: Option<&[rabbitden_core::RaChecklistSavedSetRoute]>,
    status: &str,
) {
    use rabbitden_core::{RaChecklistKind as Kind, RaChecklistReference as Reference};
    let saved = routes.map(|routes| {
        routes
            .iter()
            .filter_map(|route| Some(((route.game_id, route.set_id), route.evidence.as_ref()?)))
            .collect::<std::collections::HashMap<_, _>>()
    });

    let label = match preview.kind {
        Kind::Game => "Game checklist",
        Kind::Achievement => "Achievement checklist",
    };
    println!("{label} for {}", terminal_label(&preview.target_account));
    println!("{status}");
    for group in &preview.groups {
        let ambiguous = group.ambiguous_set_ids();
        println!();
        if let Some(heading) = &group.heading {
            println!("{}", terminal_label(heading));
        }
        for reference in &group.references {
            let description = match reference {
                Reference::GameSet { set_id, .. } if ambiguous.contains(set_id) => {
                    " (unresolved, multiple parents in this group)".to_owned()
                }
                Reference::GameSet { game_id, set_id } => {
                    saved.as_ref().map_or_else(String::new, |routes| {
                        match routes.get(&(*game_id, *set_id)) {
                            Some(route) => format!(
                                " (backing game {}, saved {})",
                                route.backing_game_id, route.captured_at
                            ),
                            None => " (unresolved from saved set routes)".to_owned(),
                        }
                    })
                }
                _ => String::new(),
            };
            println!("- {}{description}", checklist_reference_label(reference));
        }
    }
}

fn print_achievement_checklist_set_review(
    review: &rabbitden_core::RaAchievementChecklistSetReview,
) {
    print_ra_checklist_definition(
        &review.preview,
        None,
        "Preview with a saved selected-set capture. Player progress is unverified.",
    );
    let set = &review.saved_set;
    println!(
        "\nSaved set {} for game {} (backing game {})",
        set.set_id, set.game_id, set.backing_game_id,
    );
    println!("Captured {} from {}", set.captured_at, set.source_url);
    print_achievement_checklist_membership(&set.membership);
}

fn print_achievement_checklist_stored_set_review(
    review: &rabbitden_core::RaSavedAchievementChecklistSetReview,
) {
    print_ra_checklist_definition(
        &review.preview,
        None,
        "Preview with saved set-route evidence. Player progress is unverified.",
    );
    let (game_id, set_id) = (review.game_id, review.set_id);
    let Some(set) = &review.saved_set else {
        println!("\nNo saved route for game {game_id} and set {set_id}.");
        return;
    };
    print!("\nSaved set {set_id} for game {game_id}");
    if let Some(backing_game_id) = set.backing_game_id {
        print!(" (backing game {backing_game_id})");
    }
    println!();
    println!(
        "Captured {} from {}",
        set.captured_at,
        terminal_label(&set.source_url)
    );
    print_achievement_checklist_membership(&set.membership);
}

fn print_achievement_checklist_membership(
    membership: &rabbitden_core::RaAchievementChecklistSetMatches,
) {
    use rabbitden_core::RaAchievementChecklistSetMatches as Matches;
    match membership {
        Matches::CaptureUnavailable => {
            println!("Published achievement membership is unavailable in this capture.")
        }
        Matches::Complete {
            matched_achievement_ids,
            absent_achievement_ids,
        } => {
            println!("IDs in this saved set · {matched_achievement_ids:?}");
            println!("IDs absent from this saved set · {absent_achievement_ids:?}");
        }
    }
}

fn checklist_reference_label(reference: &rabbitden_core::RaChecklistReference) -> String {
    use rabbitden_core::RaChecklistReference as Reference;
    match reference {
        Reference::Game { game_id } => format!("Game {game_id}"),
        Reference::GameSet { game_id, set_id } => format!("Game {game_id}, set {set_id}"),
        Reference::Achievement { achievement_id } => format!("Achievement {achievement_id}"),
    }
}

fn terminal_label(text: &str) -> String {
    let mut displayed = String::with_capacity(text.len());
    for character in text.chars() {
        // Escape the Unicode Bidi_Control property while retaining RTL letters.
        if character.is_control()
            || matches!(
                character,
                '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
            )
        {
            displayed.extend(character.escape_unicode());
        } else {
            displayed.push(character);
        }
    }
    displayed
}

fn print_public_game_advisories(advisories: &[rabbitden_core::RaPublicGameAdvisory]) {
    for advisory in advisories {
        use rabbitden_core::RaPublicGameAdvisoryKind;
        let label = match advisory.kind {
            RaPublicGameAdvisoryKind::MatureContent => "Mature Content",
            RaPublicGameAdvisoryKind::PhotosensitiveEpilepsyWarning => {
                "Photosensitive Epilepsy Warning"
            }
        };
        println!("{label} (game {})", advisory.game_id);
        println!("{}", advisory.official_url);
    }
}

fn print_public_game_overview(game: rabbitden_core::RaPublicGameOverview) {
    println!("{} (RetroAchievements game {})", game.title, game.game_id);
    println!("{} (system {})", game.system_name, game.system_id);
    println!(
        "{} published achievements, {} release records, {} selectable sets.",
        game.published_achievements,
        game.releases.len(),
        game.selectable_sets.len()
    );
    println!("Captured {} from {}", game.captured_at, game.source_url);
    print_public_game_advisories(&game.advisories);
    if !game.contributor_credits.is_empty() {
        println!("Contributor credits published for game {}", game.game_id);
        for credit in game.contributor_credits {
            use rabbitden_core::RaPublicGameCreditRole as Role;
            let role = match credit.role {
                Role::AchievementAuthor => "Achievement author",
                Role::AchievementMaintainer => "Achievement maintainer",
                Role::AchievementArtwork => "Achievement artwork",
                Role::AchievementDesign => "Achievement design",
                Role::AchievementSetArtwork => "Achievement set artwork",
                Role::AchievementSetBanner => "Achievement set banner",
                Role::AchievementLogic => "Achievement logic",
                Role::AchievementSetPlaytesting => "Achievement set playtesting",
                Role::AchievementWriting => "Achievement writing",
                Role::HashCompatibilityTesting => "Hash compatibility testing",
            };
            println!("{role} · {}", terminal_label(&credit.display_name));
        }
    }
    for membership in game.selectable_sets {
        println!(
            "Set {} (relationship {}, {}) — {} published achievements",
            membership.set_id,
            membership.relationship_id,
            membership.source_type,
            membership.published_achievements
        );
    }
}

fn print_public_achievement_groups(grouping: &rabbitden_core::RaPublicAchievementGroups) {
    if grouping.groups.is_empty() {
        println!("The saved published set has no Achievement Groups.");
        return;
    }

    println!("Achievement Groups");
    for group in &grouping.groups {
        println!(
            "  {} · {} published",
            terminal_label(&group.label),
            group.published_achievement_ids.len(),
        );
    }
    println!(
        "  {} published outside a group",
        grouping.ungrouped_achievement_ids.len(),
    );
}

fn print_public_set_route(route: &rabbitden_core::RaSavedPublicSetRoute) {
    println!(
        "{} (game {}), set {}, backing game {}",
        route.game_title, route.game_id, route.set_id, route.backing_game_id
    );
    println!("Captured {} from {}", route.captured_at, route.source_url);
    for membership in &route.memberships {
        println!(
            "Relationship {} ({})",
            membership.relationship_id, membership.source_type
        );
    }
}

fn print_public_catalog_game(game: &rabbitden_core::RaPublicSystemGame) {
    println!(
        "{} · {} · {} published achievements",
        game.game_id, game.title, game.published_achievements
    );
    println!("{}", game.hashes_page_url);
}

fn catalog_source_label(source: RaCatalogSourceKind) -> &'static str {
    match source {
        RaCatalogSourceKind::OfflineCapture => "Offline capture",
        RaCatalogSourceKind::WebApi => "Web API response",
    }
}

fn print_game_ownership(result: &RaGameOwnership) {
    print_ra_identity(&result.identity);
    match &result.ownership {
        RaOwnerState::HashUnavailable => {
            println!("A current saved hash is required to check the owner index.")
        }
        RaOwnerState::Unknown => {
            println!("The saved game index has no owner for this hash.")
        }
        RaOwnerState::MultipleGames => {
            println!("The saved game index links this hash to multiple games.")
        }
        RaOwnerState::Matched { game } => {
            println!(
                "The saved game index links this hash to {} (RetroAchievements game {}).",
                terminal_label(&game.title),
                game.game_id
            );
            println!(
                "{} from {} on {}.",
                catalog_source_label(game.source_kind),
                terminal_label(&game.source_url),
                terminal_label(&game.captured_at)
            );
        }
    }
}

fn game_sets_output(catalog: Option<RaGameSets>, json: bool) -> rabbitden_core::Result<u8> {
    if json {
        emit_json(&catalog)?;
    } else if let Some(catalog) = catalog {
        println!("RetroAchievements game {}", catalog.game_id);
        if catalog.sets.is_empty() {
            println!("The catalog lists no achievement sets for this game.");
        }
        for set in catalog.sets {
            let kind = set_kind_label(set.kind);
            if let Some(title) = set.title {
                println!("{kind} set {} ({title})", set.set_id);
            } else {
                println!("{kind} set {}", set.set_id);
            }
        }
        let timestamp = match catalog.source_kind {
            RaCatalogSourceKind::OfflineCapture => "Captured",
            RaCatalogSourceKind::WebApi => "Fetched",
        };
        println!(
            "{} · {timestamp} {} (SHA-256 {})",
            catalog_source_label(catalog.source_kind),
            catalog.captured_at,
            catalog.capture_sha256
        );
    } else {
        println!("No saved achievement-set catalog for that game.");
    }
    Ok(0)
}

fn set_kind_label(kind: RaSetKind) -> &'static str {
    match kind {
        RaSetKind::Base => "Base",
        RaSetKind::Bonus => "Bonus",
        RaSetKind::Challenge => "Challenge",
        RaSetKind::Specialty => "Specialty",
        RaSetKind::Exclusive => "Exclusive",
        RaSetKind::PlannedBonus => "Planned Bonus",
        RaSetKind::PlannedChallenge => "Planned Challenge",
        RaSetKind::PlannedSpecialty => "Planned Specialty",
    }
}

fn print_ra_game_set_progress(review: &RaSavedGameSetProgress) {
    use RaSavedSetProgressGap as Gap;
    use RaSavedSetProgressState::{Captured, Unavailable};

    let Some(catalog) = &review.catalog else {
        println!(
            "No saved achievement-set catalog for game {}.",
            review.game_id
        );
        return;
    };
    println!("RetroAchievements game {}", review.game_id);
    println!("Account {}", review.account_ulid);
    println!(
        "{} from {} on {}",
        catalog_source_label(catalog.source_kind),
        terminal_label(&catalog.source_url),
        terminal_label(&catalog.captured_at)
    );
    if catalog.sets.is_empty() {
        println!("The saved catalog lists no achievement sets for this game.");
    }
    for row in &catalog.sets {
        let kind = set_kind_label(row.set.kind);
        if let Some(title) = &row.set.title {
            println!(
                "\n{kind} set {} ({})",
                row.set.set_id,
                terminal_label(title)
            );
        } else {
            println!("\n{kind} set {}", row.set.set_id);
        }
        let (set_evidence, progress_source) = match &row.progress {
            Captured {
                set_evidence,
                progress_source,
                captured_published_total,
                unlocked_achievements,
                hardcore_unlocks,
                highest_award,
            } => {
                println!(
                    "In saved progress, {unlocked_achievements} of {captured_published_total} unlocked in either mode. {hardcore_unlocks} in Hardcore."
                );
                if let Some(award) = highest_award {
                    println!(
                        "This capture lists {} as the highest award, granted on {}.",
                        official_award_label(award.kind),
                        terminal_label(&award.awarded_at)
                    );
                } else {
                    println!("No award reported in this saved capture.");
                }
                (Some(set_evidence), Some(progress_source))
            }
            Unavailable {
                reason,
                set_evidence,
                progress_source,
            } => {
                println!(
                    "{}",
                    match reason {
                        Gap::PublishedMembershipUnavailable =>
                            "Progress unavailable. Save the exact set’s published achievement list.",
                        Gap::BackingGameUnavailable =>
                            "Progress unavailable. The saved set capture does not verify its backing game.",
                        Gap::ProgressDetailsUnavailable =>
                            "Progress unavailable. No saved achievement details for this set and account.",
                        Gap::PublishedMembershipMismatch =>
                            "Progress unavailable. The saved account details and published set list different achievements.",
                        Gap::PublishedCatalogMismatch =>
                            "Progress unavailable. The current catalog and saved set capture give different published totals.",
                        Gap::UnlockCountsMismatch =>
                            "Progress unavailable. Saved unlock dates and totals disagree.",
                    }
                );
                (set_evidence.as_ref(), progress_source.as_ref())
            }
        };
        if let Some(evidence) = set_evidence {
            println!(
                "Set captured {} from {}",
                terminal_label(&evidence.captured_at),
                terminal_label(&evidence.source_url)
            );
        }
        if let Some(source) = progress_source {
            println!(
                "Progress captured {} from {}",
                terminal_label(&source.fetched_at),
                terminal_label(&source.source_url)
            );
        }
    }
}

fn subset_choice_label(choice: RaSubsetChoice) -> &'static str {
    match choice {
        RaSubsetChoice::Include => "Include",
        RaSubsetChoice::Exclude => "Exclude",
    }
}

fn subset_default_output(default: RaSubsetDefault, json: bool) -> rabbitden_core::Result<u8> {
    if json {
        emit_json(&default)?;
    } else {
        println!("Account ULID {}", default.account_ulid);
        if let Some(choice) = default.bonus_choice {
            println!(
                "Local Bonus set default is {}.",
                subset_choice_label(choice)
            );
        } else {
            println!("No local Bonus set default saved.");
        }
    }
    Ok(0)
}

fn subset_choice_output(preference: RaSubsetPreference, json: bool) -> rabbitden_core::Result<u8> {
    if json {
        emit_json(&preference)?;
        return Ok(0);
    }
    println!(
        "RetroAchievements game {}, set {}",
        preference.game_id, preference.set_id
    );
    println!("Account ULID {}", preference.account_ulid);
    if let Some(kind) = preference.catalog_kind {
        println!("{} set in the saved catalog.", set_kind_label(kind));
    } else {
        println!("The saved catalog has no match for this set.");
    }
    if let Some(choice) = preference.game_override {
        println!("Saved game override is {}.", subset_choice_label(choice));
    }
    if let Some(effective) = preference.effective {
        let source = match effective.source {
            RaSubsetChoiceSource::GameOverride => "game override",
            RaSubsetChoiceSource::AccountDefault => "account default",
            RaSubsetChoiceSource::ChallengeOptIn => "Challenge set opt-in rule",
        };
        println!(
            "Local preference is {} ({source}).",
            subset_choice_label(effective.choice)
        );
    } else {
        println!("No effective local subset preference.");
    }
    Ok(0)
}

async fn require_selected_account(
    library: &rabbitden_core::Library,
) -> rabbitden_core::Result<String> {
    library
        .selected_ra_account()
        .await?
        .map(|profile| profile.account_ulid)
        .ok_or(Error::InvalidRaAccountIdentifier(
            "Choose a saved profile with raden ra-account select, or pass --account",
        ))
}

fn print_ra_player_goal(goal: &RaPlayerGoal) {
    let kind = match goal.kind {
        RaPlayerGoalKind::Beat => "Beat",
        RaPlayerGoalKind::Complete => "Complete",
        RaPlayerGoalKind::Master => "Master",
    };
    let mode = match goal.mode {
        PlayMode::Casual => "Casual",
        PlayMode::Hardcore => "Hardcore",
    };
    println!("{kind} · {mode} · Achievement set {}", goal.set_id);
    if !goal.target_available {
        println!("The saved set is unavailable. You can keep this goal or choose another set.");
    }
}

fn print_ra_player_goal_assessment(assessment: &RaPlayerGoalAssessment) {
    use RaPlayerGoalAssessment::{Assessed, NoGoal, Unavailable};
    use RaPlayerGoalEvidenceGap as Gap;
    let (set_evidence, progress_source) = match assessment {
        NoGoal => {
            println!("No local goal saved for this game.");
            return;
        }
        Unavailable {
            goal,
            reason,
            set_evidence,
            progress_source,
        } => {
            print_ra_player_goal(goal);
            println!(
                "{}",
                match reason {
                    Gap::TargetUnavailable =>
                        "The saved goal needs an available published set for assessment.",
                    Gap::PublishedMembershipUnavailable =>
                        "The exact saved set needs a complete published achievement list.",
                    Gap::BackingGameUnavailable =>
                        "The saved set capture does not verify its backing game.",
                    Gap::ProgressDetailsUnavailable =>
                        "Saved achievement progress details are unavailable for this profile and set.",
                    Gap::PublishedMembershipMismatch =>
                        "The saved progress and published set list have different achievement coverage.",
                    Gap::PublishedCatalogMismatch =>
                        "The saved catalog has a different published count. Refresh the exact set capture before assessing this goal.",
                    Gap::UnlockCountsMismatch =>
                        "The saved unlock dates and progress totals disagree.",
                    Gap::AchievementTypesUnavailable =>
                        "The saved progress lacks achievement types needed to assess Beat.",
                    Gap::NoBeatRequirements =>
                        "The saved progress contains no Progression or Win Condition achievements.",
                }
            );
            (set_evidence.as_ref(), progress_source.as_ref())
        }
        Assessed {
            goal,
            set_evidence,
            progress_source,
            remaining_required,
            win_condition_remaining,
            requirements_met,
        } => {
            print_ra_player_goal(goal);
            if *requirements_met {
                println!("This goal’s requirements are met in saved progress.");
            } else {
                if *remaining_required > 0 {
                    println!(
                        "Required achievements remaining in saved progress: {remaining_required}"
                    );
                }
                if *win_condition_remaining {
                    println!("Earn any one Win Condition in the goal’s mode.");
                }
            }
            (Some(set_evidence), Some(progress_source))
        }
    };
    if let Some(evidence) = set_evidence {
        println!(
            "Set captured {} from {}",
            evidence.captured_at,
            terminal_label(&evidence.source_url)
        );
    }
    if let Some(source) = progress_source {
        println!(
            "Progress captured {} from {}",
            source.fetched_at, source.source_url
        );
    }
}

fn launch_mode_output(preference: LaunchModePreference, json: bool) -> rabbitden_core::Result<u8> {
    if json {
        emit_json(&preference)?;
        return Ok(0);
    }
    if let Some(game_id) = preference.game_id {
        println!("RetroAchievements game {game_id}");
    }
    if let Some(mode) = preference.preferred_mode {
        let label = match mode {
            PlayMode::Casual => "Casual",
            PlayMode::Hardcore => "Hardcore",
        };
        let source = if preference.game_override.is_some() {
            "game override"
        } else {
            "workspace default"
        };
        println!("Preferred launch mode is {label} ({source}).");
    } else {
        println!("No launch mode preference saved.");
    }
    Ok(0)
}

fn achievement_type_label(kind: Option<RaAchievementType>) -> &'static str {
    match kind {
        Some(RaAchievementType::Progression) => "Progression",
        Some(RaAchievementType::WinCondition) => "Win Condition",
        Some(RaAchievementType::Missable) => "Missable",
        Some(RaAchievementType::NoType) => "No type",
        None => "Type unavailable",
    }
}

fn official_award_label(kind: RaOfficialAwardKind) -> &'static str {
    match kind {
        RaOfficialAwardKind::Mastered => "Mastered",
        RaOfficialAwardKind::Completed => "Completed",
        RaOfficialAwardKind::BeatenHardcore => "Beaten (Hardcore)",
        RaOfficialAwardKind::BeatenCasual => "Beaten (Casual)",
    }
}

fn game_progress_output(
    progress: Option<RaAccountGameProgress>,
    json: bool,
) -> rabbitden_core::Result<u8> {
    if json {
        emit_json(&progress)?;
    } else if let Some(progress) = progress {
        println!(
            "{} (RetroAchievements game {})",
            progress.title, progress.game_id
        );
        println!("Account ULID {}", progress.account_ulid);
        println!("Published achievements {}", progress.published_achievements);
        println!("Unlocked achievements {}", progress.unlocked_achievements);
        println!("Hardcore unlocks {}", progress.hardcore_unlocks);
        if let Some(award) = progress.highest_award {
            let title = official_award_label(award.kind);
            println!("RetroAchievements granted {title} on {}.", award.awarded_at);
        } else {
            println!("RetroAchievements reported no award for this game.");
        }
        println!("Fetched {}.", progress.fetched_at);
    } else {
        println!("No cached RetroAchievements progress for that account and game.");
    }
    Ok(0)
}

fn profile_output(profile: Option<RaAccountProfile>, json: bool) -> rabbitden_core::Result<u8> {
    if json {
        emit_json(&profile)?;
    } else if let Some(profile) = profile {
        println!("{} ({})", profile.display_name, profile.account_ulid);
        println!("Hardcore points {}", profile.hardcore_points);
        println!("Casual points {}", profile.casual_points);
        let tracked = match profile.rank_tracking {
            RaRankTracking::Tracked => "Tracked",
            RaRankTracking::Untracked => "Untracked",
        };
        println!("{tracked} in the saved RetroAchievements profile.");
        println!("Fetched {}.", profile.fetched_at);
    } else {
        println!("No cached profile for that RetroAchievements account ULID.");
    }
    Ok(0)
}

fn supported_file_import_output(
    result: RaSupportedFileImport,
    json: bool,
) -> rabbitden_core::Result<u8> {
    if json {
        emit_json(&result)?;
    } else {
        let action = match (result.source.source_kind, result.updated) {
            (RaCatalogSourceKind::OfflineCapture, true) => "Imported",
            (RaCatalogSourceKind::OfflineCapture, false) => "Already cached",
            (RaCatalogSourceKind::WebApi, _) => "Refreshed",
        };
        println!(
            "{action} {} supported files for RetroAchievements game {}.",
            result.received_files, result.source.game_id
        );
        println!(
            "Captured {} (SHA-256 {})",
            result.source.captured_at, result.source.capture_sha256
        );
    }
    Ok(0)
}

fn print_retroarch_support_context(context: rabbitden_core::RetroArchSupportContext) {
    use rabbitden_core::{RetroArchSupportContext as Context, RetroArchSupportListing as Listing};

    let Context::ObservedPlay {
        system_id,
        page_game_id,
        source_url,
        ra_hash,
        started_at,
        current_listing,
    } = context
    else {
        println!("No saved local RetroArch play for this inventory version.");
        return;
    };
    println!("Local RetroArch play started at {started_at}.");
    println!("RetroAchievements system {system_id}, observed listing page {page_game_id}");
    println!("RetroAchievements hash {ra_hash}");
    println!("{source_url}");
    match current_listing {
        Listing::Unlisted => println!("The hash has no match in the saved listings."),
        Listing::Conflicting => println!("Several saved listings match this hash."),
        Listing::DifferentPage { page_game_id } => {
            println!("The only saved match is now page {page_game_id}.");
        }
        Listing::SamePage { capture_sha256 } => {
            println!("The observed page is still the only saved match.");
            println!("Current listing capture SHA-256 {capture_sha256}");
        }
    }
}

fn report_ra_preparation(preparation: &RaPreparation, json: bool) -> rabbitden_core::Result<u8> {
    if json {
        emit_json(preparation)?;
    } else {
        print_ra_preparation(preparation);
    }
    let completed = matches!(preparation, RaPreparation::Prepared { copy } if copy.directory_sync_error.is_none());
    Ok(u8::from(!completed))
}

fn print_ra_preparation(preparation: &RaPreparation) {
    match preparation {
        RaPreparation::CopyRejected { reason } => print_ra_probe(reason),
        RaPreparation::PatchRejected { reason } => {
            eprintln!("Patch rejected. {reason}")
        }
        RaPreparation::PatchNotListed => {
            eprintln!(
                "No qualified RAPatches archive is listed for the selected game and target hash."
            );
        }
        RaPreparation::PatchSelectionRequired { target_ra_hashes } => {
            eprintln!(
                "Several catalog patches match the saved listing. Choose a target with --catalog-patch <target-md5>."
            );
            for hash in target_ra_hashes {
                eprintln!("{hash}");
            }
        }
        RaPreparation::PatchListingsUnverified { target_ra_hashes } => {
            eprintln!(
                "The saved listing does not uniquely match any of these catalog patch targets. Refresh the listing and try again."
            );
            for hash in target_ra_hashes {
                eprintln!("{hash}");
            }
        }
        RaPreparation::PatchReferenceChanged => {
            eprintln!("The catalog patch reference changed during preparation.");
        }
        RaPreparation::PatchDownloadFailed { reason } => eprintln!("{reason}"),
        RaPreparation::PatchTargetMismatch { expected, actual } => {
            eprintln!(
                "The patched cartridge has RetroAchievements hash {actual}. Expected {expected}."
            );
        }
        RaPreparation::ListingUnverified { ra_hash } => {
            eprintln!("Hash {ra_hash} needs a unique match to the selected listing.");
        }
        RaPreparation::InvalidOutputExtension { expected } => {
            eprintln!("Choose an output file ending in .{expected}.");
        }
        RaPreparation::InvalidOutputExtensions { allowed } => {
            eprintln!(
                "Choose an output file ending in one of .{}.",
                allowed.join(", .")
            );
        }
        RaPreparation::OutputExists { output } => {
            eprintln!(
                "The output already exists at {}.",
                rabbitden_core::display_path(&output.to_string_lossy())
            );
        }
        RaPreparation::DestinationRecorded { output } => {
            eprintln!(
                "An earlier preparation uses {}. Choose a different filename or folder.",
                rabbitden_core::display_path(&output.to_string_lossy())
            );
        }
        RaPreparation::Prepared { copy } => {
            println!(
                "Prepared {}",
                rabbitden_core::display_path(&copy.output.to_string_lossy())
            );
            println!("RetroAchievements hash {}", copy.ra_hash);
            println!("Output SHA-256 {}", copy.output_sha256);
            if let Some(patch) = &copy.patch {
                let format = patch.format.to_ascii_uppercase();
                println!("{format} patch SHA-256 {}", patch.patch_sha256);
                if let Some(input_sha256) = &patch.input_sha256 {
                    println!("Decoded input SHA-256 {input_sha256}");
                }
                if let Some(archive_sha256) = &patch.archive_sha256 {
                    println!("{format} archive SHA-256 {archive_sha256}");
                }
                if let Some(catalog) = &patch.catalog {
                    println!("{format} archive source {}", catalog.download_url);
                }
            }
            if let Some(error) = &copy.directory_sync_error {
                eprintln!(
                    "The output was created. The operating system could not sync its directory. {error}"
                );
            }
        }
    }
}

fn print_prepared_verification(state: &rabbitden_core::RaPreparedVerificationState) {
    use rabbitden_core::RaPreparedVerificationState as State;

    match state {
        State::Verified { ra_hash } => {
            println!("The cartridge matches the saved output and RA hash {ra_hash}.");
        }
        State::OutputMissing => println!("The selected cartridge is missing."),
        State::OutputChanged => {
            println!("The selected cartridge differs from the saved output.")
        }
        State::EngineChanged => {
            println!("The receipt used a different rcheevos version.")
        }
        State::ReaderChanged => {
            println!("The file reader or validation rules changed. Prepare this copy again.")
        }
        State::IdentityMismatch { expected, actual } => {
            println!("The receipt gives RA hash {expected}. rcheevos returned {actual}.");
        }
        State::UnsupportedCartridge { reason } => print_ra_probe(reason),
    }
}

fn print_ra_probe(result: &RaHashStatus) {
    match result {
        RaHashStatus::Computed {
            ra_hash,
            engine_version,
            ..
        } => {
            println!("RetroAchievements hash {ra_hash} from rcheevos {engine_version}");
            println!("Run identify-ra-copy to check imported captures.");
        }
        RaHashStatus::UnsupportedSystem => println!("This system's hash is unavailable."),
        RaHashStatus::ArchiveRejected { reason } => {
            println!("Could not read this file: {reason}.");
            if let rabbitden_core::ArchiveReadError::ResourceLimit { resource, .. } = reason {
                use rabbitden_core::ArchiveResource;
                let option = match resource {
                    ArchiveResource::SourceBytes => "--ra-source-mib",
                    ArchiveResource::DecodedBytes => "--ra-decoded-mib",
                    ArchiveResource::MetadataBytes => "--ra-metadata-kib",
                    ArchiveResource::Entries => "--ra-archive-entries",
                    ArchiveResource::DictionaryMemory => "--ra-dictionary-mib",
                    ArchiveResource::ExpandedBlockBytes => "--ra-block-mib",
                };
                println!(
                    "Retry with a larger {option} budget, or select an extracted cartridge copy."
                );
            }
        }
        RaHashStatus::UnsupportedFormat => println!("This image format is unsupported."),
        RaHashStatus::RejectedImage => println!("The cartridge image is incomplete."),
        RaHashStatus::EngineRejected => println!("rcheevos rejected this image."),
        RaHashStatus::CopyUnavailable => println!("The library copy is unavailable."),
        RaHashStatus::CopyChanged => println!("The copy changed. Rescan its folder and try again."),
    }
}

fn print_disc_cue(review: rabbitden_core::DiscCueReview) {
    use rabbitden_core::DiscCueTrackIssue;

    println!("CUE sheet {} (SHA-256 {})", review.copy_id, review.sha256);
    for file in review.files {
        let path = file
            .relative_path
            .map_or_else(|| "Unusable path".to_owned(), |path| format!("{path:?}"));
        println!(
            "File on line {} · {path} ({:?})",
            file.line_number, file.file_type
        );
        print_disc_reference(
            file.reference,
            file.verification,
            "Use a path inside the CUE folder.",
            "This CUE file type is unsupported.",
        );
        for track in file.tracks {
            println!(
                "  Track {:02} ({:?}, line {})",
                track.track_number, track.mode, track.line_number
            );
            for index in track.indexes {
                println!(
                    "    Index {:02} at {} (line {})",
                    index.index_number, index.file_time, index.line_number
                );
            }
        }
    }
    for issue in review.track_issues {
        let (command, line_number) = match issue {
            DiscCueTrackIssue::InvalidTrack { line_number } => ("TRACK", line_number),
            DiscCueTrackIssue::InvalidIndex { line_number } => ("INDEX", line_number),
        };
        println!("Correct the {command} declaration on line {line_number}.");
    }
}

fn print_disc_toc(review: rabbitden_core::DiscTocReview) {
    use rabbitden_core::DiscTocSourceIssue;

    println!("TOC file {} (SHA-256 {})", review.copy_id, review.sha256);
    for track in review.tracks {
        let subchannel = track
            .subchannel_mode
            .map_or_else(String::new, |mode| format!(" {mode:?}"));
        println!(
            "Track {} (line {}) · {:?}{subchannel}",
            track.track_number, track.line_number, track.mode
        );
        for file in track.files {
            let path = file
                .relative_path
                .map_or_else(|| "Unusable path".to_owned(), |path| format!("{path:?}"));
            println!("  {} on line {} · {path}", file.directive, file.line_number);
            print_disc_reference(
                file.reference,
                file.verification,
                "Use a path inside the TOC folder.",
                "This TOC file reference is unsupported.",
            );
        }
    }
    for issue in review.source_issues {
        match issue {
            DiscTocSourceIssue::InvalidFile { line_number } => {
                println!("Use a quoted filename on line {line_number}.");
            }
            DiscTocSourceIssue::FileBeforeTrack { line_number } => {
                println!("Place the file declaration on line {line_number} after its TRACK.");
            }
            DiscTocSourceIssue::UnsupportedInput {
                line_number,
                directive,
            } => {
                println!("The {directive} source on line {line_number} needs a regular file.");
            }
        }
    }
}

fn print_disc_gdi(review: rabbitden_core::DiscGdiReview) {
    use rabbitden_core::DiscGdiTrackExtent as Extent;

    println!("GDI file {} (SHA-256 {})", review.copy_id, review.sha256);
    for track in review.tracks {
        let inventory = track.inventory;
        let path = inventory
            .relative_path
            .map_or_else(|| "Unusable path".to_owned(), |path| format!("{path:?}"));
        println!(
            "Track {} (line {}) · {path} · sector {} · type {} · {} bytes per sector · file offset {}",
            inventory.track_number,
            inventory.line_number,
            inventory.start_sector,
            inventory.track_type,
            inventory.sector_size,
            inventory.file_offset
        );
        print_disc_reference(
            inventory.reference,
            inventory.verification,
            "Use a path inside the GDI folder.",
            "This GDI track type or sector size is unsupported.",
        );
        match track.file_extent {
            Some(Extent::OffsetBeyondEnd { file_bytes }) => {
                println!("The file offset is beyond the end of the {file_bytes}-byte track file.");
            }
            Some(Extent::NoCompleteSector { remaining_bytes }) => {
                println!(
                    "A complete sector exceeds the remaining byte count of {remaining_bytes}."
                );
            }
            Some(Extent::Sectors {
                complete_sectors,
                trailing_bytes,
            }) => {
                println!(
                    "The sector count from the offset is {complete_sectors}. The trailing byte count is {trailing_bytes}."
                );
            }
            None => {}
        }
    }
}

fn print_disc_ccd(review: rabbitden_core::DiscCcdReview) {
    println!(
        "CloneCD version {} control file {} (SHA-256 {})",
        review.version, review.copy_id, review.sha256
    );
    for (label, sidecar) in [
        ("Disc data", review.data),
        ("Subchannel data", review.subchannel),
    ] {
        println!("{label} ({:?})", sidecar.expected_path);
        if sidecar.files.is_empty() {
            println!("  No matching copy in the saved inventory.");
        }
        for file in sidecar.files {
            println!("  {:?}", file.relative_path);
            print_disc_reference(
                file.reference,
                file.verification,
                "Use a file beside the CCD control file.",
                "Choose an IMG or SUB file.",
            );
        }
    }
}

fn print_disc_mds(review: rabbitden_core::DiscMdsReview) {
    let [major, minor] = review.version;
    println!(
        "MDS version {major}.{minor} file {} (SHA-256 {})",
        review.copy_id, review.sha256
    );
    println!("Declared data file {:?}", review.declared_name);
    for file in review.files {
        if let Some(path) = file.relative_path {
            println!("  {path:?}");
        }
        print_disc_reference(
            file.reference,
            file.verification,
            "Use a relative filename beside the MDS file or in its subfolders.",
            "This review supports MDF data files.",
        );
    }
}

fn print_disc_wbfs(review: rabbitden_core::DiscWbfsReview) {
    use rabbitden_core::DiscWbfsExtent;
    println!(
        "WBFS first file {:?} · {} bytes · copy {} (SHA-256 {})",
        review.relative_path, review.first_file_bytes, review.copy_id, review.sha256
    );
    let scope = if review.continuation_verification_requested {
        "verified"
    } else {
        "indexed"
    };
    println!(
        "The header declares {} bytes. Contiguous {scope} files account for {} bytes.",
        review.declared_bytes, review.contiguous_bytes
    );
    println!(
        "{}",
        match review.extent {
            DiscWbfsExtent::ShorterThanDeclared =>
                "The contiguous files are shorter than the declared length.",
            DiscWbfsExtent::MatchesDeclaredLength =>
                "The contiguous files match the declared length.",
            DiscWbfsExtent::LongerThanDeclared =>
                "The contiguous files are longer than the declared length.",
        }
    );
    for part in review.continuations {
        print!("Continuation {} {:?}", part.number, part.relative_path);
        if let Some(size) = part.size_bytes {
            print!(" · {size} bytes at last scan");
        }
        println!();
        print_disc_reference(
            part.reference,
            part.verification,
            "Use a continuation beside the WBFS first file.",
            "Use a numbered WBFS continuation.",
        );
    }
}

fn print_disc_usb_extreme(review: rabbitden_core::DiscUsbExtremeReview) {
    use rabbitden_core::{DiscUsbExtremeEntryStatus, DiscUsbExtremeMedia};
    println!(
        "USBExtreme configuration {} (SHA-256 {})",
        review.copy_id, review.sha256
    );
    if review.entries.is_empty() {
        println!("No USBExtreme entries.");
    }
    for entry in review.entries {
        if review
            .selected
            .as_ref()
            .is_some_and(|selection| entry.number != selection.entry_number)
        {
            continue;
        }
        let number = entry.number;
        match entry.status {
            DiscUsbExtremeEntryStatus::Disc {
                title,
                startup,
                media,
                part_count,
            } => {
                let media = match media {
                    DiscUsbExtremeMedia::Cd => "CD",
                    DiscUsbExtremeMedia::Dvd => "DVD",
                };
                println!("{number}. {title:?} · {startup} · {media} · {part_count} parts");
            }
            DiscUsbExtremeEntryStatus::InvalidRecord => {
                println!("{number}. Invalid USBExtreme record.")
            }
            DiscUsbExtremeEntryStatus::UnsupportedTitle => {
                println!("{number}. USBExtreme title requires supported ASCII characters.")
            }
            DiscUsbExtremeEntryStatus::UnsupportedPartCount { part_count } => {
                println!(
                    "{number}. The declared {part_count} parts exceed the supported limit of 10."
                );
            }
        }
    }
    if let Some(selection) = review.selected {
        for part in selection.parts {
            println!("Part {:02} {:?}", part.number, part.relative_path);
            print_disc_reference(
                part.reference,
                part.verification,
                "Use part files beside ul.cfg.",
                "Choose a supported USBExtreme part.",
            );
        }
    }
}

fn print_disc_chd(review: rabbitden_core::DiscChdReview) {
    println!(
        "CHD v{} file {} (SHA-256 {})",
        review.header.version, review.copy_id, review.sha256
    );
    println!(
        "{} stored bytes · {} logical bytes · {} bytes per hunk · {} bytes per unit",
        review.stored_bytes,
        review.header.logical_bytes,
        review.header.hunk_bytes,
        review.header.unit_bytes
    );
    if review.header.compression.is_empty() {
        println!("Uncompressed");
    } else {
        println!(
            "Declared compression {}",
            review.header.compression.join(", ")
        );
    }
    println!(
        "Overall SHA-1 {}",
        review.header.sha1.as_deref().unwrap_or("unrecorded")
    );
    println!(
        "Data SHA-1 {}",
        review.header.data_sha1.as_deref().unwrap_or("unrecorded")
    );
    if let Some(parent) = review.header.parent_sha1 {
        println!("Requires parent CHD with SHA-1 {parent}");
    } else {
        println!("The header declares a standalone CHD.");
    }
    println!("This review covers the stored bytes and declared header.");
}

fn print_disc_chd_parent(review: rabbitden_core::DiscChdParentReview) {
    use rabbitden_core::DiscChdParentMatch;
    println!("Selected disc");
    print_disc_chd(review.child);
    println!("Parent candidate");
    print_disc_chd(review.candidate);
    let message = match review.parent_match {
        DiscChdParentMatch::MatchesDeclaredSha1 => {
            "The candidate declares the required overall SHA-1."
        }
        DiscChdParentMatch::DifferentDeclaredSha1 => {
            "The candidate's declared overall SHA-1 differs from the parent requirement."
        }
        DiscChdParentMatch::CandidateSha1Unrecorded => {
            "The candidate has no declared overall SHA-1 to compare."
        }
        DiscChdParentMatch::NoParentRequired => "The selected disc declares no parent requirement.",
    };
    println!("{message}");
}

fn print_disc_reference(
    reference: DiscReference,
    verification: Option<DiscMemberVerification>,
    path_requirement: &str,
    unsupported_format: &str,
) {
    match reference {
        DiscReference::UnusablePath => println!("  {path_requirement}"),
        DiscReference::UnsupportedFormat => println!("  {unsupported_format}"),
        DiscReference::Unindexed => println!("  No copy in the saved inventory."),
        DiscReference::RecordedMissing { copy_id, sha256 } => {
            println!("  Recorded missing (copy {copy_id}, SHA-256 {sha256}).")
        }
        DiscReference::RecordedPresent { copy_id, sha256 } => {
            println!("  Recorded present (copy {copy_id}, SHA-256 {sha256}).")
        }
    }
    if let Some(verification) = verification {
        match verification {
            DiscMemberVerification::Verified => {
                println!("  Current file matches the saved fingerprint.")
            }
            DiscMemberVerification::Changed => {
                println!("  Current file differs from the saved fingerprint.")
            }
            DiscMemberVerification::Unavailable => {
                println!("  Current file could not be verified.")
            }
        }
    }
}

fn print_ra_identity(identity: &RaIdentity) {
    if let Some(saved) = &identity.observation {
        println!(
            "Saved RetroAchievements hash {} from rcheevos {}",
            terminal_label(&saved.ra_hash),
            terminal_label(&saved.engine_version)
        );
    }
    match &identity.state {
        RaIdentityState::Unobserved => println!("This copy has no saved RetroAchievements hash."),
        RaIdentityState::CopyUnavailable => println!("The library copy is unavailable."),
        RaIdentityState::CopyChanged => {
            println!("The scanned bytes changed. Identify this copy again.")
        }
        RaIdentityState::EngineChanged => {
            println!("The hashing engine changed. Identify this copy again.")
        }
        RaIdentityState::ReaderChanged => {
            println!("The file reader or validation rules changed. Identify this copy again.")
        }
        RaIdentityState::UnsupportedSystem => println!("This system's hash is unavailable."),
        RaIdentityState::Unknown => println!("No imported public listing includes this hash."),
        RaIdentityState::MultipleListings => {
            println!("More than one imported RetroAchievements listing includes this hash.")
        }
        RaIdentityState::ListedCompatible { listing } => {
            println!(
                "Listed as compatible with {} (RetroAchievements page {}).",
                terminal_label(&listing.title),
                listing.page_game_id
            );
            println!(
                "Source capture from {} on {}.",
                terminal_label(&listing.source_url),
                terminal_label(&listing.captured_at)
            );
        }
    }
}

fn portable_output(transfer: &PortableLibrary, json: bool) -> rabbitden_core::Result<u8> {
    if json {
        emit_json(transfer)?;
    } else {
        println!(
            "Portable library format {} · {} desktop folders · {} copy anchors",
            transfer.format_version, transfer.root_count, transfer.copy_count
        );
        println!("Review fingerprint: {}", transfer.fingerprint);
        for root in &transfer.roots {
            println!("{} · {} copy anchors", root.id, root.copy_count);
        }
        if let Some(after) = &transfer.next_after {
            println!("Continue with --after {after}");
        }
    }
    Ok(0)
}

fn portable_copies_output(page: &PortableCopyPage, json: bool) -> rabbitden_core::Result<u8> {
    if json {
        emit_json(page)?;
    } else {
        for copy in &page.copies {
            println!("{} · {:?}", copy.id, copy.relative_path);
        }
        if let Some(after) = &page.next_after {
            println!("Continue with --after {after}");
        }
    }
    Ok(0)
}

fn restore_output(plan: &WorkspaceRestorePlan, json: bool) -> rabbitden_core::Result<u8> {
    if json {
        emit_json(plan)?;
    } else {
        backup_output(&plan.backup, false)?;
        if let Some(channel) = plan.destination_channel {
            println!("Destination channel: {}", channel.name());
        }
        println!(
            "Destination: {}",
            rabbitden_core::display_path(&plan.database_path)
        );
        match plan.status {
            WorkspaceRestoreStatus::Ready => println!("Ready to restore this workspace."),
            WorkspaceRestoreStatus::DestinationInUse => {
                println!("The selected directory already contains workspace files.");
            }
            WorkspaceRestoreStatus::ReservedDestination => {
                println!(
                    "Choose a separate directory or explicitly select the destination channel."
                );
            }
            WorkspaceRestoreStatus::DifferentPlatform => {
                println!("This local backup was made on a different operating system.");
            }
            WorkspaceRestoreStatus::Restored => println!("Restored this workspace."),
        }
        if let Some(comparison) = &plan.inventory_comparison {
            print_inventory_comparison(comparison);
        } else if plan.status == WorkspaceRestoreStatus::DestinationInUse {
            println!("Inventory comparison is unavailable for this destination.");
        }
        if let Some(fingerprint) = &plan.fingerprint {
            println!("Restore fingerprint: {fingerprint}");
        }
        if matches!(
            plan.status,
            WorkspaceRestoreStatus::Ready | WorkspaceRestoreStatus::Restored
        ) {
            println!(
                "Saved paths are from the last scan. Rescan or rebind folders to confirm current access."
            );
        }
    }
    Ok(0)
}

fn replacement_review_output(
    review: &WorkspaceReplacementReview,
    fingerprint_label: &str,
    json: bool,
) -> rabbitden_core::Result<u8> {
    if json {
        emit_json(review)?;
    } else {
        backup_output(&review.incoming, false)?;
        println!(
            "Destination: {}",
            rabbitden_core::display_path(&review.database_path)
        );
        println!(
            "Preserved backup: {}",
            rabbitden_core::display_path(&review.preserved.path)
        );
        print_inventory_comparison(&review.inventory_comparison);
        print_difference_counts("Pending copy identities", &review.pending_copy_comparison);
        println!("{fingerprint_label}: {}", review.fingerprint);
    }
    Ok(0)
}

fn replacement_receipt_output(
    receipt: &WorkspaceReplacementReceipt,
    action: &str,
    json: bool,
) -> rabbitden_core::Result<u8> {
    if json {
        emit_json(receipt)?;
    } else {
        println!(
            "{action}: {}",
            rabbitden_core::display_path(&receipt.database_path)
        );
        println!(
            "Preserved backup: {}",
            rabbitden_core::display_path(&receipt.preserved_backup)
        );
    }
    Ok(0)
}

fn print_inventory_comparison(comparison: &WorkspaceInventoryComparison) {
    print_difference_counts("Save snapshots", &comparison.save_snapshots);
    for (label, counts) in [
        ("Practice plans", &comparison.practice_plans),
        ("Practice attempts", &comparison.practice_attempts),
    ] {
        if counts.only_in_backup > 0 || counts.only_in_destination > 0 || counts.changed > 0 {
            print_difference_counts(label, counts);
        }
    }
    println!("Inventory differences");
    for (label, counts) in [("Folders", &comparison.roots), ("Files", &comparison.files)] {
        print_difference_counts(label, counts);
    }
}

fn print_difference_counts(label: &str, counts: &InventoryDifferenceCounts) {
    println!(
        "{label} · {} only in backup · {} only in destination · {} changed",
        counts.only_in_backup, counts.only_in_destination, counts.changed
    );
}

fn backup_output(backup: &WorkspaceBackup, json: bool) -> rabbitden_core::Result<u8> {
    if json {
        emit_json(backup)?;
    } else {
        let origin = backup
            .source_channel
            .map_or("explicit workspace", Channel::name);
        println!(
            "Workspace backup: {}",
            rabbitden_core::display_path(&backup.path)
        );
        println!(
            "Created {} · origin {origin} on {}",
            backup.created_at, backup.source_platform
        );
        println!(
            "Backup format {} · workspace schema {}",
            backup.format_version, backup.schema_version
        );
        println!(
            "{} files across {} roots · {} scan attempts",
            backup.files, backup.roots, backup.scan_attempts
        );
    }
    Ok(0)
}

fn print_entry(entry: &LibraryEntry) {
    let availability = match entry.availability {
        Availability::Present => "present",
        Availability::Missing => "missing",
    };
    println!(
        "{availability}\t{} bytes\t{}\tRA: not checked",
        entry.size_bytes,
        rabbitden_core::display_path(&entry.path)
    );
}

fn print_job(job: &ScanJob) {
    let cancellation = if job.cancel_requested && job.state == rabbitden_core::ScanJobState::Running
    {
        " (cancellation requested)"
    } else {
        ""
    };
    println!(
        "{}\t{:?}{cancellation}\t{} files examined\t{}",
        job.id,
        job.state,
        job.files_examined,
        rabbitden_core::display_path(&job.root_path)
    );
    if let Some(code) = job.error_code {
        println!("  {code}");
    }
}

fn scan_output(report: ScanReport, json: bool) -> rabbitden_core::Result<u8> {
    if json {
        emit_json(&report)?;
    } else {
        println!("{}", rabbitden_core::display_path(&report.root_path));
        println!(
            "{} files fingerprinted · {} added · {} changed · {} unchanged",
            report.files_scanned, report.files_added, report.files_updated, report.files_unchanged
        );
        println!(
            "{} newly missing · {} symlinks skipped · {} scan issues",
            report.files_missing, report.symlinks_skipped, report.issue_count
        );
        println!("RetroAchievements compatibility: not checked.");
        if report.issue_count != 0 {
            eprintln!(
                "Read saved diagnostics with: raden scan-issues {}",
                report.job_id
            );
        }
        if !report.complete {
            eprintln!("Partial scan: unseen entries were not marked missing.");
        }
    }
    Ok(if report.complete { 0 } else { 3 })
}

fn reconciliation_output(report: ReconciliationReport, json: bool) -> rabbitden_core::Result<u8> {
    if json {
        emit_json(&report)?;
    } else {
        println!(
            "{} folders checked · {} partially checked · {} failed",
            report.completed_roots, report.partial_roots, report.failed_roots
        );
        match &report.first_problem {
            Some(ReconciliationProblem::Partial {
                root_id,
                job_id,
                issue_count,
            }) => {
                eprintln!(
                    "Folder {root_id} has {issue_count} scan issues. Read them with raden scan-issues {job_id}"
                );
            }
            Some(ReconciliationProblem::Failed {
                root_id,
                code,
                message,
            }) => {
                eprintln!("Folder {root_id} · {code} · {message}");
            }
            None => {}
        }
    }
    Ok(if report.first_problem.is_none() { 0 } else { 3 })
}

fn write_json(value: &impl Serialize, line: bool) -> io::Result<()> {
    let stdout = io::stdout();
    let mut out = stdout.lock();
    if line {
        serde_json::to_writer(&mut out, value)?;
    } else {
        serde_json::to_writer_pretty(&mut out, value)?;
    }
    writeln!(out)
}

fn emit_json(value: &impl Serialize) -> rabbitden_core::Result<()> {
    write_json(value, false).map_err(|source| rabbitden_core::Error::Io {
        path: PathBuf::from("stdout"),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ips_source_digest_cannot_be_used_with_a_bps_route() {
        let base = [
            "raden",
            "prepare-ra-copy",
            "copy",
            "--system-id",
            "7",
            "--page-game-id",
            "6070",
            "--output",
            "new.nes",
            "--ips-source-sha256",
            "abc",
        ];
        for bps in [&["--bps-patch", "local.bps"][..], &["--catalog-patch"][..]] {
            let error = Arguments::try_parse_from(base.into_iter().chain(bps.iter().copied()))
                .err()
                .expect("IPS digest must conflict with the BPS route");
            assert_eq!(error.kind(), ErrorKind::ArgumentConflict);
        }
    }
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn ips_probe_requires_the_source_digest_before_dispatch() {
        let base = [
            "raden",
            "probe-retroarch",
            "copy",
            "--page-game-id",
            "6070",
            "--executable",
            "retroarch",
            "--core",
            "fceumm",
            "--ips-patch",
            "local.ips",
        ];
        let error = Arguments::try_parse_from(base)
            .err()
            .expect("IPS requires an expected source digest");
        assert_eq!(error.kind(), ErrorKind::MissingRequiredArgument);
        let command =
            Arguments::try_parse_from(base.into_iter().chain(["--ips-source-sha256", "abc"]))
                .unwrap()
                .command;
        let Command::ProbeRetroarch { patch, .. } = command else {
            panic!("Expected a RetroArch probe");
        };
        assert_eq!(
            patch.ips_patch.as_deref(),
            Some(std::path::Path::new("local.ips"))
        );
        assert_eq!(patch.ips_source_sha256.as_deref(), Some("abc"));
    }
}

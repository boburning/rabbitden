//! ADR 0007 tracked-session observations, reported in a session receipt on
//! every platform. RetroArch's log reader is in `retroarch::tracked`.

use serde::Serialize;

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackedSignInState {
    /// No sign-in line appeared.
    NotAttempted,
    /// RetroArch started the token sign-in and logged no result.
    Started,
    Succeeded,
    /// The server rejected the stored pair with the recorded wording.
    Rejected,
    /// Sign-in failed for a reason that is not established.
    Failed,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum TrackedGameState {
    Unknown,
    Identified { game_id: u32, ra_hash: String },
    NotRecognized,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackedGameLoad {
    pub game_id: u32,
    pub hardcore: bool,
    pub spectating: bool,
}

/// What a tracked session's log reported. Log lines carry no source time.
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackedObservation {
    /// Whether the host line named the official HTTPS host. `None` means no
    /// host line appeared.
    pub official_https_host: Option<bool>,
    pub sign_in: TrackedSignInState,
    /// Whether the signed-in display name equals the stored name. `None`
    /// means no successful sign-in was logged.
    pub display_name_matches: Option<bool>,
    pub game: TrackedGameState,
    /// Whether the identified hash and game, and the loaded game if one was
    /// logged, match the prepared copy. An unrecognized file is `Some(false)`;
    /// `None` means the log neither identified nor rejected a game.
    pub game_matches_copy: Option<bool>,
    pub loaded: Option<TrackedGameLoad>,
    /// A later line enabled spectator mode, so no unlocks are submitted.
    pub spectator_mode_enabled: bool,
    /// The log was cut off, so late observations may be missing.
    pub log_truncated: bool,
    /// RAbbitDen deleted the token-bearing configuration once sign-in started.
    pub configuration_deleted_early: bool,
    /// When RAbbitDen read the log. Log lines carry no source time.
    pub received_at: String,
    /// The complete log shows a signed-in Casual session for the stored
    /// account, playing the prepared copy, that can submit unlocks.
    pub tracked: bool,
    /// The stored pair must be deleted and set up again.
    pub set_up_again: bool,
}

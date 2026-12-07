//! ADR 0007 tracked Casual sessions: session settings and the observations
//! read from RetroArch's `rc_client` log lines.
//!
//! The observations keep no username, display name or token. A display name
//! is only compared with the stored name.

use crate::{Error, Result};
use serde::Serialize;
use zeroize::Zeroizing;

/// RetroArch logs this once `rc_client` has started the token sign-in. The
/// session configuration has been read by then, so it can be deleted.
const SIGN_IN_STARTED: &[u8] = b"[RCHEEVOS] Attempting to log in ";

/// Finds the sign-in line in a log that grows between reads, scanning only
/// the new bytes and the end of the previous read.
#[derive(Default)]
pub(super) struct SignInWatch {
    scanned: usize,
}

impl SignInWatch {
    pub(super) fn started(&mut self, log: &[u8]) -> bool {
        let start = self.scanned.saturating_sub(SIGN_IN_STARTED.len() - 1);
        self.scanned = log.len();
        log.get(start..).is_some_and(|tail| {
            tail.windows(SIGN_IN_STARTED.len())
                .any(|window| window == SIGN_IN_STARTED)
        })
    }
}

const PREFIX: &str = "[INFO] [RCHEEVOS] ";
const OFFICIAL_HOST: &str = "https://retroachievements.org";
/// The rejection wording recorded for the qualified build (ADR 0007, point 6).
const REJECTED_TOKEN: &str = "Invalid user/token combination.";

/// Settings that replace `cheevos_enable = "false"` in a tracked session.
const TRACKED_SETTINGS: &str = r#"
cheevos_enable = "true"
cheevos_hardcore_mode_enable = "false"
cheevos_test_unofficial = "false"
cheevos_start_active = "false"
cheevos_badges_enable = "false"
cheevos_auto_screenshot = "false"
log_to_file = "false"
network_cmd_enable = "false"
stdin_cmd_enable = "false"
cheevos_custom_host = ""
cheevos_password = ""
frontend_log_level = "1"
"#;

/// What a tracked session expects to observe, for comparison with its log.
pub(super) struct TrackedExpectation<'a> {
    /// The stored name the sign-in must report.
    pub(super) user: &'a str,
    /// The prepared copy's RetroAchievements hash and game page.
    pub(super) ra_hash: &'a str,
    pub(super) page_game_id: u32,
    /// Whether RAbbitDen deleted the configuration once sign-in started.
    pub(super) configuration_deleted_early: bool,
    /// When RAbbitDen read the log. Log lines carry no source time.
    pub(super) received_at: String,
}

/// The stored sign-in written only into a tracked session's private configuration.
#[derive(Clone, Copy)]
pub struct TrackedSignIn<'a> {
    pub user: &'a str,
    pub token: &'a str,
}

/// Build the tracked settings, including the stored user and token.
pub(super) fn tracked_settings(sign_in: &TrackedSignIn<'_>) -> Result<Zeroizing<String>> {
    // Both values are written inside quotes. Accept only the characters the
    // setup stored, so neither can end the value or add another setting.
    let valid_user = (2..=20).contains(&sign_in.user.len())
        && sign_in
            .user
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric());
    let valid_token = (1..=64).contains(&sign_in.token.len())
        && sign_in
            .token
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric());
    if !valid_user || !valid_token {
        return Err(Error::InvalidCredentialInput(
            "Set up tracked RetroArch play again with raden ra-credentials set-up-tracked",
        ));
    }
    let mut settings = Zeroizing::new(String::with_capacity(TRACKED_SETTINGS.len() + 128));
    settings.push_str(TRACKED_SETTINGS);
    for (key, value) in [
        ("cheevos_username", sign_in.user),
        ("cheevos_token", sign_in.token),
    ] {
        settings.push_str(key);
        settings.push_str(" = \"");
        settings.push_str(value);
        settings.push_str("\"\n");
    }
    Ok(settings)
}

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

impl TrackedObservation {
    fn is_tracked(&self) -> bool {
        !self.log_truncated
            && self.game_matches_copy == Some(true)
            && self.sign_in == TrackedSignInState::Succeeded
            && self.display_name_matches == Some(true)
            && self.official_https_host == Some(true)
            && self
                .loaded
                .is_some_and(|load| !load.hardcore && !load.spectating)
            && !self.spectator_mode_enabled
    }

    /// Whether the stored pair must be deleted and set up again: the server
    /// rejected it, or the token may have been sent without the official
    /// HTTPS host. Deleting locally does not revoke a token already sent.
    fn drops_stored_pair(&self) -> bool {
        self.sign_in == TrackedSignInState::Rejected
            || (self.sign_in != TrackedSignInState::NotAttempted
                && self.official_https_host != Some(true))
    }
}

pub(super) fn observe_tracking(
    log: &str,
    log_truncated: bool,
    expected: TrackedExpectation<'_>,
) -> TrackedObservation {
    let mut observation = TrackedObservation {
        official_https_host: None,
        sign_in: TrackedSignInState::NotAttempted,
        display_name_matches: None,
        game: TrackedGameState::Unknown,
        game_matches_copy: None,
        loaded: None,
        spectator_mode_enabled: false,
        log_truncated,
        configuration_deleted_early: expected.configuration_deleted_early,
        received_at: expected.received_at,
        tracked: false,
        set_up_again: false,
    };
    let stored_user = expected.user;
    for line in log.lines() {
        let Some(message) = line.strip_prefix(PREFIX) else {
            continue;
        };
        if let Some(host) = message.strip_prefix("Using host: ") {
            // Once any host line names another host, the token may have
            // gone there, so a later official line does not clear it.
            observation.official_https_host =
                Some(host == OFFICIAL_HOST && observation.official_https_host != Some(false));
        } else if message.starts_with("Attempting to log in ") && message.ends_with(" (with token)")
        {
            observation.sign_in = TrackedSignInState::Started;
        } else if let Some(name) = message.strip_suffix(" logged in successfully") {
            observation.sign_in = TrackedSignInState::Succeeded;
            observation.display_name_matches = Some(name == stored_user);
        } else if let Some(reason) = message.strip_prefix("Login failed: ") {
            observation.sign_in = if reason == REJECTED_TOKEN {
                TrackedSignInState::Rejected
            } else {
                TrackedSignInState::Failed
            };
        } else if let Some(identified) = message.strip_prefix("Identified game: ") {
            if let Some(game) = identified_game(identified) {
                observation.game = game;
            }
        } else if message == "Game not recognized, pausing hardcore" {
            observation.game = TrackedGameState::NotRecognized;
        } else if let Some(load) = message.strip_prefix("Game ") {
            if let Some(load) = game_load(load) {
                observation.loaded = Some(load);
            }
        } else if message == "Spectator mode enabled" {
            observation.spectator_mode_enabled = true;
        }
    }
    observation.game_matches_copy = match &observation.game {
        TrackedGameState::Identified { game_id, ra_hash } => Some(
            *game_id == expected.page_game_id
                && ra_hash.eq_ignore_ascii_case(expected.ra_hash)
                && observation
                    .loaded
                    .is_none_or(|load| load.game_id == *game_id),
        ),
        TrackedGameState::NotRecognized => Some(false),
        TrackedGameState::Unknown => None,
    };
    observation.tracked = observation.is_tracked();
    observation.set_up_again = observation.drops_stored_pair();
    observation
}

/// `<id> "<title>" (<hash>)` or `<id> (<hash>)`.
fn identified_game(text: &str) -> Option<TrackedGameState> {
    let (id, rest) = text.split_once(' ')?;
    let game_id = id.parse::<u32>().ok().filter(|id| *id > 0)?;
    let hash = rest.strip_suffix(')')?.rsplit_once('(')?.1;
    (hash.len() == 32 && hash.bytes().all(|byte| byte.is_ascii_hexdigit())).then(|| {
        TrackedGameState::Identified {
            game_id,
            ra_hash: hash.to_ascii_lowercase(),
        }
    })
}

/// `<id> loaded, hardcore enabled|disabled[, spectating]`.
fn game_load(text: &str) -> Option<TrackedGameLoad> {
    let (id, rest) = text.split_once(" loaded, hardcore ")?;
    let game_id = id.parse::<u32>().ok().filter(|id| *id > 0)?;
    let (mode, spectating) = match rest.strip_suffix(", spectating") {
        Some(mode) => (mode, true),
        None => (rest, false),
    };
    let hardcore = match mode {
        "enabled" => true,
        "disabled" => false,
        _ => return None,
    };
    Some(TrackedGameLoad {
        game_id,
        hardcore,
        spectating,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lines from the 2026-12-07 spike's redacted Casual session, with a
    /// synthetic name in place of the redacted one.
    const RECOGNIZED: &str = concat!(
        "[INFO] RetroArch 1.22.2 (Git 69a4f0e)\n",
        "[INFO] [RCHEEVOS] Using host: https://retroachievements.org\n",
        "[INFO] [RCHEEVOS] Load started, hardcore not active\n",
        "[INFO] [RCHEEVOS] Attempting to log in PlayerOne (with token)\n",
        "[INFO] [RCHEEVOS] Generated hash 7936b12937a175abb39e199c9feed508\n",
        "[INFO] [RCHEEVOS] PlayerOne logged in successfully\n",
        "[INFO] [RCHEEVOS] Identified game: 30164 \"~Homebrew~ ~Demo~ Senshijidaino Kyoryu: DINOPREHIS!\" (7936b12937a175abb39e199c9feed508)\n",
        "[INFO] [RCHEEVOS] Game 30164 loaded, hardcore disabled\n",
        "[INFO] [RCHEEVOS] Unloading game 30164\n",
    );

    fn observe(log: &str, user: &str) -> TrackedObservation {
        observe_tracking(
            log,
            false,
            TrackedExpectation {
                user,
                ra_hash: "7936b12937a175abb39e199c9feed508",
                page_game_id: 30164,
                configuration_deleted_early: true,
                received_at: "2026-12-07T00:00:00Z".into(),
            },
        )
    }

    #[test]
    fn a_recognized_casual_session_is_tracked() {
        let observation = observe(RECOGNIZED, "PlayerOne");
        assert_eq!(
            observation,
            TrackedObservation {
                official_https_host: Some(true),
                sign_in: TrackedSignInState::Succeeded,
                display_name_matches: Some(true),
                game: TrackedGameState::Identified {
                    game_id: 30164,
                    ra_hash: "7936b12937a175abb39e199c9feed508".into(),
                },
                game_matches_copy: Some(true),
                loaded: Some(TrackedGameLoad {
                    game_id: 30164,
                    hardcore: false,
                    spectating: false,
                }),
                spectator_mode_enabled: false,
                log_truncated: false,
                configuration_deleted_early: true,
                received_at: "2026-12-07T00:00:00Z".into(),
                tracked: true,
                set_up_again: false,
            }
        );
        assert!(
            !serde_json::to_string(&observation)
                .unwrap()
                .contains("PlayerOne")
        );
    }

    #[test]
    fn another_game_or_a_cut_off_log_is_not_tracked() {
        let other_game = RECOGNIZED.replace("30164", "30165");
        let observation = observe(&other_game, "PlayerOne");
        assert_eq!(observation.game_matches_copy, Some(false));
        assert!(!observation.tracked);

        let other_hash = RECOGNIZED.replace(
            "(7936b12937a175abb39e199c9feed508)",
            "(0000000000000000000000000000000a)",
        );
        assert!(!observe(&other_hash, "PlayerOne").tracked);

        let without_load = RECOGNIZED.replace(
            "[INFO] [RCHEEVOS] Game 30164 loaded, hardcore disabled\n",
            "",
        );
        let observation = observe(&without_load, "PlayerOne");
        assert_eq!(observation.game_matches_copy, Some(true));
        assert!(!observation.tracked);

        let truncated = observe_tracking(
            RECOGNIZED,
            true,
            TrackedExpectation {
                user: "PlayerOne",
                ra_hash: "7936b12937a175abb39e199c9feed508",
                page_game_id: 30164,
                configuration_deleted_early: true,
                received_at: "2026-12-07T00:00:00Z".into(),
            },
        );
        assert!(!truncated.tracked);
    }

    #[test]
    fn a_later_official_host_line_does_not_clear_another_host() {
        let log = RECOGNIZED.replace(
            "[INFO] [RCHEEVOS] Using host: https://retroachievements.org\n",
            "[INFO] [RCHEEVOS] Using host: http://example.invalid\n[INFO] [RCHEEVOS] Using host: https://retroachievements.org\n",
        );
        let observation = observe(&log, "PlayerOne");
        assert_eq!(observation.official_https_host, Some(false));
        assert!(observation.set_up_again);
    }

    #[test]
    fn another_display_name_is_not_tracked() {
        let observation = observe(RECOGNIZED, "SomeoneElse");
        assert_eq!(observation.display_name_matches, Some(false));
        assert!(!observation.tracked);
    }

    #[test]
    fn spectating_and_hardcore_are_not_tracked_casual_play() {
        for (line, spectator) in [
            ("Game 30164 loaded, hardcore disabled, spectating", false),
            ("Game 30164 loaded, hardcore enabled", false),
            ("Game 30164 loaded, hardcore disabled", true),
        ] {
            let mut log = RECOGNIZED.replace("Game 30164 loaded, hardcore disabled", line);
            if spectator {
                log.push_str("[INFO] [RCHEEVOS] Spectator mode enabled\n");
            }
            assert!(!observe(&log, "PlayerOne").tracked, "{line}");
        }
    }

    #[test]
    fn only_the_recorded_wording_rejects_the_stored_pair() {
        let rejected = concat!(
            "[INFO] [RCHEEVOS] Using host: https://retroachievements.org\n",
            "[INFO] [RCHEEVOS] Attempting to log in PlayerOne (with token)\n",
            "[INFO] [RCHEEVOS] Login failed: Invalid user/token combination.\n",
            "[INFO] [RCHEEVOS] RetroAchievements login failed: Invalid user/token combination.\n",
            "[INFO] [RCHEEVOS] Load failed (-28): Login required\n",
        );
        let observation = observe(rejected, "PlayerOne");
        assert_eq!(observation.sign_in, TrackedSignInState::Rejected);
        assert!(observation.set_up_again);

        // A transport failure is not a rejection and keeps the pair.
        let no_response = rejected.replace("Invalid user/token combination.", "No response");
        let observation = observe(&no_response, "PlayerOne");
        assert_eq!(observation.sign_in, TrackedSignInState::Failed);
        assert!(!observation.set_up_again);
    }

    #[test]
    fn a_sign_in_without_the_official_https_host_drops_the_pair() {
        for host in ["http://retroachievements.org", "https://127.0.0.1:9"] {
            let log = RECOGNIZED.replace("https://retroachievements.org", host);
            let observation = observe(&log, "PlayerOne");
            assert!(observation.set_up_again, "{host}");
            assert!(!observation.tracked);
        }
        let missing = RECOGNIZED
            .lines()
            .filter(|line| !line.contains("Using host"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(observe(&missing, "PlayerOne").set_up_again);
    }

    #[test]
    fn an_unrecognized_file_is_reported() {
        let log = concat!(
            "[INFO] [RCHEEVOS] Using host: https://retroachievements.org\n",
            "[INFO] [RCHEEVOS] PlayerOne logged in successfully\n",
            "[INFO] [RCHEEVOS] Load failed (-29): Unknown game\n",
            "[INFO] [RCHEEVOS] Game not recognized, pausing hardcore\n",
        );
        let observation = observe(log, "PlayerOne");
        assert_eq!(observation.game, TrackedGameState::NotRecognized);
        assert_eq!(observation.loaded, None);
        assert!(!observation.tracked);
    }

    #[test]
    fn the_sign_in_line_is_found_across_reads() {
        let line = b"[INFO] [RCHEEVOS] Attempting to log in PlayerOne (with token)\n";
        let mut log = b"[INFO] [RCHEEVOS] Using host: https://retroachievements.org\n".to_vec();
        let mut watch = SignInWatch::default();
        assert!(!watch.started(&log));
        // Split the marker between two reads.
        log.extend_from_slice(&line[..20]);
        assert!(!watch.started(&log));
        log.extend_from_slice(&line[20..]);
        assert!(watch.started(&log));
    }

    #[test]
    fn the_tracked_configuration_enables_tracking_once() {
        use super::super::{RetroArchSession, session_config};
        let sign_in = TrackedSignIn {
            user: "PlayerOne",
            token: "FixtureToken0001",
        };
        let tracked = session_config(RetroArchSession::TrackedCasual, &[], Some(&sign_in)).unwrap();
        assert_eq!(tracked.matches("cheevos_enable").count(), 1);
        for line in [
            "cheevos_enable = \"true\"\n",
            "cheevos_hardcore_mode_enable = \"false\"\n",
            "config_save_on_exit = \"false\"\n",
            "cheevos_custom_host = \"\"\n",
            "frontend_log_level = \"1\"\n",
            "log_to_file = \"false\"\n",
            "network_cmd_enable = \"false\"\n",
            "stdin_cmd_enable = \"false\"\n",
            "cheevos_username = \"PlayerOne\"\n",
            "cheevos_token = \"FixtureToken0001\"\n",
        ] {
            assert!(tracked.contains(line), "{line}");
        }
        // Before the build is verified, the same session keeps tracking off.
        let pending = session_config(RetroArchSession::TrackedCasual, &[], None).unwrap();
        assert!(pending.contains("cheevos_enable = \"false\"\n"));
        assert!(!pending.contains("cheevos_token"));
    }

    #[test]
    fn settings_quote_only_validated_values() {
        let settings = tracked_settings(&TrackedSignIn {
            user: "PlayerOne",
            token: "FixtureToken0001",
        })
        .unwrap();
        assert!(settings.contains("cheevos_enable = \"true\"\n"));
        assert!(settings.contains("cheevos_hardcore_mode_enable = \"false\"\n"));
        assert!(
            settings.ends_with(
                "cheevos_username = \"PlayerOne\"\ncheevos_token = \"FixtureToken0001\"\n"
            )
        );
        for (user, token) in [
            ("Player\"One", "FixtureToken0001"),
            ("PlayerOne", "token\ncheevos_custom_host = \"http://x\""),
            ("", "FixtureToken0001"),
        ] {
            assert!(tracked_settings(&TrackedSignIn { user, token }).is_err());
        }
    }
}

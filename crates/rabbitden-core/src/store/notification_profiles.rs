use super::ra_public_set_routes::route_database_path;
use crate::{Error, LibraryLocation, Result, schema};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use sqlx::{Sqlite, SqliteConnection, Transaction};
use std::num::NonZeroU32;

const MAX_DEVICE_LABEL_CHARS: usize = 64;
const EVERY_GAME: i64 = 0;
const EVERY_DEVICE: &str = "";

/// Used when no saved scope sets a choice: the Achievement hunt content choices,
/// shown at the bottom right in medium size.
struct DefaultChoices {
    placement: NotificationPlacement,
    size: NotificationSize,
    badge: bool,
    text: NotificationText,
    sound: bool,
    challenge_indicators: bool,
    measured_progress: bool,
    leaderboard_notices: bool,
}

const DEFAULTS: DefaultChoices = DefaultChoices {
    placement: NotificationPlacement::BottomRight,
    size: NotificationSize::Medium,
    badge: true,
    text: NotificationText::TitleAndDescription,
    sound: true,
    challenge_indicators: true,
    measured_progress: true,
    leaderboard_notices: false,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum NotificationPlacement {
    TopLeft,
    TopCenter,
    TopRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum NotificationSize {
    Small,
    Medium,
    Large,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum NotificationText {
    TitleAndDescription,
    TitleOnly,
    Hidden,
}

/// A starting point that fills the content choices when a profile is saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum NotificationPreset {
    QuietStory,
    AchievementHunt,
    LeaderboardSession,
}

/// The scope a profile applies to. Broader scopes are inherited by narrower ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum NotificationScopeKind {
    Everywhere,
    Device,
    Game,
    GameOnDevice,
}

/// Where an effective choice came from. `Default` means no saved profile sets it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum NotificationChoiceSource {
    Default,
    Everywhere,
    Device,
    Game,
    GameOnDevice,
}

impl From<NotificationScopeKind> for NotificationChoiceSource {
    fn from(kind: NotificationScopeKind) -> Self {
        match kind {
            NotificationScopeKind::Everywhere => Self::Everywhere,
            NotificationScopeKind::Device => Self::Device,
            NotificationScopeKind::Game => Self::Game,
            NotificationScopeKind::GameOnDevice => Self::GameOnDevice,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct NotificationScope {
    kind: NotificationScopeKind,
    game_id: Option<NonZeroU32>,
    device: Option<String>,
}

impl NotificationScope {
    /// Validate a scope. Omit both values for the Everywhere profile.
    pub fn new(game_id: Option<NonZeroU32>, device: Option<&str>) -> Result<Self> {
        let device = device.map(normalize_device_label).transpose()?;
        let kind = match (game_id, &device) {
            (None, None) => NotificationScopeKind::Everywhere,
            (None, Some(_)) => NotificationScopeKind::Device,
            (Some(_), None) => NotificationScopeKind::Game,
            (Some(_), Some(_)) => NotificationScopeKind::GameOnDevice,
        };
        Ok(Self {
            kind,
            game_id,
            device,
        })
    }

    pub fn kind(&self) -> NotificationScopeKind {
        self.kind
    }

    pub fn game_id(&self) -> Option<NonZeroU32> {
        self.game_id
    }

    /// The validated device name, without surrounding whitespace.
    pub fn device(&self) -> Option<&str> {
        self.device.as_deref()
    }

    fn stored_game(&self) -> i64 {
        self.game_id.map_or(EVERY_GAME, |id| i64::from(id.get()))
    }

    fn stored_device(&self) -> &str {
        self.device.as_deref().unwrap_or(EVERY_DEVICE)
    }

    fn from_stored(game_id: i64, device: String) -> Result<Self> {
        let game_id = if game_id == EVERY_GAME {
            None
        } else {
            Some(
                u32::try_from(game_id)
                    .ok()
                    .and_then(NonZeroU32::new)
                    .ok_or_else(|| invalid_stored("game ID"))?,
            )
        };
        let stored = (!device.is_empty()).then_some(device.as_str());
        Self::new(game_id, stored)
            .ok()
            .filter(|scope| scope.stored_device() == device)
            .ok_or_else(|| invalid_stored("device label"))
    }
}

/// Saved display choices. `None` inherits from a broader scope.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct NotificationChoices {
    pub placement: Option<NotificationPlacement>,
    pub size: Option<NotificationSize>,
    pub badge: Option<bool>,
    pub text: Option<NotificationText>,
    pub sound: Option<bool>,
    pub challenge_indicators: Option<bool>,
    pub measured_progress: Option<bool>,
    pub leaderboard_notices: Option<bool>,
}

impl NotificationChoices {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    fn apply_preset(&mut self, preset: NotificationPreset) {
        let (text, sound, challenge, measured, leaderboard) = match preset {
            NotificationPreset::QuietStory => {
                (NotificationText::TitleOnly, false, false, false, false)
            }
            NotificationPreset::AchievementHunt => (
                NotificationText::TitleAndDescription,
                true,
                true,
                true,
                false,
            ),
            NotificationPreset::LeaderboardSession => {
                (NotificationText::TitleOnly, true, true, false, true)
            }
        };
        self.badge = Some(true);
        self.text = Some(text);
        self.sound = Some(sound);
        self.challenge_indicators = Some(challenge);
        self.measured_progress = Some(measured);
        self.leaderboard_notices = Some(leaderboard);
    }
}

/// A preset and the content choices it fills.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct NotificationPresetChoices {
    pub preset: NotificationPreset,
    pub choices: NotificationChoices,
}

/// The presets offered to players, in display order.
pub fn notification_presets() -> Vec<NotificationPresetChoices> {
    [
        NotificationPreset::QuietStory,
        NotificationPreset::AchievementHunt,
        NotificationPreset::LeaderboardSession,
    ]
    .into_iter()
    .map(|preset| {
        let mut choices = NotificationChoices::default();
        choices.apply_preset(preset);
        NotificationPresetChoices { preset, choices }
    })
    .collect()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct NotificationProfile {
    pub scope: NotificationScope,
    pub choices: NotificationChoices,
    pub updated_at: String,
}

/// One requested change to a saved choice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NotificationChoiceChange<T> {
    #[default]
    Keep,
    Set(T),
    Inherit,
}

impl<T> NotificationChoiceChange<T> {
    fn apply(self, choice: &mut Option<T>) {
        match self {
            Self::Keep => (),
            Self::Set(value) => *choice = Some(value),
            Self::Inherit => *choice = None,
        }
    }

    fn is_keep(&self) -> bool {
        matches!(self, Self::Keep)
    }
}

/// A preset is applied first; explicit choice changes then replace its values.
#[derive(Clone, Debug, Default)]
pub struct NotificationProfileChange {
    pub preset: Option<NotificationPreset>,
    pub placement: NotificationChoiceChange<NotificationPlacement>,
    pub size: NotificationChoiceChange<NotificationSize>,
    pub badge: NotificationChoiceChange<bool>,
    pub text: NotificationChoiceChange<NotificationText>,
    pub sound: NotificationChoiceChange<bool>,
    pub challenge_indicators: NotificationChoiceChange<bool>,
    pub measured_progress: NotificationChoiceChange<bool>,
    pub leaderboard_notices: NotificationChoiceChange<bool>,
}

impl NotificationProfileChange {
    fn is_empty(&self) -> bool {
        self.preset.is_none()
            && self.placement.is_keep()
            && self.size.is_keep()
            && self.badge.is_keep()
            && self.text.is_keep()
            && self.sound.is_keep()
            && self.challenge_indicators.is_keep()
            && self.measured_progress.is_keep()
            && self.leaderboard_notices.is_keep()
    }

    fn apply(self, choices: &mut NotificationChoices) {
        if let Some(preset) = self.preset {
            choices.apply_preset(preset);
        }
        self.placement.apply(&mut choices.placement);
        self.size.apply(&mut choices.size);
        self.badge.apply(&mut choices.badge);
        self.text.apply(&mut choices.text);
        self.sound.apply(&mut choices.sound);
        self.challenge_indicators
            .apply(&mut choices.challenge_indicators);
        self.measured_progress.apply(&mut choices.measured_progress);
        self.leaderboard_notices
            .apply(&mut choices.leaderboard_notices);
    }
}

/// The saved result. A profile whose choices all inherit is removed.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct NotificationProfileSave {
    pub scope: NotificationScope,
    pub profile: Option<NotificationProfile>,
    pub removed: bool,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct NotificationProfilePage {
    pub profiles: Vec<NotificationProfile>,
    pub next_after: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct EffectiveNotificationChoice<T> {
    pub value: T,
    pub source: NotificationChoiceSource,
}

/// Resolved display choices for a game and device, with the scope that supplied each one.
/// These are local preferences. Nothing here configures an emulator or RetroAchievements.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct EffectiveNotificationProfile {
    pub scope: NotificationScope,
    /// Saved scopes that match the request, narrowest first. Each choice names its own source.
    pub matching_scopes: Vec<NotificationScope>,
    pub placement: EffectiveNotificationChoice<NotificationPlacement>,
    pub size: EffectiveNotificationChoice<NotificationSize>,
    pub badge: EffectiveNotificationChoice<bool>,
    pub text: EffectiveNotificationChoice<NotificationText>,
    pub sound: EffectiveNotificationChoice<bool>,
    pub challenge_indicators: EffectiveNotificationChoice<bool>,
    pub measured_progress: EffectiveNotificationChoice<bool>,
    pub leaderboard_notices: EffectiveNotificationChoice<bool>,
    pub applied_to_emulator: bool,
}

/// The exact profile for one scope and the effective choices there, read together.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct NotificationProfileView {
    pub profile: Option<NotificationProfile>,
    pub effective: EffectiveNotificationProfile,
}

struct StoredProfile {
    game_id: i64,
    device_label: String,
    placement: Option<String>,
    size: Option<String>,
    badge: Option<i64>,
    text: Option<String>,
    sound: Option<i64>,
    challenge_indicators: Option<i64>,
    measured_progress: Option<i64>,
    leaderboard_notices: Option<i64>,
    updated_at: String,
}

impl StoredProfile {
    fn decode(self) -> Result<NotificationProfile> {
        Ok(NotificationProfile {
            scope: NotificationScope::from_stored(self.game_id, self.device_label)?,
            choices: NotificationChoices {
                placement: self.placement.as_deref().map(placement_from).transpose()?,
                size: self.size.as_deref().map(size_from).transpose()?,
                badge: self.badge.map(flag_from).transpose()?,
                text: self.text.as_deref().map(text_from).transpose()?,
                sound: self.sound.map(flag_from).transpose()?,
                challenge_indicators: self.challenge_indicators.map(flag_from).transpose()?,
                measured_progress: self.measured_progress.map(flag_from).transpose()?,
                leaderboard_notices: self.leaderboard_notices.map(flag_from).transpose()?,
            },
            updated_at: self.updated_at,
        })
    }
}

impl LibraryLocation {
    /// Read the profile saved for exactly this scope.
    pub async fn notification_profile(
        &self,
        scope: &NotificationScope,
    ) -> Result<Option<NotificationProfile>> {
        let mut read = self.open_notification_profiles().await?;
        let profile = read_profile(&mut read, scope).await?;
        read.commit().await?;
        Ok(profile)
    }

    /// Browse saved profiles: Everywhere, then devices, then games in ID order.
    pub async fn notification_profiles(
        &self,
        limit: u16,
        after: Option<&str>,
    ) -> Result<NotificationProfilePage> {
        if !(1..=100).contains(&limit) {
            return Err(Error::InvalidLibraryPage(
                "Choose a page size between 1 and 100",
            ));
        }
        let (after_game, after_device) = match after {
            None => (-1, String::new()),
            Some(token) => parse_page_token(token)?,
        };
        let fetch_limit = i64::from(limit) + 1;
        let mut read = self.open_notification_profiles().await?;
        let rows = sqlx::query_as!(
            StoredProfile,
            "SELECT game_id, device_label, placement, size, badge, text, sound,
                    challenge_indicators, measured_progress, leaderboard_notices, updated_at
             FROM notification_profiles
             WHERE (game_id, device_label) > (?, ?)
             ORDER BY game_id, device_label LIMIT ?",
            after_game,
            after_device,
            fetch_limit,
        )
        .fetch_all(&mut *read)
        .await?;
        read.commit().await?;
        let mut profiles = rows
            .into_iter()
            .map(StoredProfile::decode)
            .collect::<Result<Vec<_>>>()?;
        let next_after = if profiles.len() > usize::from(limit) {
            profiles.pop();
            profiles.last().map(|profile| page_token(&profile.scope))
        } else {
            None
        };
        Ok(NotificationProfilePage {
            profiles,
            next_after,
        })
    }

    /// Resolve each choice from the narrowest saved scope that sets it:
    /// game on device, then game, then device, then Everywhere, then the default.
    pub async fn effective_notification_profile(
        &self,
        game_id: Option<NonZeroU32>,
        device: Option<&str>,
    ) -> Result<EffectiveNotificationProfile> {
        let requested = NotificationScope::new(game_id, device)?;
        let mut read = self.open_notification_profiles().await?;
        let effective = read_effective(&mut read, requested).await?;
        read.commit().await?;
        Ok(effective)
    }

    /// Read the exact profile and its effective result from one snapshot.
    pub async fn notification_profile_view(
        &self,
        game_id: Option<NonZeroU32>,
        device: Option<&str>,
    ) -> Result<NotificationProfileView> {
        let requested = NotificationScope::new(game_id, device)?;
        let mut read = self.open_notification_profiles().await?;
        let profile = read_profile(&mut read, &requested).await?;
        let effective = read_effective(&mut read, requested).await?;
        read.commit().await?;
        Ok(NotificationProfileView { profile, effective })
    }

    /// Change the choices saved for one scope in a single transaction.
    pub async fn save_notification_profile(
        &self,
        scope: &NotificationScope,
        change: NotificationProfileChange,
    ) -> Result<NotificationProfileSave> {
        if change.is_empty() {
            return Err(Error::InvalidNotificationProfile(
                "Choose a preset or at least one notification setting to change",
            ));
        }
        let library = self.open().await?;
        let mut write = library.pool.begin_with("BEGIN IMMEDIATE").await?;
        let existing = read_profile(&mut write, scope).await?;
        let mut choices = existing
            .as_ref()
            .map(|profile| profile.choices.clone())
            .unwrap_or_default();
        change.apply(&mut choices);
        let saved = write_choices(&mut write, scope, existing.is_some(), choices).await?;
        write.commit().await?;
        Ok(saved)
    }

    /// Replace one scope's choices from an edited draft. `expected_updated_at` is the
    /// version the draft started from, or `None` when no profile existed. A different
    /// saved version is refused, so a newer change is not overwritten.
    /// Replacing with no choices removes the profile.
    pub async fn replace_notification_profile(
        &self,
        scope: &NotificationScope,
        choices: NotificationChoices,
        expected_updated_at: Option<&str>,
    ) -> Result<NotificationProfileSave> {
        let library = self.open().await?;
        let mut write = library.pool.begin_with("BEGIN IMMEDIATE").await?;
        let existing = read_profile(&mut write, scope).await?;
        if existing.as_ref().map(|profile| profile.updated_at.as_str()) != expected_updated_at {
            return Err(Error::NotificationProfileChanged);
        }
        let saved = write_choices(&mut write, scope, existing.is_some(), choices).await?;
        write.commit().await?;
        Ok(saved)
    }

    /// Remove one scope's profile so it inherits every choice. Returns whether one existed.
    pub async fn remove_notification_profile(&self, scope: &NotificationScope) -> Result<bool> {
        // Check read-only first so removing from a missing workspace does not create one.
        if self.notification_profile(scope).await?.is_none() {
            return Ok(false);
        }
        let library = self.open().await?;
        let game = scope.stored_game();
        let device = scope.stored_device();
        let removed = sqlx::query!(
            "DELETE FROM notification_profiles WHERE game_id = ? AND device_label = ?",
            game,
            device,
        )
        .execute(&library.pool)
        .await?
        .rows_affected();
        Ok(removed > 0)
    }

    async fn open_notification_profiles(&self) -> Result<Transaction<'static, Sqlite>> {
        let path = route_database_path(self)?;
        let pool = schema::open_read_only(&path).await?;
        let mut read = pool.begin().await?;
        if !schema::inspect_workspace(&mut read, &path).await? {
            return Err(Error::InvalidWorkspaceSchema(
                "Open this workspace in RAbbitDen to update it before reading notification profiles.",
            ));
        }
        Ok(read)
    }
}

async fn write_choices(
    write: &mut SqliteConnection,
    scope: &NotificationScope,
    existed: bool,
    choices: NotificationChoices,
) -> Result<NotificationProfileSave> {
    let game = scope.stored_game();
    let device = scope.stored_device();
    if choices.is_empty() {
        sqlx::query!(
            "DELETE FROM notification_profiles WHERE game_id = ? AND device_label = ?",
            game,
            device,
        )
        .execute(&mut *write)
        .await?;
        return Ok(NotificationProfileSave {
            scope: scope.clone(),
            profile: None,
            removed: existed,
        });
    }
    let updated_at = Timestamp::now().to_string();
    let placement = choices.placement.map(placement_name);
    let size = choices.size.map(size_name);
    let text = choices.text.map(text_name);
    sqlx::query!(
        "INSERT INTO notification_profiles (
             game_id, device_label, placement, size, badge, text, sound,
             challenge_indicators, measured_progress, leaderboard_notices, updated_at
         ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT(game_id, device_label) DO UPDATE SET
             placement = excluded.placement,
             size = excluded.size,
             badge = excluded.badge,
             text = excluded.text,
             sound = excluded.sound,
             challenge_indicators = excluded.challenge_indicators,
             measured_progress = excluded.measured_progress,
             leaderboard_notices = excluded.leaderboard_notices,
             updated_at = excluded.updated_at",
        game,
        device,
        placement,
        size,
        choices.badge,
        text,
        choices.sound,
        choices.challenge_indicators,
        choices.measured_progress,
        choices.leaderboard_notices,
        updated_at,
    )
    .execute(&mut *write)
    .await?;
    Ok(NotificationProfileSave {
        scope: scope.clone(),
        profile: Some(NotificationProfile {
            scope: scope.clone(),
            choices,
            updated_at,
        }),
        removed: false,
    })
}

async fn read_effective(
    read: &mut SqliteConnection,
    requested: NotificationScope,
) -> Result<EffectiveNotificationProfile> {
    let game = requested.stored_game();
    let device = requested.stored_device();
    let rows = sqlx::query_as!(
        StoredProfile,
        "SELECT game_id, device_label, placement, size, badge, text, sound,
                challenge_indicators, measured_progress, leaderboard_notices, updated_at
         FROM notification_profiles
         WHERE game_id IN (0, ?) AND device_label IN ('', ?)",
        game,
        device,
    )
    .fetch_all(&mut *read)
    .await?;
    let mut layers = rows
        .into_iter()
        .map(StoredProfile::decode)
        .collect::<Result<Vec<_>>>()?;
    // Narrowest first. The kind order is the documented precedence.
    layers.sort_by_key(|layer| std::cmp::Reverse(layer.scope.kind));

    fn resolve<T: Copy>(
        layers: &[NotificationProfile],
        default: T,
        choice: impl Fn(&NotificationChoices) -> Option<T>,
    ) -> EffectiveNotificationChoice<T> {
        layers
            .iter()
            .find_map(|layer| {
                choice(&layer.choices).map(|value| EffectiveNotificationChoice {
                    value,
                    source: layer.scope.kind.into(),
                })
            })
            .unwrap_or(EffectiveNotificationChoice {
                value: default,
                source: NotificationChoiceSource::Default,
            })
    }

    Ok(EffectiveNotificationProfile {
        placement: resolve(&layers, DEFAULTS.placement, |c| c.placement),
        size: resolve(&layers, DEFAULTS.size, |c| c.size),
        badge: resolve(&layers, DEFAULTS.badge, |c| c.badge),
        text: resolve(&layers, DEFAULTS.text, |c| c.text),
        sound: resolve(&layers, DEFAULTS.sound, |c| c.sound),
        challenge_indicators: resolve(&layers, DEFAULTS.challenge_indicators, |c| {
            c.challenge_indicators
        }),
        measured_progress: resolve(&layers, DEFAULTS.measured_progress, |c| c.measured_progress),
        leaderboard_notices: resolve(&layers, DEFAULTS.leaderboard_notices, |c| {
            c.leaderboard_notices
        }),
        matching_scopes: layers.into_iter().map(|layer| layer.scope).collect(),
        scope: requested,
        applied_to_emulator: false,
    })
}

async fn read_profile(
    connection: &mut SqliteConnection,
    scope: &NotificationScope,
) -> Result<Option<NotificationProfile>> {
    let game = scope.stored_game();
    let device = scope.stored_device();
    sqlx::query_as!(
        StoredProfile,
        "SELECT game_id, device_label, placement, size, badge, text, sound,
                challenge_indicators, measured_progress, leaderboard_notices, updated_at
         FROM notification_profiles WHERE game_id = ? AND device_label = ?",
        game,
        device,
    )
    .fetch_optional(connection)
    .await?
    .map(StoredProfile::decode)
    .transpose()
}

fn normalize_device_label(label: &str) -> Result<String> {
    let label = label.trim();
    if label.is_empty() {
        return Err(Error::InvalidNotificationProfile("Name the device"));
    }
    if label.chars().count() > MAX_DEVICE_LABEL_CHARS {
        return Err(Error::InvalidNotificationProfile(
            "Keep the device name within 64 characters",
        ));
    }
    if label.chars().any(is_hidden_character) {
        return Err(Error::InvalidNotificationProfile(
            "Use only visible characters in the device name",
        ));
    }
    Ok(label.to_owned())
}

/// Control, bidirectional and invisible format characters would make device names
/// look alike or print differently. Keep this set in step with migrations 0072 and 0076.
pub(super) fn is_hidden_character(character: char) -> bool {
    character.is_control()
        || matches!(
            character,
            '\u{ad}'
                | '\u{61c}'
                | '\u{180e}'
                | '\u{200b}'..='\u{200f}'
                | '\u{202a}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}'
                | '\u{feff}'
                | '\u{fff9}'..='\u{fffb}'
        )
}

/// Page tokens are `<game ID or 0>/<device label>`. Labels can contain `/`.
fn page_token(scope: &NotificationScope) -> String {
    format!("{}/{}", scope.stored_game(), scope.stored_device())
}

fn parse_page_token(token: &str) -> Result<(i64, String)> {
    const INVALID: Error =
        Error::InvalidLibraryPage("Continue with the token printed by the previous page");
    let (game, device) = token.split_once('/').ok_or(INVALID)?;
    let game = game.parse::<u32>().map_err(|_| INVALID)?;
    let game = NonZeroU32::new(game);
    let device = (!device.is_empty()).then_some(device);
    let scope = NotificationScope::new(game, device).map_err(|_| INVALID)?;
    if device.is_some_and(|label| label != scope.stored_device()) {
        return Err(INVALID);
    }
    Ok((scope.stored_game(), scope.stored_device().to_owned()))
}

fn invalid_stored(field: &str) -> Error {
    Error::InvalidStoredValue(format!("Invalid saved notification profile {field}"))
}

fn flag_from(value: i64) -> Result<bool> {
    match value {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(invalid_stored("setting")),
    }
}

fn placement_name(placement: NotificationPlacement) -> &'static str {
    match placement {
        NotificationPlacement::TopLeft => "top_left",
        NotificationPlacement::TopCenter => "top_center",
        NotificationPlacement::TopRight => "top_right",
        NotificationPlacement::BottomLeft => "bottom_left",
        NotificationPlacement::BottomCenter => "bottom_center",
        NotificationPlacement::BottomRight => "bottom_right",
    }
}

fn placement_from(value: &str) -> Result<NotificationPlacement> {
    Ok(match value {
        "top_left" => NotificationPlacement::TopLeft,
        "top_center" => NotificationPlacement::TopCenter,
        "top_right" => NotificationPlacement::TopRight,
        "bottom_left" => NotificationPlacement::BottomLeft,
        "bottom_center" => NotificationPlacement::BottomCenter,
        "bottom_right" => NotificationPlacement::BottomRight,
        _ => return Err(invalid_stored("placement")),
    })
}

fn size_name(size: NotificationSize) -> &'static str {
    match size {
        NotificationSize::Small => "small",
        NotificationSize::Medium => "medium",
        NotificationSize::Large => "large",
    }
}

fn size_from(value: &str) -> Result<NotificationSize> {
    Ok(match value {
        "small" => NotificationSize::Small,
        "medium" => NotificationSize::Medium,
        "large" => NotificationSize::Large,
        _ => return Err(invalid_stored("size")),
    })
}

fn text_name(text: NotificationText) -> &'static str {
    match text {
        NotificationText::TitleAndDescription => "title_and_description",
        NotificationText::TitleOnly => "title_only",
        NotificationText::Hidden => "hidden",
    }
}

fn text_from(value: &str) -> Result<NotificationText> {
    Ok(match value {
        "title_and_description" => NotificationText::TitleAndDescription,
        "title_only" => NotificationText::TitleOnly,
        "hidden" => NotificationText::Hidden,
        _ => return Err(invalid_stored("text")),
    })
}

use crate::{emit_json, terminal_label};
use clap::{Args, Subcommand, ValueEnum};
use rabbitden_core::{
    EffectiveNotificationChoice, EffectiveNotificationProfile, LibraryLocation,
    NotificationChoiceChange, NotificationChoiceSource, NotificationChoices, NotificationPlacement,
    NotificationPreset, NotificationProfile, NotificationProfileChange, NotificationScope,
    NotificationScopeKind, NotificationSize, NotificationText, Result,
};
use std::num::NonZeroU32;

#[derive(Subcommand)]
pub(crate) enum Request {
    /// Show each effective choice for a game and device, and the scope that supplied it.
    Effective(ScopeArgs),
    /// Show the profile saved for exactly one scope.
    Show(ScopeArgs),
    /// List saved profiles: Everywhere, then devices, then games.
    List {
        #[arg(long, default_value_t = 50, value_parser = clap::value_parser!(u16).range(1..=100))]
        limit: u16,
        /// Continue after the token printed by the previous page.
        #[arg(long)]
        after: Option<String>,
    },
    /// Change choices for one scope. Use `inherit` to remove a single choice.
    Set {
        #[command(flatten)]
        scope: ScopeArgs,
        #[command(flatten)]
        choices: ChoiceArgs,
    },
    /// Remove one scope's profile so it inherits every choice.
    Remove(ScopeArgs),
}

/// Omit both values for the Everywhere profile.
#[derive(Args)]
pub(crate) struct ScopeArgs {
    /// RetroAchievements game ID.
    #[arg(long)]
    game: Option<NonZeroU32>,
    /// Your name for a device, such as Handheld. Up to 64 characters.
    #[arg(long)]
    device: Option<String>,
}

impl ScopeArgs {
    fn scope(&self) -> Result<NotificationScope> {
        NotificationScope::new(self.game, self.device.as_deref())
    }
}

#[derive(Args)]
pub(crate) struct ChoiceArgs {
    /// Fill the content choices from a preset. Other options here replace its values.
    #[arg(long)]
    preset: Option<Preset>,
    #[arg(long)]
    placement: Option<Placement>,
    #[arg(long)]
    size: Option<Size>,
    /// Show the achievement badge.
    #[arg(long)]
    badge: Option<Switch>,
    #[arg(long)]
    text: Option<Text>,
    /// Sound preference. This is a saved preference only.
    #[arg(long)]
    sound: Option<Switch>,
    #[arg(long)]
    challenge_indicators: Option<Switch>,
    #[arg(long)]
    measured_progress: Option<Switch>,
    #[arg(long)]
    leaderboard_notices: Option<Switch>,
}

#[derive(Clone, Copy, ValueEnum)]
enum Preset {
    QuietStory,
    AchievementHunt,
    LeaderboardSession,
}

#[derive(Clone, Copy, ValueEnum)]
enum Placement {
    TopLeft,
    TopCenter,
    TopRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
    Inherit,
}

#[derive(Clone, Copy, ValueEnum)]
enum Size {
    Small,
    Medium,
    Large,
    Inherit,
}

#[derive(Clone, Copy, ValueEnum)]
enum Text {
    TitleAndDescription,
    TitleOnly,
    Hidden,
    Inherit,
}

#[derive(Clone, Copy, ValueEnum)]
enum Switch {
    On,
    Off,
    Inherit,
}

fn change<T, U>(
    choice: Option<T>,
    map: impl FnOnce(T) -> Option<U>,
) -> NotificationChoiceChange<U> {
    match choice.map(map) {
        None => NotificationChoiceChange::Keep,
        Some(Some(value)) => NotificationChoiceChange::Set(value),
        Some(None) => NotificationChoiceChange::Inherit,
    }
}

fn switch(choice: Option<Switch>) -> NotificationChoiceChange<bool> {
    change(choice, |switch| match switch {
        Switch::On => Some(true),
        Switch::Off => Some(false),
        Switch::Inherit => None,
    })
}

impl From<ChoiceArgs> for NotificationProfileChange {
    fn from(args: ChoiceArgs) -> Self {
        Self {
            preset: args.preset.map(|preset| match preset {
                Preset::QuietStory => NotificationPreset::QuietStory,
                Preset::AchievementHunt => NotificationPreset::AchievementHunt,
                Preset::LeaderboardSession => NotificationPreset::LeaderboardSession,
            }),
            placement: change(args.placement, |placement| match placement {
                Placement::TopLeft => Some(NotificationPlacement::TopLeft),
                Placement::TopCenter => Some(NotificationPlacement::TopCenter),
                Placement::TopRight => Some(NotificationPlacement::TopRight),
                Placement::BottomLeft => Some(NotificationPlacement::BottomLeft),
                Placement::BottomCenter => Some(NotificationPlacement::BottomCenter),
                Placement::BottomRight => Some(NotificationPlacement::BottomRight),
                Placement::Inherit => None,
            }),
            size: change(args.size, |size| match size {
                Size::Small => Some(NotificationSize::Small),
                Size::Medium => Some(NotificationSize::Medium),
                Size::Large => Some(NotificationSize::Large),
                Size::Inherit => None,
            }),
            badge: switch(args.badge),
            text: change(args.text, |text| match text {
                Text::TitleAndDescription => Some(NotificationText::TitleAndDescription),
                Text::TitleOnly => Some(NotificationText::TitleOnly),
                Text::Hidden => Some(NotificationText::Hidden),
                Text::Inherit => None,
            }),
            sound: switch(args.sound),
            challenge_indicators: switch(args.challenge_indicators),
            measured_progress: switch(args.measured_progress),
            leaderboard_notices: switch(args.leaderboard_notices),
        }
    }
}

const NOT_APPLIED: &str = "These are saved RAbbitDen preferences. They have not been applied to an emulator or to RetroAchievements.";

pub(crate) async fn run(location: &LibraryLocation, request: Request, json: bool) -> Result<u8> {
    match request {
        Request::Effective(scope) => {
            let effective = location
                .effective_notification_profile(scope.game, scope.device.as_deref())
                .await?;
            if json {
                emit_json(&effective)?;
            } else {
                print_effective(&effective);
            }
        }
        Request::Show(scope) => {
            let scope = scope.scope()?;
            let profile = location.notification_profile(&scope).await?;
            if json {
                emit_json(&profile)?;
            } else if let Some(profile) = profile {
                print_profile(&profile);
            } else {
                println!(
                    "No profile is saved for {}. It inherits every choice.",
                    scope_label(&scope)
                );
            }
        }
        Request::List { limit, after } => {
            let page = location
                .notification_profiles(limit, after.as_deref())
                .await?;
            if json {
                emit_json(&page)?;
            } else if page.profiles.is_empty() {
                println!("No notification profiles on this page.");
            } else {
                for profile in &page.profiles {
                    print_profile(profile);
                    println!();
                }
                if let Some(after) = page.next_after {
                    println!("Use --after {} to continue.", terminal_label(&after));
                }
            }
        }
        Request::Set { scope, choices } => {
            let scope = scope.scope()?;
            let saved = location
                .save_notification_profile(&scope, choices.into())
                .await?;
            if json {
                emit_json(&saved)?;
            } else if let Some(profile) = &saved.profile {
                println!(
                    "Saved the notification profile for {}.",
                    scope_label(&scope)
                );
                print_choices(&profile.choices);
                println!("{NOT_APPLIED}");
            } else if saved.removed {
                println!(
                    "Every choice inherits now, so the profile for {} was removed.",
                    scope_label(&scope)
                );
            } else {
                println!(
                    "No profile is saved for {}. It inherits every choice.",
                    scope_label(&scope)
                );
            }
        }
        Request::Remove(scope) => {
            let scope = scope.scope()?;
            let removed = location.remove_notification_profile(&scope).await?;
            if json {
                emit_json(&serde_json::json!({ "scope": scope, "removed": removed }))?;
            } else if removed {
                println!(
                    "Removed the profile for {}. It inherits every choice.",
                    scope_label(&scope)
                );
            } else {
                println!("No profile was saved for {}.", scope_label(&scope));
            }
        }
    }
    Ok(0)
}

fn scope_label(scope: &NotificationScope) -> String {
    let device = scope.device().map(terminal_label);
    match (scope.kind(), scope.game_id(), device) {
        (NotificationScopeKind::Everywhere, ..) => "Everywhere".into(),
        (NotificationScopeKind::Device, _, Some(device)) => format!("device {device}"),
        (NotificationScopeKind::Game, Some(game), _) => format!("game {game}"),
        (NotificationScopeKind::GameOnDevice, Some(game), Some(device)) => {
            format!("game {game} on device {device}")
        }
        _ => "this scope".into(),
    }
}

fn print_profile(profile: &NotificationProfile) {
    println!(
        "{} · updated {}",
        scope_label(&profile.scope),
        terminal_label(&profile.updated_at)
    );
    print_choices(&profile.choices);
}

fn print_choices(choices: &NotificationChoices) {
    let rows = [
        ("Placement", choices.placement.map(placement_label)),
        ("Size", choices.size.map(size_label)),
        ("Badge", choices.badge.map(on_off)),
        ("Text", choices.text.map(text_label)),
        ("Sound", choices.sound.map(on_off)),
        (
            "Challenge indicators",
            choices.challenge_indicators.map(on_off),
        ),
        ("Measured progress", choices.measured_progress.map(on_off)),
        (
            "Leaderboard notices",
            choices.leaderboard_notices.map(on_off),
        ),
    ];
    for (name, value) in rows {
        println!("  {name}: {}", value.unwrap_or("inherited"));
    }
}

fn print_effective(effective: &EffectiveNotificationProfile) {
    println!(
        "Effective notification choices for {}",
        scope_label(&effective.scope)
    );
    fn row<T: Copy>(
        name: &str,
        choice: EffectiveNotificationChoice<T>,
        label: fn(T) -> &'static str,
    ) {
        println!(
            "  {name}: {} ({})",
            label(choice.value),
            source_label(choice.source)
        );
    }
    row("Placement", effective.placement, placement_label);
    row("Size", effective.size, size_label);
    row("Badge", effective.badge, on_off);
    row("Text", effective.text, text_label);
    row("Sound", effective.sound, on_off);
    row(
        "Challenge indicators",
        effective.challenge_indicators,
        on_off,
    );
    row("Measured progress", effective.measured_progress, on_off);
    row("Leaderboard notices", effective.leaderboard_notices, on_off);
    println!("{NOT_APPLIED}");
}

fn source_label(source: NotificationChoiceSource) -> &'static str {
    match source {
        NotificationChoiceSource::Default => "default",
        NotificationChoiceSource::Everywhere => "Everywhere profile",
        NotificationChoiceSource::Device => "device profile",
        NotificationChoiceSource::Game => "game profile",
        NotificationChoiceSource::GameOnDevice => "game on this device profile",
    }
}

fn on_off(value: bool) -> &'static str {
    if value { "on" } else { "off" }
}

fn placement_label(placement: NotificationPlacement) -> &'static str {
    match placement {
        NotificationPlacement::TopLeft => "top left",
        NotificationPlacement::TopCenter => "top center",
        NotificationPlacement::TopRight => "top right",
        NotificationPlacement::BottomLeft => "bottom left",
        NotificationPlacement::BottomCenter => "bottom center",
        NotificationPlacement::BottomRight => "bottom right",
    }
}

fn size_label(size: NotificationSize) -> &'static str {
    match size {
        NotificationSize::Small => "small",
        NotificationSize::Medium => "medium",
        NotificationSize::Large => "large",
    }
}

fn text_label(text: NotificationText) -> &'static str {
    match text {
        NotificationText::TitleAndDescription => "title and description",
        NotificationText::TitleOnly => "title only",
        NotificationText::Hidden => "hidden",
    }
}

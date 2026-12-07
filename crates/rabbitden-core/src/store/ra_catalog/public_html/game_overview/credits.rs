use super::{Object, valid_game_title};
use serde::{Deserialize, Serialize, de::IgnoredAny};

#[derive(Clone, Copy, Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum RaPublicGameCreditRole {
    AchievementAuthor,
    AchievementMaintainer,
    AchievementArtwork,
    AchievementDesign,
    AchievementSetArtwork,
    AchievementSetBanner,
    AchievementLogic,
    AchievementSetPlaytesting,
    AchievementWriting,
    HashCompatibilityTesting,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaPublicGameCredit {
    pub role: RaPublicGameCreditRole,
    pub display_name: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum PageCredits {
    Published(Box<Object<CreditRoles>>),
    Unavailable(IgnoredAny),
}

impl PageCredits {
    pub(super) fn into_credits(self) -> Vec<RaPublicGameCredit> {
        let Self::Published(published) = self else {
            return Vec::new();
        };
        let Object(roles) = *published;
        use RaPublicGameCreditRole as Role;
        [
            (Role::AchievementAuthor, roles.achievements_authors),
            (Role::AchievementMaintainer, roles.achievements_maintainers),
            (Role::AchievementArtwork, roles.achievements_artwork),
            (Role::AchievementDesign, roles.achievements_design),
            (Role::AchievementSetArtwork, roles.achievement_set_artwork),
            (Role::AchievementSetBanner, roles.achievement_set_banner),
            (Role::AchievementLogic, roles.achievements_logic),
            (Role::AchievementSetPlaytesting, roles.achievements_testing),
            (Role::AchievementWriting, roles.achievements_writing),
            (
                Role::HashCompatibilityTesting,
                roles.hash_compatibility_testing,
            ),
        ]
        .into_iter()
        .filter_map(|(role, rows)| match rows {
            Some(CreditRows::Entries(entries)) => Some((role, entries)),
            _ => None,
        })
        .flat_map(|(role, entries)| {
            entries.into_iter().filter_map(move |entry| match entry {
                CreditRow::Named(Object(name)) if valid_game_title(&name.display_name) => {
                    Some(RaPublicGameCredit {
                        role,
                        display_name: name.display_name,
                    })
                }
                _ => None,
            })
        })
        .collect()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CreditRoles {
    achievements_authors: Option<CreditRows>,
    achievements_maintainers: Option<CreditRows>,
    achievements_artwork: Option<CreditRows>,
    achievements_design: Option<CreditRows>,
    achievement_set_artwork: Option<CreditRows>,
    achievement_set_banner: Option<CreditRows>,
    achievements_logic: Option<CreditRows>,
    achievements_testing: Option<CreditRows>,
    achievements_writing: Option<CreditRows>,
    hash_compatibility_testing: Option<CreditRows>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum CreditRows {
    Entries(Vec<CreditRow>),
    Unavailable(IgnoredAny),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum CreditRow {
    Named(Object<CreditName>),
    Unavailable(IgnoredAny),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreditName {
    display_name: String,
}

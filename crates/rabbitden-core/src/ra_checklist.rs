use crate::{Error, Result, backup::file_error, paths::open_no_follow};
use percent_encoding::percent_decode_str;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeSet, HashMap},
    io::Read,
    path::Path,
};
use url::Url;

mod achievement_set_evidence;
#[cfg(feature = "ra-public-html")]
pub use achievement_set_evidence::{
    RaAchievementChecklistSetEvidence, RaAchievementChecklistSetReview,
    preview_ra_achievement_checklist_in_saved_set,
};
pub use achievement_set_evidence::{
    RaAchievementChecklistSetMatches, RaSavedAchievementChecklistSetEvidence,
    RaSavedAchievementChecklistSetReview,
};

const MAX_LINK_BYTES: usize = 64 * 1024;
const MAX_SELECTION_BYTES: u64 = 1024 * 1024;
const CHOOSE_LINK: &str = "Choose a RetroAchievements game or achievement checklist link";
const CHOOSE_LIST: &str =
    "Choose a checklist link with one list parameter containing at least one item";
const INVALID_REFERENCE: &str = "The checklist contains an invalid game, set or achievement ID";

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RaChecklistKind {
    Game,
    Achievement,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Hash, Serialize)]
#[serde(
    deny_unknown_fields,
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RaChecklistReference {
    Game { game_id: u32 },
    GameSet { game_id: u32, set_id: u32 },
    Achievement { achievement_id: u32 },
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RaChecklistGroup {
    pub heading: Option<String>,
    pub references: Vec<RaChecklistReference>,
}

impl RaChecklistGroup {
    /// Return sets whose references name several parents within this group.
    pub fn ambiguous_set_ids(&self) -> BTreeSet<u32> {
        let mut parent_by_set = HashMap::new();
        let mut ambiguous = BTreeSet::new();
        for reference in &self.references {
            if let RaChecklistReference::GameSet { game_id, set_id } = *reference
                && parent_by_set
                    .insert(set_id, game_id)
                    .is_some_and(|parent| parent != game_id)
            {
                // RAWeb resolves a set using only the last parent named in the group.
                ambiguous.insert(set_id);
            }
        }
        ambiguous
    }
}

/// The public structure encoded in an official link before identity or progress lookup.
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaChecklistPreview {
    pub kind: RaChecklistKind,
    pub source_url: String,
    pub target_account: String,
    pub groups: Vec<RaChecklistGroup>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RaChecklistSelection {
    kind: RaChecklistKind,
    target_account: String,
    groups: Vec<RaChecklistGroup>,
}

/// Encode only the explicit public checklist selection and verify its round trip.
pub async fn export_ra_checklist_link(path: impl AsRef<Path>) -> Result<RaChecklistPreview> {
    let path = path.as_ref().to_owned();
    tokio::task::spawn_blocking(move || {
        let selected_path = std::fs::canonicalize(&path).map_err(|error| file_error(&path, error))?;
        let file = open_no_follow(&selected_path).map_err(|error| file_error(&path, error))?;
        let metadata = file.metadata().map_err(|error| file_error(&path, error))?;
        if !metadata.is_file() {
            return Err(invalid("Choose a regular JSON checklist selection file"));
        }
        let mut bytes = Vec::new();
        file.take(MAX_SELECTION_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| file_error(&path, error))?;
        if bytes.len() as u64 > MAX_SELECTION_BYTES {
            return Err(invalid("The checklist selection file exceeds 1 MiB"));
        }
        let selection: RaChecklistSelection = serde_json::from_slice(&bytes).map_err(|_| {
            invalid("Choose a JSON selection containing only the checklist kind, target account, headings and references")
        })?;
        encode_checklist(selection)
    })
    .await?
}

fn encode_checklist(selection: RaChecklistSelection) -> Result<RaChecklistPreview> {
    let RaChecklistSelection {
        kind,
        target_account,
        groups,
    } = selection;
    if !(1..=20).contains(&target_account.len())
        || !target_account
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        return Err(invalid(
            "Choose a RetroAchievements username with 1 to 20 ASCII letters, digits or underscores",
        ));
    }
    let route = match kind {
        RaChecklistKind::Game => "game-checklist",
        RaChecklistKind::Achievement => "achievement-checklist",
    };
    let sections = groups
        .iter()
        .map(|group| encode_group(kind, group))
        .collect::<Result<Vec<_>>>()?;
    let mut url = Url::parse("https://retroachievements.org").map_err(|_| invalid(CHOOSE_LINK))?;
    url.path_segments_mut()
        .map_err(|_| invalid(CHOOSE_LINK))?
        .push("user")
        .push(&target_account)
        .push(route);
    // RAWeb trims the entire query value before parsing. Its checklist parsers
    // skip empty groups, so a leading delimiter preserves the first heading.
    let list = format!("|{}", sections.join("|"));
    url.query_pairs_mut().append_pair("list", &list);

    let preview = preview_ra_checklist(url.as_str())?;
    if preview.kind != kind || preview.target_account != target_account || preview.groups != groups
    {
        return Err(invalid(
            "The selection could not be represented as a RetroAchievements checklist link",
        ));
    }
    Ok(preview)
}

fn encode_group(kind: RaChecklistKind, group: &RaChecklistGroup) -> Result<String> {
    if group.references.is_empty() {
        return Err(invalid("Each checklist group needs at least one reference"));
    }
    if group.heading.as_ref().is_some_and(|heading| {
        heading.is_empty() || heading.contains('|') || heading.chars().any(char::is_control)
    }) {
        return Err(invalid(
            "Use a nonempty heading without pipes or control characters, or choose no heading",
        ));
    }
    if !group.ambiguous_set_ids().is_empty() {
        return Err(invalid(
            "Put game references for different parents of the same set in separate checklist groups",
        ));
    }
    let ids = group
        .references
        .iter()
        .map(|reference| match (kind, reference) {
            (RaChecklistKind::Game, RaChecklistReference::Game { game_id }) => {
                Ok(game_id.to_string())
            }
            (RaChecklistKind::Game, RaChecklistReference::GameSet { game_id, set_id }) => {
                Ok(format!("{game_id}-{set_id}"))
            }
            (
                RaChecklistKind::Achievement,
                RaChecklistReference::Achievement { achievement_id },
            ) => Ok(achievement_id.to_string()),
            _ => Err(invalid("Choose references that match the checklist kind")),
        })
        .collect::<Result<Vec<_>>>()?
        .join(",");
    Ok(match &group.heading {
        Some(heading) => format!("{heading}:{ids}"),
        None => ids,
    })
}

/// Read an official checklist link without retrieving it or looking up its account.
pub fn preview_ra_checklist(link: &str) -> Result<RaChecklistPreview> {
    if link.len() > MAX_LINK_BYTES {
        return Err(invalid("The checklist link is too long"));
    }
    let link = link.trim();
    if link.contains(['\r', '\n', '\t', '\\']) {
        return Err(invalid(CHOOSE_LINK));
    }
    // WHATWG parsing can repair a missing or empty authority. Require an
    // explicit authority so the preview preserves the submitted link spelling.
    let (scheme, rest) = link.split_once("://").ok_or_else(|| invalid(CHOOSE_LINK))?;
    let (authority, _) = rest.split_once('/').ok_or_else(|| invalid(CHOOSE_LINK))?;
    if !scheme.eq_ignore_ascii_case("https") || authority.is_empty() || authority.contains('@') {
        return Err(invalid(CHOOSE_LINK));
    }
    let url = Url::parse(link).map_err(|_| invalid(CHOOSE_LINK))?;
    if url.scheme() != "https"
        || !matches!(
            url.host_str(),
            Some("retroachievements.org" | "www.retroachievements.org")
        )
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
    {
        return Err(invalid(CHOOSE_LINK));
    }
    let mut path = url.path_segments().ok_or_else(|| invalid(CHOOSE_LINK))?;
    let (Some("user"), Some(account), Some(route), None) =
        (path.next(), path.next(), path.next(), path.next())
    else {
        return Err(invalid(CHOOSE_LINK));
    };
    let kind = match route {
        "game-checklist" => RaChecklistKind::Game,
        "achievement-checklist" => RaChecklistKind::Achievement,
        _ => return Err(invalid(CHOOSE_LINK)),
    };
    let target_account = decode(account)?;
    if target_account.trim().is_empty()
        || target_account.contains(['/', '\\'])
        || target_account.chars().any(char::is_control)
    {
        return Err(invalid(
            "The checklist link needs a valid target account name",
        ));
    }
    // Check percent encoding before the form parser decodes values lossily.
    let query = url.query().ok_or_else(|| invalid(CHOOSE_LIST))?;
    decode(query)?;
    let mut query_pairs = url.query_pairs();
    let Some((key, list)) = query_pairs.next() else {
        return Err(invalid(CHOOSE_LIST));
    };
    if key != "list" || query_pairs.next().is_some() {
        return Err(invalid(CHOOSE_LIST));
    }
    let groups = list
        .split('|')
        .filter(|group| !group.is_empty())
        .map(|group| parse_group(group, kind))
        .collect::<Result<Vec<_>>>()?;
    if groups.is_empty() {
        return Err(invalid(CHOOSE_LIST));
    }

    Ok(RaChecklistPreview {
        kind,
        source_url: link.to_owned(),
        target_account,
        groups,
    })
}

fn decode(input: &str) -> Result<String> {
    for (index, byte) in input.bytes().enumerate() {
        if byte == b'%'
            && !input
                .as_bytes()
                .get(index + 1..index + 3)
                .is_some_and(|digits| digits.iter().all(u8::is_ascii_hexdigit))
        {
            return Err(invalid(
                "The checklist link contains invalid percent encoding",
            ));
        }
    }
    percent_decode_str(input)
        .decode_utf8()
        .map(|decoded| decoded.into_owned())
        .map_err(|_| invalid("The checklist link contains invalid UTF-8"))
}

fn parse_group(group: &str, kind: RaChecklistKind) -> Result<RaChecklistGroup> {
    // The official format uses the final colon, so headings can contain colons.
    let (heading, ids) = group.rsplit_once(':').unwrap_or(("", group));
    if heading.chars().any(char::is_control) {
        return Err(invalid(
            "Checklist headings cannot contain control characters",
        ));
    }
    let references = ids
        .split(',')
        .map(|id| match kind {
            RaChecklistKind::Game => match id.split_once('-') {
                Some((game, set)) => Ok(RaChecklistReference::GameSet {
                    game_id: parse_id(game)?,
                    set_id: parse_id(set)?,
                }),
                None => Ok(RaChecklistReference::Game {
                    game_id: parse_id(id)?,
                }),
            },
            RaChecklistKind::Achievement => Ok(RaChecklistReference::Achievement {
                achievement_id: parse_id(id)?,
            }),
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(RaChecklistGroup {
        heading: (!heading.is_empty()).then(|| heading.to_owned()),
        references,
    })
}

fn parse_id(input: &str) -> Result<u32> {
    if !input.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(invalid(INVALID_REFERENCE));
    }
    input
        .parse::<std::num::NonZeroU32>()
        .map(std::num::NonZeroU32::get)
        .map_err(|_| invalid(INVALID_REFERENCE))
}

fn invalid(message: &'static str) -> Error {
    Error::InvalidRaChecklistLink(message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_headings_account_order_and_unresolved_game_set_pairs() {
        let link = "https://retroachievements.org/user/Example%20Player/game-checklist?list=First%3A+Part%3A42%2C42-105%7C%7C7%7CNext%3A42";
        let preview = preview_ra_checklist(link).unwrap();
        assert_eq!(preview.kind, RaChecklistKind::Game);
        assert_eq!(preview.target_account, "Example Player");
        assert_eq!(preview.source_url, link);
        assert_eq!(
            preview.groups,
            [
                RaChecklistGroup {
                    heading: Some("First: Part".into()),
                    references: vec![
                        RaChecklistReference::Game { game_id: 42 },
                        RaChecklistReference::GameSet {
                            game_id: 42,
                            set_id: 105,
                        },
                    ],
                },
                RaChecklistGroup {
                    heading: None,
                    references: vec![RaChecklistReference::Game { game_id: 7 }],
                },
                RaChecklistGroup {
                    heading: Some("Next".into()),
                    references: vec![RaChecklistReference::Game { game_id: 42 }],
                },
            ]
        );
    }

    #[test]
    fn keeps_achievement_ids_and_refuses_mixed_or_invalid_references() {
        let base = "https://retroachievements.org/user/Player/achievement-checklist?list=";
        let preview = preview_ra_checklist(&format!("{base}|Un%20d%C3%A9fi:4,6||4|")).unwrap();
        assert_eq!(preview.kind, RaChecklistKind::Achievement);
        assert_eq!(preview.groups[0].heading.as_deref(), Some("Un défi"));
        assert_eq!(
            preview.groups[0].references,
            [
                RaChecklistReference::Achievement { achievement_id: 4 },
                RaChecklistReference::Achievement { achievement_id: 6 },
            ]
        );
        assert_eq!(
            preview.groups[0].references[0],
            preview.groups[1].references[0]
        );

        for bad in [
            "",
            "|||",
            "42-105",
            "4294967296",
            "0",
            "4,,5",
            "%FF:42",
            "%ZZ:42",
            "%1B:42",
        ] {
            assert!(
                matches!(
                    preview_ra_checklist(&format!("{base}{bad}")),
                    Err(Error::InvalidRaChecklistLink(_))
                ),
                "{bad}"
            );
        }
    }

    #[test]
    fn validates_the_official_origin_route_and_single_list_parameter() {
        let mixed_case =
            "https://RetroAchievements.org:443/user/Player/achievement-checklist?list=42";
        assert_eq!(
            preview_ra_checklist(mixed_case).unwrap().source_url,
            mixed_case
        );
        for bad in [
            "http://retroachievements.org/user/Player/game-checklist?list=42",
            "https:retroachievements.org/user/Player/game-checklist?list=42",
            "https:///retroachievements.org/user/Player/game-checklist?list=42",
            "https://@retroachievements.org/user/Player/game-checklist?list=42",
            "https://retroachievements.org.example/user/Player/game-checklist?list=42",
            "https://retroachievements.org@other.example/user/Player/game-checklist?list=42",
            "https://credentials@retroachievements.org/user/Player/game-checklist?list=42",
            "https://retroachievements.org:8443/user/Player/game-checklist?list=42",
            "https://retroachievements.org/user/Player/other?list=42",
            "https://retroachievements.org/user/P%2Flayer/game-checklist?list=42",
            "https://retroachievements.org/user/Player/game-checklist?list=42&list=7",
        ] {
            assert!(
                matches!(
                    preview_ra_checklist(bad),
                    Err(Error::InvalidRaChecklistLink(_))
                ),
                "{bad}"
            );
        }
        let oversized = format!(
            "https://retroachievements.org/user/Player/game-checklist?list={}",
            "1".repeat(MAX_LINK_BYTES),
        );
        assert!(matches!(
            preview_ra_checklist(&oversized),
            Err(Error::InvalidRaChecklistLink(_))
        ));
    }
}

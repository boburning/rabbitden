use crate::{Error, Result};
use percent_encoding::percent_decode_str;
use serde::Serialize;
use url::Url;

const MAX_LINK_BYTES: usize = 64 * 1024;
const CHOOSE_LINK: &str = "Choose a RetroAchievements game or achievement checklist link";
const CHOOSE_LIST: &str =
    "Choose a checklist link with one list parameter containing at least one item";
const INVALID_REFERENCE: &str = "The checklist contains an invalid game, set or achievement ID";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RaChecklistKind {
    Game,
    Achievement,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RaChecklistReference {
    Game { game_id: u32 },
    GameSet { game_id: u32, set_id: u32 },
    Achievement { achievement_id: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RaChecklistGroup {
    pub heading: Option<String>,
    pub references: Vec<RaChecklistReference>,
}

/// The public structure encoded in an official link before identity or progress lookup.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaChecklistPreview {
    pub kind: RaChecklistKind,
    pub source_url: String,
    pub target_account: String,
    pub groups: Vec<RaChecklistGroup>,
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

use crate::PlayMode;
use serde::Serialize;
use std::{net::Ipv4Addr, num::NonZeroU32};
use url::{Host, Url};

const FAQ: &str =
    "https://docs.retroachievements.org/general/faq.html#how-do-i-request-a-manual-unlock";
const RECIPIENT: &str = "https://retroachievements.org/user/UnlockTeam";

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ManualUnlockCause {
    BrokenAchievement,
    NetworkSync,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ManualUnlockAchievementType {
    Progression,
    Challenge,
    Other,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MissingManualUnlockDetail {
    RequestedMode,
    Cause,
    ProofLinks,
    BrokenAchievementTicket,
    NetworkExplanation,
}

pub struct ManualUnlockInput<'a> {
    pub achievement_id: NonZeroU32,
    pub mode: Option<PlayMode>,
    pub cause: Option<ManualUnlockCause>,
    pub achievement_type: Option<ManualUnlockAchievementType>,
    pub details: Option<&'a str>,
    pub ticket_url: Option<&'a str>,
    pub proof_urls: &'a [String],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualUnlockDraft {
    pub title: &'static str,
    pub achievement_id: NonZeroU32,
    pub achievement_url: String,
    pub faq_url: &'static str,
    pub recipient_url: &'static str,
    pub mode: Option<PlayMode>,
    pub cause: Option<ManualUnlockCause>,
    pub achievement_type: Option<ManualUnlockAchievementType>,
    pub details: Option<String>,
    pub ticket_url: Option<String>,
    pub proof_urls: Vec<String>,
    pub missing_details: Vec<MissingManualUnlockDetail>,
}

/// Check the fields of a local draft without opening any link or contacting RetroAchievements.
pub fn prepare_manual_unlock_draft(
    input: ManualUnlockInput<'_>,
) -> std::result::Result<ManualUnlockDraft, &'static str> {
    let details = input.details.filter(|text| !text.trim().is_empty());
    let ticket_url = input
        .ticket_url
        .map(|value| {
            official_ticket_url(value).ok_or(
                "Use an HTTPS RetroAchievements link with a positive ticket ID and no login information.",
            )
        })
        .transpose()?;
    let proof_urls = input
        .proof_urls
        .iter()
        .map(|value| {
            external_proof_url(value)
                .map(Into::into)
                .ok_or("Use an externally hosted HTTPS proof link without login information.")
        })
        .collect::<std::result::Result<Vec<String>, _>>()?;

    use MissingManualUnlockDetail as Missing;
    let missing_details = [
        input.mode.is_none().then_some(Missing::RequestedMode),
        input.cause.is_none().then_some(Missing::Cause),
        proof_urls.is_empty().then_some(Missing::ProofLinks),
        (matches!(input.cause, Some(ManualUnlockCause::BrokenAchievement)) && ticket_url.is_none())
            .then_some(Missing::BrokenAchievementTicket),
        (matches!(input.cause, Some(ManualUnlockCause::NetworkSync)) && details.is_none())
            .then_some(Missing::NetworkExplanation),
    ]
    .into_iter()
    .flatten()
    .collect();
    Ok(ManualUnlockDraft {
        title: "Manual Unlock Request",
        achievement_id: input.achievement_id,
        achievement_url: format!(
            "https://retroachievements.org/achievement/{}",
            input.achievement_id
        ),
        faq_url: FAQ,
        recipient_url: RECIPIENT,
        mode: input.mode,
        cause: input.cause,
        achievement_type: input.achievement_type,
        details: details.map(str::to_owned),
        ticket_url,
        proof_urls,
        missing_details,
    })
}

fn official_ticket_url(value: &str) -> Option<String> {
    let url = shared_https_url(value)?;
    if !matches!(
        url.host_str(),
        Some("retroachievements.org" | "www.retroachievements.org")
    ) || url.port().is_some()
    {
        return None;
    }
    let id = match url.path() {
        "/ticketmanager.php" => {
            let mut ids = url.query_pairs().filter(|(key, _)| key == "i");
            let (_, id) = ids.next()?;
            if ids.next().is_some() {
                return None;
            }
            positive_ticket_id(&id)?
        }
        path => positive_ticket_id(path.strip_prefix("/ticket/")?)?,
    };
    Some(format!("https://retroachievements.org/ticket/{id}"))
}

fn positive_ticket_id(value: &str) -> Option<NonZeroU32> {
    value
        .bytes()
        .all(|byte| byte.is_ascii_digit())
        .then(|| value.parse().ok())
        .flatten()
}

fn external_proof_url(value: &str) -> Option<Url> {
    let url = shared_https_url(value)?;
    let external = match url.host()? {
        Host::Domain(domain) => {
            let domain = domain.trim_end_matches('.');
            domain.contains('.')
                && !domain.ends_with(".localhost")
                && !domain.ends_with(".local")
                && domain != "home.arpa"
                && !domain.ends_with(".home.arpa")
        }
        Host::Ipv4(address) => external_ipv4(address),
        Host::Ipv6(address) => address.to_ipv4_mapped().map_or_else(
            || {
                !address.is_unspecified()
                    && !address.is_loopback()
                    && !address.is_unique_local()
                    && !address.is_unicast_link_local()
                    && !address.is_multicast()
            },
            external_ipv4,
        ),
    };
    external.then_some(url)
}

fn external_ipv4(address: Ipv4Addr) -> bool {
    !address.is_private()
        && !address.is_loopback()
        && !address.is_link_local()
        && !address.is_multicast()
        && !address.is_broadcast()
        && address.octets()[0] != 0
}

fn shared_https_url(value: &str) -> Option<Url> {
    if !value.starts_with("https://")
        || value
            .chars()
            .any(|character| character.is_control() || character.is_whitespace())
    {
        return None;
    }
    let url = Url::parse(value).ok()?;
    (url.has_host() && url.username().is_empty() && url.password().is_none()).then_some(url)
}

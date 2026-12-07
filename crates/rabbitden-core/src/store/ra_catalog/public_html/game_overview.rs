use super::super::{
    MAX_PUBLIC_HTML_BYTES, invalid, parse_capture_time, read_capture_file, valid_game_title,
};
use super::{Object, document_fields};
use crate::Result;
use jiff::Timestamp;
use serde::{Deserialize, Serialize, de::IgnoredAny};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    num::NonZeroU32,
    path::Path,
};

mod credits;
use credits::PageCredits;
mod set_achievements;
pub use credits::{RaPublicGameCredit, RaPublicGameCreditRole};
use set_achievements::LoadedGameSets;

use crate::{
    RaPublicAchievementGroups, RaPublicGameAdvisory, RaPublicGameAdvisoryKind,
    RaPublicGameSetMembership,
};

const EPILEPSY_WARNING_HUB_ID: u64 = 25577;

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaPublicGameCredits {
    pub source_url: String,
    pub credits: Vec<RaPublicGameCredit>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPublicGameOverview {
    pub game_id: u32,
    pub title: String,
    pub system_id: u32,
    pub system_name: String,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub genre: Option<String>,
    pub published_achievements: u32,
    pub source_url: String,
    pub captured_at: String,
    pub page_sha256: String,
    pub releases: Vec<RaPublicGameRelease>,
    pub selectable_sets: Vec<RaPublicGameSetMembership>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub advisories: Vec<RaPublicGameAdvisory>,
    /// Credits published for the parent game, including on a selected set page.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub contributor_credits: Vec<RaPublicGameCredit>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPublicGameSetOverview {
    #[serde(flatten)]
    pub game: RaPublicGameOverview,
    pub backing_game_id: u32,
    pub selected_set_id: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub published_achievement_ids: Option<Vec<NonZeroU32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub achievement_groups: Option<RaPublicAchievementGroups>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPublicGameRelease {
    #[serde(rename(deserialize = "id", serialize = "releaseId"))]
    pub release_id: u32,
    pub title: String,
    pub region: Option<String>,
    pub released_at: Option<String>,
    #[serde(rename(deserialize = "releasedAtGranularity", serialize = "releasePrecision"))]
    pub release_precision: Option<String>,
    #[serde(rename(deserialize = "isCanonicalGameTitle", serialize = "canonicalTitle"))]
    pub canonical_title: bool,
}

/// Read the default public game page without opening a workspace.
pub async fn inspect_ra_public_game_overview(
    path: impl AsRef<Path>,
    captured_at: &str,
) -> Result<RaPublicGameOverview> {
    Ok(
        read_game_page(path.as_ref(), captured_at, PageScope::Default)
            .await?
            .0,
    )
}

/// Read a selected set page and retain the parent, backing game and canonical set identities.
pub async fn inspect_ra_public_game_set_page(
    path: impl AsRef<Path>,
    captured_at: &str,
) -> Result<RaPublicGameSetOverview> {
    let (game, target) = read_game_page(path.as_ref(), captured_at, PageScope::SelectedSet).await?;
    let target = target.ok_or_else(|| invalid("The saved game page has no selected set"))?;
    Ok(RaPublicGameSetOverview {
        game,
        backing_game_id: target.backing_game_id,
        selected_set_id: target.set_id,
        published_achievement_ids: target.published_achievement_ids,
        achievement_groups: target.achievement_groups,
    })
}

/// Read credits from either canonical public page for the same parent game.
pub async fn inspect_ra_public_game_credits(
    path: impl AsRef<Path>,
    game_id: NonZeroU32,
) -> Result<RaPublicGameCredits> {
    let read_at = Timestamp::now().to_string();
    let (overview, _) = read_game_page(path.as_ref(), &read_at, PageScope::ParentGame).await?;
    if overview.game_id != game_id.get() {
        return Err(invalid(
            "Choose a saved RetroAchievements page for this game",
        ));
    }
    Ok(RaPublicGameCredits {
        source_url: overview.source_url,
        credits: overview.contributor_credits,
    })
}

enum PageScope {
    Default,
    SelectedSet,
    ParentGame,
}

struct SelectedSet {
    backing_game_id: u32,
    set_id: u32,
    published_achievement_ids: Option<Vec<NonZeroU32>>,
    achievement_groups: Option<RaPublicAchievementGroups>,
}

async fn read_game_page(
    path: &Path,
    captured_at: &str,
    scope: PageScope,
) -> Result<(RaPublicGameOverview, Option<SelectedSet>)> {
    let captured_at = format!("{:.9}", parse_capture_time(captured_at)?);
    let bytes = read_capture_file(
        path,
        MAX_PUBLIC_HTML_BYTES,
        "The saved game page exceeds 2 MiB",
    )
    .await?;
    let html = str::from_utf8(&bytes).map_err(|_| invalid("The saved game page must use UTF-8"))?;
    let fields = document_fields(html);
    if fields.ambiguous || fields.in_app_script {
        return Err(invalid(
            "The saved game page has incomplete or conflicting metadata",
        ));
    }
    let data = fields
        .app
        .as_deref()
        .ok_or_else(|| invalid("The saved page has no game data"))?;
    let Object(page): Object<Page> =
        serde_json::from_str(data).map_err(|_| invalid("Invalid game data in the saved page"))?;
    let Object(Props {
        auth,
        game: Object(game),
        backing_game: Object(backing),
        initial_view,
        is_viewing_published_achievements,
        target_achievement_set_id,
        selectable_game_achievement_sets,
        has_mature_content,
        hubs,
        aggregate_credits,
    }) = page.props;
    if auth.is_some() {
        return Err(invalid(
            "Save the RetroAchievements game page while signed out",
        ));
    }
    let route = format!("/game/{}", game.id);
    let canonical = format!("https://retroachievements.org{route}");
    if page.component != "game/[game]"
        || initial_view != "achievements"
        || !is_viewing_published_achievements
        || game.id == 0
        || game.system.0.id == 0
        || backing.id == 0
        || !valid_game_title(&game.title)
        || !valid_game_title(&game.system.0.name)
    {
        return Err(invalid(
            "The saved RetroAchievements game page has invalid game data",
        ));
    }
    let (source_url, mut selected) = match (scope, target_achievement_set_id) {
        (PageScope::Default | PageScope::ParentGame, None)
            if page.url == route
                && fields.matches_default_canonical(&canonical)
                && game.id == backing.id =>
        {
            (canonical, None)
        }
        (PageScope::Default, _) => {
            return Err(invalid("Save the default RetroAchievements game page"));
        }
        (PageScope::SelectedSet | PageScope::ParentGame, Some(set_id)) if set_id != 0 => {
            let expected_route = format!("{route}?set={set_id}");
            let source_url = format!("https://retroachievements.org{expected_route}");
            if page.url != expected_route
                || fields.canonical.as_deref() != Some(canonical.as_str())
                || fields.inertia_canonical.as_deref() != Some(source_url.as_str())
            {
                return Err(invalid(
                    "The saved game page has an inconsistent selected set URL",
                ));
            }
            (
                source_url,
                Some(SelectedSet {
                    backing_game_id: backing.id,
                    set_id,
                    published_achievement_ids: None,
                    achievement_groups: None,
                }),
            )
        }
        (PageScope::ParentGame, _) => {
            return Err(invalid("Choose a saved RetroAchievements game or set page"));
        }
        (PageScope::SelectedSet, _) => {
            return Err(invalid(
                "Save a RetroAchievements game page with a selected set",
            ));
        }
    };

    let [developer, publisher, genre] = [game.developer, game.publisher, game.genre]
        .map(|text| text.filter(|value| !value.trim().is_empty()));
    if [&developer, &publisher, &genre]
        .into_iter()
        .any(|text| !valid_optional_text(text.as_deref()))
    {
        return Err(invalid("The saved game page has invalid game metadata"));
    }

    let releases: Vec<_> = game
        .releases
        .into_iter()
        .map(|Object(release)| release)
        .collect();
    let mut release_ids = HashSet::with_capacity(releases.len());
    for release in &releases {
        if release.release_id == 0
            || !release_ids.insert(release.release_id)
            || !valid_game_title(&release.title)
            || !valid_optional_text(release.region.as_deref())
            || !valid_optional_text(release.release_precision.as_deref())
            || release
                .released_at
                .as_deref()
                .is_some_and(|date| date.parse::<Timestamp>().is_err())
        {
            return Err(invalid(
                "The saved game page has an invalid or repeated release",
            ));
        }
    }

    let mut relationships = HashSet::with_capacity(selectable_game_achievement_sets.len());
    let mut published_counts = HashMap::with_capacity(selectable_game_achievement_sets.len());
    let mut selectable_sets = Vec::with_capacity(selectable_game_achievement_sets.len());
    for Object(row) in selectable_game_achievement_sets {
        let Object(set) = row.achievement_set;
        if row.id == 0
            || set.id == 0
            || !relationships.insert(row.id)
            || !valid_game_title(&row.source_type)
            || !valid_optional_text(row.title.as_deref())
        {
            return Err(invalid(
                "The saved game page has an invalid or repeated set relationship",
            ));
        }
        if published_counts
            .insert(set.id, set.achievements_published)
            .is_some_and(|count| count != set.achievements_published)
        {
            return Err(invalid(
                "The saved game page has conflicting counts for one achievement set",
            ));
        }
        selectable_sets.push(RaPublicGameSetMembership {
            relationship_id: row.id,
            set_id: set.id,
            source_type: row.source_type,
            title: row.title,
            published_achievements: set.achievements_published,
        });
    }

    if let Some(target) = &mut selected {
        if !selectable_sets
            .iter()
            .any(|membership| membership.set_id == target.set_id)
        {
            return Err(invalid(
                "The selected set is missing from the saved game page",
            ));
        }
        if let Some(published) = game
            .game_achievement_sets
            .and_then(|sets| sets.published(target.set_id, &selectable_sets))
        {
            target.published_achievement_ids = Some(published.ids);
            target.achievement_groups = published.grouping;
        }
    }

    Ok((
        RaPublicGameOverview {
            game_id: game.id,
            title: game.title,
            system_id: game.system.0.id,
            system_name: game.system.0.name,
            developer,
            publisher,
            genre,
            published_achievements: game.achievements_published,
            source_url,
            captured_at,
            page_sha256: hex::encode(Sha256::digest(bytes)),
            releases,
            selectable_sets,
            advisories: game_advisories(game.id, backing.id, &has_mature_content, hubs.as_ref()),
            contributor_credits: aggregate_credits.map_or_else(Vec::new, PageCredits::into_credits),
        },
        selected,
    ))
}

fn game_advisories(
    parent_game_id: u32,
    backing_game_id: u32,
    has_mature_content: &Value,
    hubs: Option<&PageHubs>,
) -> Vec<RaPublicGameAdvisory> {
    let mut advisories = Vec::new();
    // RAWeb renders the mature flag for the backing game, and checks the parent game's hubs
    // for the photosensitivity warning. The signed-out hub list is filtered by view permission.
    if has_mature_content.as_bool() == Some(true) {
        advisories.push(RaPublicGameAdvisoryKind::MatureContent.for_game(backing_game_id));
    }
    if let Some(PageHubs::Entries(hubs)) = hubs
        && hubs.iter().any(|hub| {
            matches!(hub, PageHub::Identified(Object(hub)) if hub.id == EPILEPSY_WARNING_HUB_ID)
        })
    {
        advisories.push(RaPublicGameAdvisoryKind::PhotosensitiveEpilepsyWarning.for_game(parent_game_id));
    }
    advisories
}

fn valid_optional_text(value: Option<&str>) -> bool {
    value.is_none_or(valid_game_title)
}

#[derive(Deserialize)]
struct Page {
    component: String,
    url: String,
    props: Object<Props>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Props {
    auth: Option<IgnoredAny>,
    game: Object<Game>,
    backing_game: Object<BackingGame>,
    initial_view: String,
    is_viewing_published_achievements: bool,
    target_achievement_set_id: Option<u32>,
    selectable_game_achievement_sets: Vec<Object<Relationship>>,
    #[serde(default)]
    has_mature_content: Value,
    hubs: Option<PageHubs>,
    aggregate_credits: Option<PageCredits>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum PageHubs {
    Entries(Vec<PageHub>),
    Unavailable(IgnoredAny),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum PageHub {
    Identified(Object<PageHubId>),
    Unavailable(IgnoredAny),
}

#[derive(Deserialize)]
struct PageHubId {
    id: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Game {
    id: u32,
    title: String,
    system: Object<System>,
    developer: Option<String>,
    publisher: Option<String>,
    genre: Option<String>,
    achievements_published: u32,
    releases: Vec<Object<RaPublicGameRelease>>,
    game_achievement_sets: Option<LoadedGameSets>,
}

#[derive(Deserialize)]
struct BackingGame {
    id: u32,
}

#[derive(Deserialize)]
struct System {
    id: u32,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Relationship {
    id: u32,
    #[serde(rename = "type")]
    source_type: String,
    title: Option<String>,
    achievement_set: Object<AchievementSet>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AchievementSet {
    id: u32,
    achievements_published: u32,
}

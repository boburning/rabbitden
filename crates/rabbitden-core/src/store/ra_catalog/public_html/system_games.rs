use super::super::{
    MAX_PUBLIC_HTML_BYTES, RaPublicSystemCatalogPage, RaPublicSystemGame, invalid,
    parse_capture_time, read_capture_file, valid_game_title,
};
use super::{Object, document_fields};
use crate::Result;
use serde::{Deserialize, Deserializer, Serialize, de::IgnoredAny};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
};

const GAME_PAGE_SIZE_LIMIT: u32 = 100;
const CATALOG_PAGE_LIMIT: usize = 32;
const ALL_GAMES_FILTER: &str = "filter%5BachievementsPublished%5D=either";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPublicSystemGamePage {
    pub system_id: u32,
    pub system_name: String,
    pub source_url: String,
    pub captured_at: String,
    pub page_sha256: String,
    pub current_page: u32,
    pub page_size: u32,
    pub last_page: u32,
    pub displayed_total: u32,
    pub unfiltered_total: Option<u32>,
    pub games: Vec<RaPublicSystemGame>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPublicSystemGameCatalog {
    pub scope: RaPublicSystemCatalogScope,
    pub system_id: u32,
    pub system_name: String,
    pub source_url: String,
    pub captured_at: String,
    pub page_size: u32,
    pub displayed_total: u32,
    pub unfiltered_total: Option<u32>,
    pub pages: Vec<RaPublicSystemCatalogPage>,
    pub games: Vec<RaPublicSystemGame>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RaPublicSystemCatalogScope {
    Published,
    AllGames,
}

struct ParsedPage {
    default_url: String,
    report: RaPublicSystemGamePage,
}

impl ParsedPage {
    fn same_scope(&self, reference: &Self) -> bool {
        self.default_url == reference.default_url
            && self.report.system_id == reference.report.system_id
            && self.report.system_name == reference.report.system_name
            && self.report.page_size == reference.report.page_size
            && self.report.last_page == reference.report.last_page
            && self.report.displayed_total == reference.report.displayed_total
            && self.report.unfiltered_total == reference.report.unfiltered_total
    }
}

/// Read the default first page without opening or changing a workspace.
pub async fn inspect_ra_public_system_game_page(
    path: impl AsRef<Path>,
    captured_at: &str,
) -> Result<RaPublicSystemGamePage> {
    let time = format!("{:.9}", parse_capture_time(captured_at)?);
    Ok(read_page(path.as_ref(), &time, PageScope::FirstPage)
        .await?
        .report)
}

/// Assemble every saved page in the chosen public system catalog scope.
pub async fn inspect_ra_public_system_game_catalog(
    paths: &[PathBuf],
    captured_at: &str,
    scope: RaPublicSystemCatalogScope,
) -> Result<RaPublicSystemGameCatalog> {
    if !(1..=CATALOG_PAGE_LIMIT).contains(&paths.len()) {
        return Err(invalid(
            "Choose 1 to 32 saved pages from one system Games catalog",
        ));
    }
    let mut validator = PublicCatalogValidator::new(paths.len(), captured_at, scope)?;
    let mut rows = BTreeMap::new();
    for path in paths {
        let (number, games) = validator.read(path).await?;
        rows.insert(number, games);
    }
    let mut catalog = validator.finish()?;
    let mut seen = HashSet::with_capacity(catalog.displayed_total as usize);
    for game in rows.into_values().flatten() {
        if !seen.insert(game.game_id) {
            return Err(invalid(
                "The saved system Games catalog repeats a game across pages",
            ));
        }
        catalog.games.push(game);
    }
    if catalog.games.len() != catalog.displayed_total as usize {
        return Err(invalid(
            "The saved system Games catalog has an inconsistent game count",
        ));
    }
    Ok(catalog)
}

/// Check the source and completeness while the caller consumes each page's rows.
pub(in crate::store) struct PublicCatalogValidator {
    page_count: usize,
    captured_at: String,
    scope: RaPublicSystemCatalogScope,
    reference: Option<ParsedPage>,
    pages: BTreeMap<u32, RaPublicSystemCatalogPage>,
}

impl PublicCatalogValidator {
    pub(in crate::store) fn new(
        page_count: usize,
        captured_at: &str,
        scope: RaPublicSystemCatalogScope,
    ) -> Result<Self> {
        if page_count == 0 {
            return Err(invalid(
                "Choose all saved pages from one system Games catalog",
            ));
        }
        Ok(Self {
            page_count,
            captured_at: format!("{:.9}", parse_capture_time(captured_at)?),
            scope,
            reference: None,
            pages: BTreeMap::new(),
        })
    }

    pub(in crate::store) async fn read(
        &mut self,
        path: &Path,
    ) -> Result<(u32, Vec<RaPublicSystemGame>)> {
        let mut page = read_page(path, &self.captured_at, PageScope::Catalog(self.scope)).await?;
        let number = page.report.current_page;
        if page.report.last_page as usize != self.page_count
            || self
                .reference
                .as_ref()
                .is_some_and(|first| !page.same_scope(first))
            || self.pages.contains_key(&number)
        {
            return Err(invalid(
                "Choose one of each page from the same displayed system Games catalog",
            ));
        }
        self.pages.insert(
            number,
            RaPublicSystemCatalogPage {
                page: number,
                source_url: page.report.source_url.clone(),
                page_sha256: page.report.page_sha256.clone(),
            },
        );
        let games = std::mem::take(&mut page.report.games);
        if self.reference.is_none() {
            self.reference = Some(page);
        }
        Ok((number, games))
    }

    pub(in crate::store) fn finish(self) -> Result<RaPublicSystemGameCatalog> {
        let reference = self
            .reference
            .filter(|_| self.pages.len() == self.page_count)
            .ok_or_else(|| {
                invalid("Choose one of each page from the same displayed system Games catalog")
            })?;
        let source_url = match self.scope {
            RaPublicSystemCatalogScope::Published => reference.default_url,
            RaPublicSystemCatalogScope::AllGames => {
                format!("{}?{ALL_GAMES_FILTER}", reference.default_url)
            }
        };
        Ok(RaPublicSystemGameCatalog {
            scope: self.scope,
            system_id: reference.report.system_id,
            system_name: reference.report.system_name,
            source_url,
            captured_at: self.captured_at,
            page_size: reference.report.page_size,
            displayed_total: reference.report.displayed_total,
            unfiltered_total: reference.report.unfiltered_total,
            pages: self.pages.into_values().collect(),
            games: Vec::new(),
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PageScope {
    FirstPage,
    Catalog(RaPublicSystemCatalogScope),
}

async fn read_page(path: &Path, captured_at: &str, scope: PageScope) -> Result<ParsedPage> {
    let bytes = read_capture_file(
        path,
        MAX_PUBLIC_HTML_BYTES,
        "The saved system Games page exceeds 2 MiB",
    )
    .await?;
    let html = str::from_utf8(&bytes)
        .map_err(|_| invalid("The saved system Games page must use UTF-8"))?;
    let fields = document_fields(html);
    if fields.ambiguous || fields.in_app_script {
        return Err(invalid(
            "The saved system Games page has incomplete or conflicting metadata",
        ));
    }
    let data = fields
        .app
        .as_deref()
        .ok_or_else(|| invalid("The saved page has no system Games data"))?;
    let Object(page): Object<Page> = serde_json::from_str(data)
        .map_err(|_| invalid("Invalid game data in the saved system Games page"))?;
    let Object(Props {
        auth,
        system: Object(system),
        paginated_game_list_entries: Object(listing),
        persisted_view_preferences,
        default_desktop_page_size,
    }) = page.props;
    let (route, query) = page
        .url
        .split_once('?')
        .map_or((page.url.as_str(), None), |(route, query)| {
            (route, Some(query))
        });
    let default_url = format!("https://retroachievements.org{route}");
    let source_url = format!("https://retroachievements.org{}", page.url);
    let all_games = scope == PageScope::Catalog(RaPublicSystemCatalogScope::AllGames);
    let published_catalog = scope == PageScope::Catalog(RaPublicSystemCatalogScope::Published);
    if matches!(scope, PageScope::Catalog(_)) && auth.is_some() {
        return Err(invalid("Save the system Games pages while signed out"));
    }
    if matches!(scope, PageScope::Catalog(_))
        && (persisted_view_preferences.is_some()
            || default_desktop_page_size.is_some_and(|size| size != listing.per_page))
    {
        return Err(invalid(
            "Use the default page size and no saved view preferences",
        ));
    }
    let requested_page = match (scope, query) {
        (
            PageScope::FirstPage | PageScope::Catalog(RaPublicSystemCatalogScope::Published),
            None,
        ) if fields.matches_default_canonical(&default_url) => Some(1),
        (PageScope::Catalog(scope), Some(query))
            if fields.canonical.as_deref() == Some(default_url.as_str())
                && fields.inertia_canonical.as_deref() == Some(source_url.as_str()) =>
        {
            match scope {
                RaPublicSystemCatalogScope::Published => numbered_page(query),
                RaPublicSystemCatalogScope::AllGames => all_games_page(query),
            }
        }
        _ => None,
    };
    if page.component != "system/games"
        || requested_page != Some(listing.current_page)
        || !system_route(route, system.id)
        || !valid_game_title(&system.name)
    {
        return Err(invalid(
            "Choose a saved RetroAchievements system Games page in the requested scope",
        ));
    }
    if !(1..=listing.last_page).contains(&listing.current_page)
        || !(1..=GAME_PAGE_SIZE_LIMIT).contains(&listing.per_page)
        || listing
            .unfiltered_total
            .is_some_and(|total| listing.total > total)
        || all_games && listing.unfiltered_total != Some(listing.total)
        || listing.last_page != listing.total.div_ceil(listing.per_page).max(1)
    {
        return Err(invalid(
            "The saved system Games page has inconsistent page counts",
        ));
    }
    let offset = (listing.current_page - 1) * listing.per_page;
    let expected_items = (listing.total - offset).min(listing.per_page) as usize;
    if listing.items.len() != expected_items {
        return Err(invalid(
            "The saved system Games page has an inconsistent game count",
        ));
    }
    if let Some(Object(links)) = &listing.links
        && !links.match_page(&default_url, listing.current_page, listing.last_page)
    {
        return Err(invalid(
            "The saved system Games page has inconsistent pagination links",
        ));
    }

    let mut ids = HashSet::with_capacity(listing.items.len());
    let mut games = Vec::with_capacity(listing.items.len());
    for Object(Row { game: Object(game) }) in listing.items {
        if game.id == 0
            || game.system.0.id != system.id
            || game.system.0.name.is_some_and(|name| name != system.name)
            || published_catalog && game.achievements_published == 0
            || !valid_game_title(&game.title)
            || !ids.insert(game.id)
        {
            return Err(invalid(
                "The saved system Games page has an invalid or duplicate game",
            ));
        }
        games.push(RaPublicSystemGame {
            game_id: game.id,
            title: game.title,
            published_achievements: game.achievements_published,
            hashes_page_url: super::super::source_url(i64::from(game.id)),
            game_icon_path: game_icon_path(game.badge_url.as_deref()).map(str::to_owned),
        });
    }
    Ok(ParsedPage {
        default_url,
        report: RaPublicSystemGamePage {
            system_id: system.id,
            system_name: system.name,
            source_url,
            captured_at: captured_at.to_owned(),
            page_sha256: hex::encode(Sha256::digest(bytes)),
            current_page: listing.current_page,
            page_size: listing.per_page,
            last_page: listing.last_page,
            displayed_total: listing.total,
            unfiltered_total: listing.unfiltered_total,
            games,
        },
    })
}

fn all_games_page(query: &str) -> Option<u32> {
    if query == ALL_GAMES_FILTER {
        return Some(1);
    }
    let (first, second) = query.split_once('&')?;
    match (first, second) {
        (ALL_GAMES_FILTER, page) | (page, ALL_GAMES_FILTER) => numbered_page(page),
        _ => None,
    }
}

fn numbered_page(query: &str) -> Option<u32> {
    let value = query.strip_prefix("page%5Bnumber%5D=")?;
    let number: u32 = value.parse().ok()?;
    (number > 0 && value == number.to_string()).then_some(number)
}

fn system_route(url: &str, system_id: u32) -> bool {
    let Some((id, slug)) = url
        .strip_prefix("/system/")
        .and_then(|path| path.strip_suffix("/games"))
        .and_then(|identifier| identifier.split_once('-'))
    else {
        return false;
    };
    system_id > 0
        && id == system_id.to_string()
        && (1..=96).contains(&slug.len())
        && !slug.starts_with('-')
        && !slug.ends_with('-')
        && slug
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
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
    system: Object<System>,
    paginated_game_list_entries: Object<Listing>,
    persisted_view_preferences: Option<IgnoredAny>,
    default_desktop_page_size: Option<u32>,
}

#[derive(Deserialize)]
struct System {
    id: u32,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Listing {
    current_page: u32,
    last_page: u32,
    per_page: u32,
    total: u32,
    unfiltered_total: Option<u32>,
    items: Vec<Object<Row>>,
    links: Option<Object<PaginationLinks>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PaginationLinks {
    first_page_url: Option<String>,
    last_page_url: Option<String>,
    #[serde(default, deserialize_with = "present_link")]
    previous_page_url: Option<Option<String>>,
    #[serde(default, deserialize_with = "present_link")]
    next_page_url: Option<Option<String>>,
}

fn present_link<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<Option<String>>, D::Error> {
    Option::deserialize(deserializer).map(Some)
}

impl PaginationLinks {
    fn match_page(&self, canonical: &str, page: u32, last_page: u32) -> bool {
        let url = |page| format!("{canonical}?page={page}");
        self.first_page_url
            .as_ref()
            .is_none_or(|first| *first == url(1))
            && self
                .last_page_url
                .as_ref()
                .is_none_or(|last| *last == url(last_page))
            && self
                .previous_page_url
                .as_ref()
                .is_none_or(|previous| *previous == (page > 1).then(|| url(page - 1)))
            && self
                .next_page_url
                .as_ref()
                .is_none_or(|next| *next == (page < last_page).then(|| url(page + 1)))
    }
}

#[derive(Deserialize)]
struct Row {
    game: Object<Game>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Game {
    id: u32,
    title: String,
    achievements_published: u32,
    system: Object<RowSystem>,
    #[serde(default, deserialize_with = "optional_badge_url")]
    badge_url: Option<String>,
}

fn optional_badge_url<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<String>, D::Error> {
    let value = Box::<serde_json::value::RawValue>::deserialize(deserializer)?;
    Ok(serde_json::from_str(value.get()).ok())
}

fn game_icon_path(value: Option<&str>) -> Option<&str> {
    let path = value?.strip_prefix("https://media.retroachievements.org")?;
    let asset = path.strip_prefix("/Images/")?.strip_suffix(".png")?;
    ((1..=12).contains(&asset.len()) && asset.bytes().all(|byte| byte.is_ascii_digit()))
        .then_some(path)
}

#[derive(Deserialize)]
struct RowSystem {
    id: u32,
    name: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::{Game, Object, game_icon_path};

    #[test]
    fn accepts_only_official_game_icon_paths() {
        let valid = "https://media.retroachievements.org/Images/058804.png";
        assert_eq!(game_icon_path(Some(valid)), Some("/Images/058804.png"));
        assert_eq!(game_icon_path(None), None);
        for invalid in [
            "http://media.retroachievements.org/Images/058804.png",
            "https://media.retroachievements.org.example.net/Images/058804.png",
            "https://media.retroachievements.org:443/Images/058804.png",
            "https://media.retroachievements.org/Badge/058804.png",
            "https://media.retroachievements.org/Images/%2e%2e/058804.png",
            "https://media.retroachievements.org/Images/058804.png?other=1",
            "https://media.retroachievements.org/Images/058804.png#other",
            "https://media.retroachievements.org/Images/058804.svg",
        ] {
            assert_eq!(game_icon_path(Some(invalid)), None, "{invalid}");
        }
    }

    #[test]
    fn ignores_non_string_badges_without_rejecting_the_game() {
        for (badge, expected) in [
            ("null", None),
            ("1e400", None),
            (r#"{"filename":1e400}"#, None),
            (r#"[1e400]"#, None),
            (
                r#""https:\/\/media.retroachievements.org\/Images\/058804.png""#,
                Some("/Images/058804.png"),
            ),
        ] {
            let json = format!(
                r#"{{"id":1,"title":"One","achievementsPublished":0,"system":{{"id":4}},"badgeUrl":{badge}}}"#
            );
            let Object(game): Object<Game> = serde_json::from_str(&json).unwrap();
            assert_eq!(game.id, 1);
            assert_eq!(
                game_icon_path(game.badge_url.as_deref()),
                expected,
                "{badge}"
            );
        }
    }
}

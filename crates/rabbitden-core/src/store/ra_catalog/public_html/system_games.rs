use super::super::{
    MAX_PUBLIC_HTML_BYTES, invalid, parse_capture_time, read_capture_file, source_url,
    valid_game_title,
};
use super::{Object, document_fields};
use crate::Result;
use serde::{Deserialize, Deserializer, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, path::Path};

const GAME_PAGE_SIZE_LIMIT: u32 = 100;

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
pub struct RaPublicSystemGame {
    pub game_id: u32,
    pub title: String,
    pub published_achievements: u32,
    pub hashes_page_url: String,
}

/// Read the default first page without opening or changing a workspace.
pub async fn inspect_ra_public_system_game_page(
    path: impl AsRef<Path>,
    captured_at: &str,
) -> Result<RaPublicSystemGamePage> {
    let time = parse_capture_time(captured_at)?;
    let bytes = read_capture_file(
        path.as_ref(),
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
        .ok_or_else(|| invalid("The saved page has no system Games data"))?;
    let Object(page): Object<Page> = serde_json::from_str(&data)
        .map_err(|_| invalid("Invalid game data in the saved system Games page"))?;
    let Object(Props {
        system: Object(system),
        paginated_game_list_entries: Object(listing),
    }) = page.props;
    let canonical = format!("https://retroachievements.org{}", page.url);
    if page.component != "system/games"
        || fields.canonical.as_deref() != Some(canonical.as_str())
        || !system_route(&page.url, system.id)
        || !valid_game_title(&system.name)
    {
        return Err(invalid(
            "Save the default RetroAchievements system Games page",
        ));
    }
    if listing.current_page != 1
        || !(1..=GAME_PAGE_SIZE_LIMIT).contains(&listing.per_page)
        || listing
            .unfiltered_total
            .is_some_and(|total| listing.total > total)
        || listing.last_page != listing.total.div_ceil(listing.per_page).max(1)
        || listing.items.len() != listing.total.min(listing.per_page) as usize
    {
        return Err(invalid(
            "The saved system Games page has inconsistent first-page counts",
        ));
    }
    if let Some(Object(links)) = &listing.links
        && !links.match_first_page(&canonical, listing.last_page)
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
            hashes_page_url: source_url(i64::from(game.id)),
        });
    }
    Ok(RaPublicSystemGamePage {
        system_id: system.id,
        system_name: system.name,
        source_url: canonical,
        captured_at: format!("{time:.9}"),
        page_sha256: hex::encode(Sha256::digest(bytes)),
        current_page: listing.current_page,
        page_size: listing.per_page,
        last_page: listing.last_page,
        displayed_total: listing.total,
        unfiltered_total: listing.unfiltered_total,
        games,
    })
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
    system: Object<System>,
    paginated_game_list_entries: Object<Listing>,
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
    previous_page_url: Option<String>,
    #[serde(default, deserialize_with = "present_link")]
    next_page_url: Option<Option<String>>,
}

fn present_link<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<Option<String>>, D::Error> {
    Option::deserialize(deserializer).map(Some)
}

impl PaginationLinks {
    fn match_first_page(&self, canonical: &str, last_page: u32) -> bool {
        let url = |page| format!("{canonical}?page={page}");
        self.first_page_url
            .as_ref()
            .is_none_or(|first| *first == url(1))
            && self
                .last_page_url
                .as_ref()
                .is_none_or(|last| *last == url(last_page))
            && self.previous_page_url.is_none()
            && self
                .next_page_url
                .as_ref()
                .is_none_or(|next| *next == (last_page > 1).then(|| url(2)))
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
}

#[derive(Deserialize)]
struct RowSystem {
    id: u32,
    name: Option<String>,
}

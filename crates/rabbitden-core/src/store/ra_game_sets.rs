use super::ra_catalog::{
    RaCatalogSourceKind, invalid, parse_capture_time, read_capture, require_capture_advances,
    valid_game_title,
};
use crate::{Error, Library, Result};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::SqliteConnection;
use std::{collections::BTreeSet, path::Path};
#[cfg(feature = "ra-web-api")]
use {
    super::ra_catalog::MAX_CAPTURE_BYTES,
    crate::{
        LibraryLocation, RaWebApiFailure, ra_credentials::RaCredentialStore, ra_web_api::RaWebApi,
    },
};

const MAX_SETS: usize = 64;
const SET_RESOURCE: &str = "achievement-sets";

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RaSetKind {
    Base,
    Bonus,
    Challenge,
    Specialty,
    Exclusive,
    PlannedBonus,
    PlannedChallenge,
    PlannedSpecialty,
}

impl RaSetKind {
    pub(super) fn from_source(value: &str) -> Option<Self> {
        match value {
            "core" => Some(Self::Base),
            "bonus" => Some(Self::Bonus),
            "challenge" => Some(Self::Challenge),
            "specialty" => Some(Self::Specialty),
            "exclusive" => Some(Self::Exclusive),
            "will_be_bonus" => Some(Self::PlannedBonus),
            "will_be_challenge" => Some(Self::PlannedChallenge),
            "will_be_specialty" => Some(Self::PlannedSpecialty),
            _ => None,
        }
    }

    fn source_name(self) -> &'static str {
        match self {
            Self::Base => "core",
            Self::Bonus => "bonus",
            Self::Challenge => "challenge",
            Self::Specialty => "specialty",
            Self::Exclusive => "exclusive",
            Self::PlannedBonus => "will_be_bonus",
            Self::PlannedChallenge => "will_be_challenge",
            Self::PlannedSpecialty => "will_be_specialty",
        }
    }
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaGameSet {
    pub set_id: u32,
    pub kind: RaSetKind,
    pub title: Option<String>,
    pub published_achievements: u32,
    pub updated_at: Option<String>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaGameSets {
    pub game_id: u32,
    pub source_url: String,
    pub captured_at: String,
    pub capture_sha256: String,
    pub source_kind: RaCatalogSourceKind,
    pub sets: Vec<RaGameSet>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Capture {
    format_version: u32,
    game_id: u32,
    status_code: u16,
    source_url: String,
    captured_at: String,
    response: GameDocument,
}

#[derive(Deserialize)]
struct GameDocument {
    data: GameResource,
    #[serde(default)]
    included: Vec<SetResource>,
    #[serde(flatten)]
    _pagination: Unpaged,
}

#[derive(Deserialize)]
struct GameResource {
    #[serde(rename = "type")]
    resource_type: String,
    id: String,
    relationships: GameRelationships,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GameRelationships {
    achievement_sets: SetRelationship,
}

#[derive(Deserialize)]
struct SetRelationship {
    data: Vec<SetLink>,
    #[serde(flatten)]
    _pagination: Unpaged,
}

// Typed fields reject duplicate members before a partial catalog can be published.
#[derive(Deserialize)]
struct Unpaged {
    #[serde(default, rename = "links")]
    _links: UnpagedLinks,
    #[serde(default, rename = "meta")]
    _meta: UnpagedMeta,
}

#[derive(Default, Deserialize)]
struct UnpagedLinks {
    #[serde(default, rename = "first")]
    _first: (),
    #[serde(default, rename = "last")]
    _last: (),
    #[serde(default, rename = "prev")]
    _prev: (),
    #[serde(default, rename = "next")]
    _next: (),
}

#[derive(Default, Deserialize)]
struct UnpagedMeta {
    #[serde(default, rename = "page", deserialize_with = "reject_page")]
    _page: (),
}

fn reject_page<'de, D: serde::Deserializer<'de>>(_: D) -> std::result::Result<(), D::Error> {
    Err(serde::de::Error::custom(
        "Expected an unpaged achievement-set response",
    ))
}

#[derive(Deserialize)]
struct SetLink {
    #[serde(rename = "type")]
    resource_type: String,
    id: String,
}

impl SetLink {
    fn id(&self) -> Result<u32> {
        if self.resource_type != SET_RESOURCE {
            return Err(invalid(
                "Expected a RetroAchievements achievement set resource",
            ));
        }
        self.id
            .parse::<u32>()
            .ok()
            .filter(|id| *id != 0 && id.to_string() == self.id)
            .ok_or_else(|| invalid("Expected a positive RetroAchievements achievement set ID"))
    }
}

#[derive(Deserialize)]
struct SetResource {
    #[serde(flatten)]
    link: SetLink,
    attributes: SetAttributes,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SetAttributes {
    #[serde(deserialize_with = "Option::deserialize")]
    title: Option<String>,
    achievements_published: u32,
    #[serde(deserialize_with = "Option::deserialize")]
    updated_at: Option<String>,
    types: Vec<GameSetType>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GameSetType {
    game_id: u32,
    #[serde(rename = "type")]
    source_type: String,
}

#[cfg(feature = "ra-web-api")]
impl LibraryLocation {
    /// Refresh one game's set catalog with the workspace's device-local Web API key.
    pub async fn refresh_ra_game_sets(&self, api: &RaWebApi, game_id: u32) -> Result<RaGameSets> {
        validate_game_id(game_id)?;
        let key = RaCredentialStore::for_workspace(self)?
            .load_web_api_key()
            .await?;
        let key = std::str::from_utf8(&key)
            .map_err(|_| Error::InvalidCredentialInput("Replace the locally stored Web API key"))?;
        self.open()
            .await?
            .request_game_sets(game_id, api, &source_url(game_id), key)
            .await
    }
}

impl Library {
    /// Import a single complete capture of game-scoped achievement sets.
    pub async fn import_ra_game_sets(&self, path: impl AsRef<Path>) -> Result<RaGameSets> {
        let bytes = read_capture(path.as_ref()).await?;
        let (snapshot, captured) = parse_capture(&bytes)?;
        self.publish_game_sets(snapshot, captured).await
    }

    #[cfg(feature = "ra-web-api")]
    async fn request_game_sets(
        &self,
        game_id: u32,
        api: &RaWebApi,
        url: &str,
        key: &str,
    ) -> Result<RaGameSets> {
        let started = Timestamp::now();
        let bytes = api.get_v2(url, key, MAX_CAPTURE_BYTES).await?;
        let document =
            serde_json::from_slice(&bytes).map_err(|_| RaWebApiFailure::InvalidResponse)?;
        if !response_shape(&document) {
            return Err(RaWebApiFailure::InvalidResponse.into());
        }
        let response =
            serde_json::from_slice(&bytes).map_err(|_| RaWebApiFailure::InvalidResponse)?;
        let snapshot = game_sets_snapshot(
            game_id,
            started,
            RaCatalogSourceKind::WebApi,
            &bytes,
            response,
        )
        .map_err(|_| RaWebApiFailure::InvalidResponse)?;
        if snapshot.sets.iter().any(|set| {
            [set.title.as_deref(), set.updated_at.as_deref()]
                .into_iter()
                .flatten()
                .any(|text| {
                    text.as_bytes()
                        .windows(key.len())
                        .any(|part| part.eq_ignore_ascii_case(key.as_bytes()))
                })
        }) {
            return Err(RaWebApiFailure::InvalidResponse.into());
        }
        self.publish_game_sets(snapshot, started).await
    }

    async fn publish_game_sets(
        &self,
        snapshot: RaGameSets,
        captured: Timestamp,
    ) -> Result<RaGameSets> {
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let game_id = i64::from(snapshot.game_id);
        let source_kind = snapshot.source_kind.name();
        let previous = sqlx::query!(
            "SELECT captured_at, capture_sha256, source_kind FROM ra_game_set_captures WHERE game_id = ?",
            game_id
        )
        .fetch_optional(&mut *write)
        .await?;
        if let Some(previous) = previous {
            if snapshot.source_kind == RaCatalogSourceKind::OfflineCapture
                && previous.source_kind == source_kind
                && previous.capture_sha256 == snapshot.capture_sha256
            {
                write.commit().await?;
                return Ok(snapshot);
            }
            require_capture_advances(&previous.captured_at, captured)?;
        }
        sqlx::query!(
            "DELETE FROM ra_game_set_captures WHERE game_id = ?",
            game_id
        )
        .execute(&mut *write)
        .await?;
        let set_count = snapshot.sets.len() as i64;
        sqlx::query!(
            "INSERT INTO ra_game_set_captures (game_id, captured_at, capture_sha256, set_count, source_kind) VALUES (?, ?, ?, ?, ?)",
            game_id, snapshot.captured_at, snapshot.capture_sha256, set_count, source_kind
        ).execute(&mut *write).await?;
        for set in &snapshot.sets {
            let source_type = set.kind.source_name();
            sqlx::query!(
                "INSERT INTO ra_game_sets (game_id, set_id, source_type, title, published_achievements, updated_at)
                 VALUES (?, ?, ?, ?, ?, ?)",
                game_id, set.set_id, source_type, set.title, set.published_achievements, set.updated_at
            ).execute(&mut *write).await?;
        }
        write.commit().await?;
        Ok(snapshot)
    }

    /// Read the last complete catalog capture for one game.
    pub async fn ra_game_sets(&self, game_id: u32) -> Result<Option<RaGameSets>> {
        validate_game_id(game_id)?;
        let mut read = self.pool.begin().await?;
        let catalog = read_game_sets(&mut read, game_id).await?;
        read.commit().await?;
        Ok(catalog)
    }
}

/// Read a catalog using the caller's workspace snapshot.
pub(super) async fn read_game_sets(
    read: &mut SqliteConnection,
    game_id: u32,
) -> Result<Option<RaGameSets>> {
    let stored_game_id = i64::from(game_id);
    let capture = sqlx::query!(
            "SELECT captured_at, capture_sha256, set_count, source_kind FROM ra_game_set_captures WHERE game_id = ?",
            stored_game_id
        ).fetch_optional(&mut *read).await?;
    let Some(capture) = capture else {
        return Ok(None);
    };
    let rows = sqlx::query!(
        "SELECT set_id, source_type, title, published_achievements, updated_at
             FROM ra_game_sets WHERE game_id = ? ORDER BY set_id LIMIT 65",
        stored_game_id
    )
    .fetch_all(&mut *read)
    .await?;
    let invalid =
        || Error::InvalidStoredValue("Invalid saved RetroAchievements game set catalog".into());
    if rows.len() > MAX_SETS
        || capture.set_count != rows.len() as i64
        || capture.captured_at.parse::<Timestamp>().is_err()
        || capture.capture_sha256.len() != 64
        || !capture
            .capture_sha256
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(invalid());
    }
    let mut sets = Vec::with_capacity(rows.len());
    for row in rows {
        let set_id = u32::try_from(row.set_id).map_err(|_| invalid())?;
        if set_id == 0 || !valid_set_details(row.title.as_deref(), row.updated_at.as_deref()) {
            return Err(invalid());
        }
        sets.push(RaGameSet {
            set_id,
            kind: RaSetKind::from_source(&row.source_type).ok_or_else(invalid)?,
            title: row.title,
            published_achievements: u32::try_from(row.published_achievements)
                .map_err(|_| invalid())?,
            updated_at: row.updated_at,
        });
    }
    Ok(Some(RaGameSets {
        game_id,
        source_url: source_url(game_id),
        captured_at: capture.captured_at,
        capture_sha256: capture.capture_sha256,
        source_kind: RaCatalogSourceKind::from_stored(&capture.source_kind)?,
        sets,
    }))
}

fn validate_game_id(game_id: u32) -> Result<()> {
    if game_id == 0 {
        return Err(invalid("Choose a positive RetroAchievements game ID"));
    }
    Ok(())
}

fn source_url(game_id: u32) -> String {
    format!("https://retroachievements.org/api/v2/games/{game_id}?include=achievementSets")
}

fn valid_set_details(title: Option<&str>, updated_at: Option<&str>) -> bool {
    title.is_none_or(valid_game_title)
        && updated_at.is_none_or(|date| date.parse::<Timestamp>().is_ok())
}

fn response_shape(response: &Value) -> bool {
    let Some(relationship) = response.pointer("/data/relationships/achievementSets") else {
        return false;
    };
    let object_array = |value: &Value| {
        value
            .as_array()
            .is_some_and(|rows| rows.iter().all(Value::is_object))
    };
    let pagination_objects = |scope: &Value| {
        ["links", "meta"]
            .iter()
            .all(|name| scope.get(name).is_none_or(Value::is_object))
    };
    response.get("errors").is_none()
        && pagination_objects(response)
        && pagination_objects(relationship)
        && relationship.get("data").is_some_and(object_array)
        && response.get("included").is_none_or(|included| {
            included.as_array().is_some_and(|sets| {
                sets.iter()
                    .all(|set| set.pointer("/attributes/types").is_some_and(object_array))
            })
        })
}

fn parse_capture(bytes: &[u8]) -> Result<(RaGameSets, Timestamp)> {
    let document: Value = serde_json::from_slice(bytes)
        .map_err(|_| invalid("Invalid achievement-set capture JSON"))?;
    if !document.get("response").is_some_and(response_shape) {
        return Err(invalid(
            "Expected an unpaged achievement-set response with linkage and included resources",
        ));
    }
    let capture: Capture = serde_json::from_slice(bytes)
        .map_err(|_| invalid("Invalid achievement-set capture JSON"))?;
    let game_id = capture.game_id;
    if capture.format_version != 1
        || game_id == 0
        || capture.status_code != 200
        || capture.source_url != source_url(game_id)
    {
        return Err(invalid(
            "Choose a complete RetroAchievements V2 achievement-set response for the stated game",
        ));
    }
    let captured = parse_capture_time(&capture.captured_at)?;
    let snapshot = game_sets_snapshot(
        game_id,
        captured,
        RaCatalogSourceKind::OfflineCapture,
        bytes,
        capture.response,
    )?;
    Ok((snapshot, captured))
}

fn game_sets_snapshot(
    game_id: u32,
    captured: Timestamp,
    source_kind: RaCatalogSourceKind,
    bytes: &[u8],
    response: GameDocument,
) -> Result<RaGameSets> {
    if response.data.resource_type != "games" || response.data.id != game_id.to_string() {
        return Err(invalid(
            "The achievement-set response names a different RetroAchievements game",
        ));
    }
    let linked = response.data.relationships.achievement_sets.data;
    let included = response.included;
    if linked.len() > MAX_SETS || linked.len() != included.len() {
        return Err(invalid(
            "The capture must include all linked sets for one game, up to 64",
        ));
    }
    let mut ids = BTreeSet::new();
    for link in linked {
        if !ids.insert(link.id()?) {
            return Err(invalid("Duplicate achievement set ID in game links"));
        }
    }
    let mut sets = Vec::with_capacity(included.len());
    for included in included {
        let set_id = included.link.id()?;
        if !ids.remove(&set_id) {
            return Err(invalid(
                "Included achievement sets must match the game links",
            ));
        }
        let attributes = included.attributes;
        let [linked_type] = attributes.types.as_slice() else {
            return Err(invalid(
                "Expected one game-scoped type for each achievement set",
            ));
        };
        if linked_type.game_id != game_id
            || !valid_set_details(
                attributes.title.as_deref(),
                attributes.updated_at.as_deref(),
            )
        {
            return Err(invalid(
                "Achievement set metadata does not match the requested game",
            ));
        }
        let kind = RaSetKind::from_source(&linked_type.source_type)
            .ok_or_else(|| invalid("Unsupported RetroAchievements achievement set type"))?;
        sets.push(RaGameSet {
            set_id,
            kind,
            title: attributes.title,
            published_achievements: attributes.achievements_published,
            updated_at: attributes.updated_at,
        });
    }
    sets.sort_unstable_by_key(|set| set.set_id);
    Ok(RaGameSets {
        game_id,
        source_url: source_url(game_id),
        captured_at: format!("{captured:.9}"),
        capture_sha256: hex::encode(Sha256::digest(bytes)),
        source_kind,
        sets,
    })
}

#[cfg(test)]
mod tests;

#[cfg(feature = "ra-public-html")]
use super::ra_catalog::{
    PublicCatalogValidator, RaPublicSystemCatalogScope, capture_updates, invalid,
    parse_capture_time,
};
use super::ra_catalog::{
    RaPublicSystemCatalogPage, RaPublicSystemGame, source_url, valid_game_title,
};
#[cfg(feature = "ra-web-api")]
use crate::{Channel, GameIcon, GameIconMode, GameIconState};
use crate::{Error, Library, Result};
use serde::{Deserialize, Serialize};
#[cfg(feature = "ra-public-html")]
use sha2::{Digest, Sha256};
#[cfg(feature = "ra-public-html")]
use sqlx::Connection;
use std::collections::HashSet;
#[cfg(feature = "ra-public-html")]
use std::path::PathBuf;

const MAX_PAGE_SIZE: u16 = 100;

#[cfg(feature = "ra-web-api")]
#[derive(PartialEq, Eq)]
struct CatalogIcon {
    capture_sha256: String,
    game_icon_path: String,
}

#[cfg(feature = "ra-web-api")]
#[derive(PartialEq, Eq)]
struct GamePageIcon {
    system_id: i64,
    capture_sha256: String,
    game_icon_path: Option<String>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaSavedPublicCatalog {
    pub system_id: u32,
    pub system_name: String,
    pub source_url: String,
    pub captured_at: String,
    pub capture_sha256: String,
    pub game_count: u32,
    pub pages: Vec<RaPublicSystemCatalogPage>,
}

#[cfg(feature = "ra-public-html")]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPublicCatalogImport {
    pub updated: bool,
    pub catalog: RaSavedPublicCatalog,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RaCatalogAchievementFilter {
    #[default]
    Any,
    Published,
    None,
}

impl RaCatalogAchievementFilter {
    fn has_achievements(self) -> Option<bool> {
        match self {
            Self::Any => None,
            Self::Published => Some(true),
            Self::None => Some(false),
        }
    }
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPublicCatalogRequest {
    pub system_id: u32,
    pub query: Option<String>,
    pub achievements: RaCatalogAchievementFilter,
    pub page_size: u16,
    pub cursor: Option<String>,
}

impl RaPublicCatalogRequest {
    fn for_draw(
        system_id: u32,
        query: Option<String>,
        achievements: RaCatalogAchievementFilter,
    ) -> Self {
        Self {
            system_id,
            query,
            achievements,
            page_size: 1,
            cursor: None,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPublicCatalogPage {
    pub catalog: RaSavedPublicCatalog,
    pub matching_games: u32,
    pub games: Vec<RaPublicSystemGame>,
    pub next_cursor: Option<String>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPublicCatalogSummary {
    pub system_id: u32,
    pub system_name: String,
    pub source_url: String,
    pub captured_at: String,
    pub capture_sha256: String,
    pub game_count: u32,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPublicCatalogBrowsePage {
    pub catalog: RaPublicCatalogSummary,
    pub matching_games: u32,
    pub games: Vec<RaPublicSystemGame>,
    pub next_cursor: Option<String>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPublicCatalogComparison {
    pub catalog: RaPublicCatalogSummary,
    pub selections: Vec<RaPublicCatalogComparisonEntry>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPublicCatalogComparisonEntry {
    pub game_id: u32,
    pub game: Option<RaPublicSystemGame>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPublicCatalogSystem {
    pub system_id: u32,
    pub system_name: String,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPublicCatalogSystems {
    pub systems: Vec<RaPublicCatalogSystem>,
    pub next_system_id: Option<u32>,
}

#[derive(Deserialize, Serialize)]
struct Cursor {
    system_id: u32,
    revision: String,
    query: Option<String>,
    achievements: RaCatalogAchievementFilter,
    after: u32,
}

enum CatalogSelection {
    Page,
    Draw,
}

impl Library {
    /// Read cached art for a canonical game only when its current catalog match is unique.
    #[cfg(feature = "ra-web-api")]
    pub async fn cached_game_page_icon(
        &self,
        channel: Option<Channel>,
        game_id: u32,
    ) -> Result<Option<Vec<u8>>> {
        let Some(reference) = self.game_page_icon(game_id).await? else {
            return Ok(None);
        };
        let Some(path) = reference.game_icon_path.as_deref() else {
            return Ok(None);
        };
        let system_id = u32::try_from(reference.system_id)
            .map_err(|_| Error::InvalidStoredValue("Invalid catalog system ID".into()))?;
        let icon = self
            .ra_game_icon(channel, system_id, game_id, GameIconMode::CacheOnly)
            .await?;
        if icon.png.is_none()
            || icon.source_path.as_deref() != Some(path)
            || icon.capture_sha256.as_deref() != Some(reference.capture_sha256.as_str())
            || self.game_page_icon(game_id).await?.as_ref() != Some(&reference)
        {
            return Ok(None);
        }
        Ok(icon.png)
    }

    #[cfg(feature = "ra-web-api")]
    async fn game_page_icon(&self, game_id: u32) -> Result<Option<GamePageIcon>> {
        let game_id = i64::from(game_id);
        // Walk the saved systems and seek each system's game key. A second
        // match is ambiguous even when one of the games has no artwork.
        let mut matches = sqlx::query_as!(
            GamePageIcon,
            "SELECT catalog.system_id, catalog.capture_sha256, games.game_icon_path
             FROM ra_public_system_catalog AS catalog
             CROSS JOIN ra_public_system_games AS games
             WHERE games.system_id = catalog.system_id AND games.game_id = ? LIMIT 2",
            game_id,
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(if matches.len() == 1 {
            matches.pop()
        } else {
            None
        })
    }

    /// Resolve only an icon referenced by the current saved catalog.
    #[cfg(feature = "ra-web-api")]
    pub async fn ra_game_icon(
        &self,
        channel: Option<Channel>,
        system_id: u32,
        game_id: u32,
        mode: GameIconMode,
    ) -> Result<GameIcon> {
        let mut result = GameIcon::new(system_id, game_id, GameIconState::NoReference);
        let Some(reference) = self.catalog_icon(system_id, game_id).await? else {
            return Ok(result);
        };
        if !super::ra_catalog::valid_game_icon_path(&reference.game_icon_path) {
            return Ok(result);
        }
        let root = if let Some(channel) = channel {
            channel.validate_namespace()?;
            channel
                .directories()
                .ok_or(Error::DataDirectoryUnavailable)?
                .cache
        } else {
            self.database_path().with_file_name("cache")
        };
        result.state = GameIconState::Uncached;
        result.source_path = Some(reference.game_icon_path.clone());
        result.capture_sha256 = Some(reference.capture_sha256.clone());
        let result = result.resolve(&root, &self.ra_public_http, mode).await?;
        if self.catalog_icon(system_id, game_id).await?.as_ref() != Some(&reference) {
            return Ok(GameIcon::new(
                system_id,
                game_id,
                GameIconState::SourceChanged,
            ));
        }
        Ok(result)
    }

    #[cfg(feature = "ra-web-api")]
    async fn catalog_icon(&self, system_id: u32, game_id: u32) -> Result<Option<CatalogIcon>> {
        let system_id = i64::from(system_id);
        let game_id = i64::from(game_id);
        Ok(sqlx::query_as!(
            CatalogIcon,
            r#"SELECT catalog.capture_sha256, games.game_icon_path AS "game_icon_path!"
                 FROM ra_public_system_games AS games
                 JOIN ra_public_system_catalog AS catalog ON catalog.system_id = games.system_id
                 WHERE games.system_id = ? AND games.game_id = ? AND games.game_icon_path IS NOT NULL"#,
            system_id,
            game_id,
        )
        .fetch_optional(&self.pool)
        .await?)
    }

    /// Publish a complete saved All Games capture for exactly one system.
    #[cfg(feature = "ra-public-html")]
    pub async fn import_ra_public_system_catalog(
        &self,
        paths: &[PathBuf],
        captured_at: &str,
    ) -> Result<RaPublicCatalogImport> {
        let mut validator = PublicCatalogValidator::new(
            paths.len(),
            captured_at,
            RaPublicSystemCatalogScope::AllGames,
        )?;
        let mut stage = self.pool.acquire().await?;
        // The temporary catalog belongs to this connection. Return no staging state to the pool.
        stage.close_on_drop();
        sqlx::query("PRAGMA temp_store = FILE")
            .execute(&mut *stage)
            .await?;
        sqlx::query(
            "CREATE TEMP TABLE staged_public_games (
                 game_id INTEGER PRIMARY KEY,
                 title TEXT NOT NULL,
                 search_title TEXT NOT NULL,
                 published_achievements INTEGER NOT NULL,
                 game_icon_path TEXT
             ) STRICT, WITHOUT ROWID",
        )
        .execute(&mut *stage)
        .await?;
        let mut staged = stage.begin().await?;
        for path in paths {
            let (_, rows) = validator.read(path).await?;
            for game in rows {
                let search_title = search_key(&game.title);
                sqlx::query(
                    "INSERT INTO temp.staged_public_games (game_id, title, search_title,
                         published_achievements, game_icon_path) VALUES (?, ?, ?, ?, ?)",
                )
                .bind(i64::from(game.game_id))
                .bind(game.title)
                .bind(search_title)
                .bind(i64::from(game.published_achievements))
                .bind(game.game_icon_path)
                .execute(&mut *staged)
                .await
                .map_err(|error| match &error {
                    sqlx::Error::Database(database) if database.is_unique_violation() => {
                        invalid("The saved system Games catalog repeats a game across pages")
                    }
                    _ => error.into(),
                })?;
            }
        }
        let catalog = validator.finish()?;
        let staged_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM temp.staged_public_games")
            .fetch_one(&mut *staged)
            .await?;
        if staged_count != i64::from(catalog.displayed_total) {
            return Err(invalid(
                "The saved system Games catalog has an inconsistent game count",
            ));
        }
        staged.commit().await?;
        let observed_at = parse_capture_time(&catalog.captured_at)?;
        let mut digest = Sha256::new();
        digest.update(b"raden-ra-public-system-catalog-v1");
        for page in &catalog.pages {
            digest.update(page.page_sha256.as_bytes());
        }
        let capture_sha256 = hex::encode(digest.finalize());
        let system_id = i64::from(catalog.system_id);
        let game_count = i64::from(catalog.displayed_total);
        let pages = serde_json::to_string(&catalog.pages)?;

        let mut write = stage.begin_with("BEGIN IMMEDIATE").await?;
        let previous = sqlx::query!(
            "SELECT captured_at, capture_sha256 FROM ra_public_system_catalog WHERE system_id = ?",
            system_id
        )
        .fetch_optional(&mut *write)
        .await?;
        let new_capture = capture_updates(
            previous
                .as_ref()
                .map(|row| (row.captured_at.as_str(), row.capture_sha256.as_str())),
            observed_at,
            &capture_sha256,
        )?;
        let (captured_at, updated) = if new_capture {
            sqlx::query!(
                "INSERT INTO ra_public_system_catalog (system_id, system_name, source_url, captured_at,
                     capture_sha256, game_count, pages) VALUES (?, ?, ?, ?, ?, ?, ?)
                 ON CONFLICT (system_id) DO UPDATE SET system_name = excluded.system_name,
                     source_url = excluded.source_url, captured_at = excluded.captured_at,
                     capture_sha256 = excluded.capture_sha256, game_count = excluded.game_count,
                     pages = excluded.pages",
                system_id, catalog.system_name, catalog.source_url, catalog.captured_at,
                capture_sha256, game_count, pages
            )
            .execute(&mut *write)
            .await?;
            sqlx::query!(
                "DELETE FROM ra_public_system_games WHERE system_id = ?",
                system_id
            )
            .execute(&mut *write)
            .await?;
            sqlx::query(
                "INSERT INTO ra_public_system_games (system_id, game_id, title, search_title,
                     published_achievements, game_icon_path)
                 SELECT ?, game_id, title, search_title, published_achievements, game_icon_path
                 FROM temp.staged_public_games",
            )
            .bind(system_id)
            .execute(&mut *write)
            .await?;
            (catalog.captured_at, true)
        } else {
            let captured_at = previous
                .ok_or_else(|| Error::InvalidStoredValue("Missing saved public catalog".into()))?
                .captured_at;
            // Reimporting the same source can fill references missing from an older workspace.
            let recovered = sqlx::query(
                "UPDATE ra_public_system_games AS saved SET game_icon_path = staged.game_icon_path
                 FROM temp.staged_public_games AS staged
                 WHERE saved.system_id = ? AND saved.game_id = staged.game_id
                   AND saved.game_icon_path IS NULL AND staged.game_icon_path IS NOT NULL",
            )
            .bind(system_id)
            .execute(&mut *write)
            .await?;
            (captured_at, recovered.rows_affected() > 0)
        };
        write.commit().await?;

        Ok(RaPublicCatalogImport {
            updated,
            catalog: RaSavedPublicCatalog {
                system_id: catalog.system_id,
                system_name: catalog.system_name,
                source_url: catalog.source_url,
                captured_at,
                capture_sha256,
                game_count: catalog.displayed_total,
                pages: catalog.pages,
            },
        })
    }

    /// Page the systems that have a complete, saved public catalog.
    pub async fn ra_public_catalog_systems(
        &self,
        after: Option<u32>,
    ) -> Result<RaPublicCatalogSystems> {
        let after = i64::from(after.unwrap_or_default());
        let limit = i64::from(MAX_PAGE_SIZE) + 1;
        let mut rows = sqlx::query!(
            "SELECT system_id, system_name FROM ra_public_system_catalog
             WHERE system_id > ? ORDER BY system_id LIMIT ?",
            after,
            limit
        )
        .fetch_all(&self.pool)
        .await?;
        let page_size = usize::from(MAX_PAGE_SIZE);
        let next_system_id = if rows.len() > page_size {
            rows.truncate(page_size);
            rows.last().map(|row| row.system_id as u32)
        } else {
            None
        };
        let systems = rows
            .into_iter()
            .map(|row| RaPublicCatalogSystem {
                system_id: row.system_id as u32,
                system_name: row.system_name,
            })
            .collect();
        Ok(RaPublicCatalogSystems {
            systems,
            next_system_id,
        })
    }

    /// Read one page and the originating file provenance for an explicit report.
    pub async fn ra_public_catalog_page(
        &self,
        request: RaPublicCatalogRequest,
    ) -> Result<Option<RaPublicCatalogPage>> {
        self.read_ra_public_catalog_report(request, CatalogSelection::Page)
            .await
    }

    /// Draw one game from every saved result matching the system and filters.
    pub async fn draw_ra_public_catalog_game(
        &self,
        system_id: u32,
        query: Option<String>,
        achievements: RaCatalogAchievementFilter,
    ) -> Result<Option<RaPublicCatalogPage>> {
        let request = RaPublicCatalogRequest::for_draw(system_id, query, achievements);
        self.read_ra_public_catalog_report(request, CatalogSelection::Draw)
            .await
    }

    async fn read_ra_public_catalog_report(
        &self,
        request: RaPublicCatalogRequest,
        selection: CatalogSelection,
    ) -> Result<Option<RaPublicCatalogPage>> {
        let Some((page, sources)) = self
            .read_ra_public_catalog_page(request, true, selection)
            .await?
        else {
            return Ok(None);
        };
        let RaPublicCatalogSummary {
            system_id,
            system_name,
            source_url,
            captured_at,
            capture_sha256,
            game_count,
        } = page.catalog;
        Ok(Some(RaPublicCatalogPage {
            catalog: RaSavedPublicCatalog {
                system_id,
                system_name,
                source_url,
                captured_at,
                capture_sha256,
                game_count,
                pages: serde_json::from_str(&sources)?,
            },
            matching_games: page.matching_games,
            games: page.games,
            next_cursor: page.next_cursor,
        }))
    }

    /// Read a bounded page and its capture summary for browsing.
    pub async fn ra_public_catalog_browse_page(
        &self,
        request: RaPublicCatalogRequest,
    ) -> Result<Option<RaPublicCatalogBrowsePage>> {
        Ok(self
            .read_ra_public_catalog_page(request, false, CatalogSelection::Page)
            .await?
            .map(|(page, _)| page))
    }

    /// Compare exact selected IDs using one saved system capture and no title matching.
    pub async fn compare_ra_public_catalog_games(
        &self,
        system_id: u32,
        game_ids: &[u32],
    ) -> Result<Option<RaPublicCatalogComparison>> {
        if system_id == 0
            || !(1..=usize::from(MAX_PAGE_SIZE)).contains(&game_ids.len())
            || game_ids.contains(&0)
        {
            return Err(Error::InvalidLibraryPage(
                "Choose a positive system ID and between 1 and 100 positive game IDs",
            ));
        }
        let mut seen = HashSet::with_capacity(game_ids.len());
        let game_ids = game_ids
            .iter()
            .copied()
            .filter(|game_id| seen.insert(*game_id))
            .collect::<Vec<_>>();
        let selected_ids = serde_json::to_string(&game_ids)?;
        let stored_system_id = i64::from(system_id);
        let rows = sqlx::query!(
            r#"SELECT catalog.system_name, catalog.source_url, catalog.captured_at,
                      catalog.capture_sha256, catalog.game_count,
                      CAST(selected.value AS INTEGER) AS "game_id!: i64",
                      game.title AS "title?", game.published_achievements AS "published_achievements?",
                      game.game_icon_path AS "game_icon_path?"
               FROM json_each(?) AS selected
               JOIN ra_public_system_catalog AS catalog ON catalog.system_id = ?
               LEFT JOIN ra_public_system_games AS game
                 ON game.system_id = catalog.system_id AND game.game_id = selected.value
               ORDER BY selected.key"#,
            selected_ids,
            stored_system_id,
        )
        .fetch_all(&self.pool)
        .await?;
        let Some(first) = rows.first() else {
            return Ok(None);
        };
        let catalog = RaPublicCatalogSummary {
            system_id,
            system_name: first.system_name.clone(),
            source_url: first.source_url.clone(),
            captured_at: first.captured_at.clone(),
            capture_sha256: first.capture_sha256.clone(),
            game_count: first.game_count as u32,
        };
        let selections = rows
            .into_iter()
            .map(|row| {
                let game_id = row.game_id as u32;
                RaPublicCatalogComparisonEntry {
                    game_id,
                    game: row.title.zip(row.published_achievements).map(
                        |(title, published_achievements)| RaPublicSystemGame {
                            game_id,
                            title,
                            published_achievements: published_achievements as u32,
                            hashes_page_url: source_url(row.game_id),
                            game_icon_path: row.game_icon_path,
                        },
                    ),
                }
            })
            .collect();
        Ok(Some(RaPublicCatalogComparison {
            catalog,
            selections,
        }))
    }

    /// Draw one game from the full saved result and return its bounded capture summary.
    pub async fn draw_ra_public_catalog_browse_game(
        &self,
        system_id: u32,
        query: Option<String>,
        achievements: RaCatalogAchievementFilter,
    ) -> Result<Option<RaPublicCatalogBrowsePage>> {
        let request = RaPublicCatalogRequest::for_draw(system_id, query, achievements);
        Ok(self
            .read_ra_public_catalog_page(request, false, CatalogSelection::Draw)
            .await?
            .map(|(page, _)| page))
    }

    async fn read_ra_public_catalog_page(
        &self,
        mut request: RaPublicCatalogRequest,
        include_sources: bool,
        selection: CatalogSelection,
    ) -> Result<Option<(RaPublicCatalogBrowsePage, String)>> {
        if request.system_id == 0 || !(1..=MAX_PAGE_SIZE).contains(&request.page_size) {
            return Err(Error::InvalidLibraryPage(
                "Choose a positive system ID and a page size between 1 and 100",
            ));
        }
        let query = request
            .query
            .as_deref()
            .map(str::trim)
            .filter(|query| !query.is_empty());
        if query.is_some_and(|query| !valid_game_title(query)) {
            return Err(Error::InvalidLibraryPage(
                "The catalog search text is invalid",
            ));
        }
        request.query = query.map(search_key);
        let cursor = request
            .cursor
            .as_deref()
            .map(|bytes| {
                if bytes.len() > 8192 {
                    return Err(Error::InvalidLibraryPage(
                        "The catalog page cursor is invalid",
                    ));
                }
                serde_json::from_str::<Cursor>(bytes)
                    .map_err(|_| Error::InvalidLibraryPage("The catalog page cursor is invalid"))
            })
            .transpose()?;

        let system_id = i64::from(request.system_id);
        let mut read = self.pool.begin().await?;
        let catalog = sqlx::query!(
            r#"SELECT system_name, source_url, captured_at, capture_sha256, game_count,
                      CASE WHEN ? THEN pages ELSE '' END AS "pages!: String"
               FROM ra_public_system_catalog WHERE system_id = ?"#,
            include_sources,
            system_id
        )
        .fetch_optional(&mut *read)
        .await?;
        let Some(catalog) = catalog else {
            if cursor.is_some() {
                return Err(Error::InvalidLibraryPage(
                    "The saved catalog changed. Start at the first page",
                ));
            }
            return Ok(None);
        };
        let after = if let Some(cursor) = cursor {
            if cursor.system_id != request.system_id
                || cursor.query != request.query
                || cursor.achievements != request.achievements
                || cursor.after == 0
            {
                return Err(Error::InvalidLibraryPage(
                    "The catalog page cursor belongs to different filters",
                ));
            }
            if cursor.revision != catalog.capture_sha256 {
                return Err(Error::InvalidLibraryPage(
                    "The saved catalog changed. Start at the first page",
                ));
            }
            i64::from(cursor.after)
        } else {
            0
        };
        let has_achievements = request.achievements.has_achievements();
        let query = request.query.as_deref();
        let exact_id = query
            .and_then(|query| query.parse::<u32>().ok())
            .map(i64::from);
        let matching_games = sqlx::query_scalar!(
            "SELECT COUNT(*) FROM ra_public_system_games WHERE system_id = ?
                 AND (COALESCE(?, published_achievements > 0) = (published_achievements > 0))
                 AND (? IS NULL OR instr(search_title, ?) > 0 OR game_id = ?)",
            system_id,
            has_achievements,
            query,
            query,
            exact_id
        )
        .fetch_one(&mut *read)
        .await?;
        let drawing = matches!(selection, CatalogSelection::Draw);
        let limit = if drawing {
            1
        } else {
            i64::from(request.page_size) + 1
        };
        // SQLite random() excludes i64::MIN, so abs() is defined for every draw.
        let offset = if drawing && matching_games > 0 {
            sqlx::query_scalar!(
                r#"SELECT abs(random()) % ? AS "offset!: i64""#,
                matching_games
            )
            .fetch_one(&mut *read)
            .await?
        } else {
            0
        };
        let rows = sqlx::query!(
            "SELECT game_id, title, published_achievements, game_icon_path FROM ra_public_system_games
             WHERE system_id = ? AND game_id > ?
                 AND (COALESCE(?, published_achievements > 0) = (published_achievements > 0))
                 AND (? IS NULL OR instr(search_title, ?) > 0 OR game_id = ?)
             ORDER BY game_id LIMIT ? OFFSET ?",
            system_id,
            after,
            has_achievements,
            query,
            query,
            exact_id,
            limit,
            offset
        )
        .fetch_all(&mut *read)
        .await?;
        read.commit().await?;
        let page_size = usize::from(request.page_size);
        let next_cursor = if rows.len() > page_size {
            Some(serde_json::to_string(&Cursor {
                system_id: request.system_id,
                revision: catalog.capture_sha256.clone(),
                query: request.query,
                achievements: request.achievements,
                after: rows[page_size - 1].game_id as u32,
            })?)
        } else {
            None
        };

        Ok(Some((
            RaPublicCatalogBrowsePage {
                catalog: RaPublicCatalogSummary {
                    system_id: request.system_id,
                    system_name: catalog.system_name,
                    source_url: catalog.source_url,
                    captured_at: catalog.captured_at,
                    capture_sha256: catalog.capture_sha256,
                    game_count: catalog.game_count as u32,
                },
                matching_games: matching_games as u32,
                games: rows
                    .into_iter()
                    .take(page_size)
                    .map(|row| RaPublicSystemGame {
                        game_id: row.game_id as u32,
                        title: row.title,
                        published_achievements: row.published_achievements as u32,
                        hashes_page_url: source_url(row.game_id),
                        game_icon_path: row.game_icon_path,
                    })
                    .collect(),
                next_cursor,
            },
            catalog.pages,
        )))
    }
}

// Fold each character independently so a search prefix has the same key inside a longer title.
fn search_key(text: &str) -> String {
    text.chars()
        .map(|character| if character == 'ς' { 'σ' } else { character })
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "ra-public-html")]
    #[tokio::test]
    async fn catalog_icons_are_optional_and_follow_the_exact_capture() {
        let workspace = tempfile::tempdir().unwrap();
        let library = Library::open(workspace.path().join("library.sqlite3"))
            .await
            .unwrap();
        let path = workspace.path().join("games.html");
        let capture = "2026-01-01T00:00:00Z";
        let write_page = |badge| {
            let items = [badge, serde_json::json!("https://media.retroachievements.org.example.net/Images/000002.png"), serde_json::json!({ "id": 3 }), serde_json::Value::Null]
                .into_iter()
                .enumerate()
                .map(|(index, badge)| serde_json::json!({"game": {
                    "id": index + 1, "title": format!("Fixture {index}"), "achievementsPublished": 3,
                    "system": {"id": 4, "name": "Game Boy"}, "badgeUrl": badge
                }}))
                .collect::<Vec<_>>();
            let page = serde_json::json!({
                "component": "system/games",
                "url": "/system/4-game-boy/games?filter%5BachievementsPublished%5D=either&page%5Bnumber%5D=1",
                "props": {
                    "system": {"id": 4, "name": "Game Boy"},
                    "paginatedGameListEntries": {
                        "currentPage": 1, "lastPage": 1, "perPage": 4, "total": 4,
                        "unfilteredTotal": 4, "items": items
                    }
                }
            });
            let canonical = "https://retroachievements.org/system/4-game-boy/games";
            let inertia = "https://retroachievements.org/system/4-game-boy/games?filter%5BachievementsPublished%5D=either&amp;page%5Bnumber%5D=1";
            std::fs::write(&path, format!(r#"<html><head><link rel="canonical" href="{canonical}">
                <link rel="canonical" href="{inertia}" data-inertia></head>
                <body><script type="application/json" data-page="app">{page}</script></body></html>"#)).unwrap();
        };
        let read = || {
            library.ra_public_catalog_browse_page(RaPublicCatalogRequest {
                system_id: 4,
                query: None,
                achievements: RaCatalogAchievementFilter::Any,
                page_size: 25,
                cursor: None,
            })
        };
        write_page(serde_json::json!(
            "https://media.retroachievements.org/Images/000001.png"
        ));
        let saved = library
            .import_ra_public_system_catalog(std::slice::from_ref(&path), capture)
            .await
            .unwrap();
        let page = read().await.unwrap().unwrap();
        assert_eq!(
            page.games[0].game_icon_path.as_deref(),
            Some("/Images/000001.png")
        );
        assert!(
            page.games[1..]
                .iter()
                .all(|game| game.game_icon_path.is_none())
        );

        #[cfg(feature = "ra-web-api")]
        {
            let reference = library.game_page_icon(1).await.unwrap().unwrap();
            assert_eq!(reference.system_id, 4);
            assert_eq!(
                reference.game_icon_path.as_deref(),
                Some("/Images/000001.png")
            );
            sqlx::query(
                "INSERT INTO ra_public_system_catalog
                 SELECT 5, system_name, source_url, captured_at, capture_sha256, 1, pages
                 FROM ra_public_system_catalog WHERE system_id = 4",
            )
            .execute(&library.pool)
            .await
            .unwrap();
            sqlx::query(
                "INSERT INTO ra_public_system_games
                 SELECT 5, game_id, title, search_title, published_achievements, NULL
                 FROM ra_public_system_games WHERE system_id = 4 AND game_id = 1",
            )
            .execute(&library.pool)
            .await
            .unwrap();
            assert!(library.game_page_icon(1).await.unwrap().is_none());
            sqlx::query("DELETE FROM ra_public_system_catalog WHERE system_id = 5")
                .execute(&library.pool)
                .await
                .unwrap();
        }

        // An already imported catalog upgraded from before icon references had an empty column.
        sqlx::query("UPDATE ra_public_system_games SET game_icon_path = NULL WHERE game_id = 1")
            .execute(&library.pool)
            .await
            .unwrap();
        let recovered = library
            .import_ra_public_system_catalog(std::slice::from_ref(&path), capture)
            .await
            .unwrap();
        assert!(recovered.updated);
        assert_eq!(recovered.catalog.captured_at, saved.catalog.captured_at);
        assert_eq!(
            recovered.catalog.capture_sha256,
            saved.catalog.capture_sha256
        );
        assert_eq!(
            read().await.unwrap().unwrap().games[0]
                .game_icon_path
                .as_deref(),
            Some("/Images/000001.png")
        );
        assert!(
            !library
                .import_ra_public_system_catalog(std::slice::from_ref(&path), capture)
                .await
                .unwrap()
                .updated
        );

        write_page(serde_json::json!(
            "https://media.retroachievements.org/Images/000042.png"
        ));
        assert!(
            library
                .import_ra_public_system_catalog(std::slice::from_ref(&path), capture)
                .await
                .is_err()
        );
        assert_eq!(
            read().await.unwrap().unwrap().games[0]
                .game_icon_path
                .as_deref(),
            Some("/Images/000001.png")
        );
        library
            .import_ra_public_system_catalog(std::slice::from_ref(&path), "2026-01-02T00:00:00Z")
            .await
            .unwrap();
        assert_eq!(
            read().await.unwrap().unwrap().games[0]
                .game_icon_path
                .as_deref(),
            Some("/Images/000042.png")
        );
        write_page(serde_json::Value::Null);
        library
            .import_ra_public_system_catalog(std::slice::from_ref(&path), "2026-01-03T00:00:00Z")
            .await
            .unwrap();
        assert!(
            read().await.unwrap().unwrap().games[0]
                .game_icon_path
                .is_none()
        );
    }

    #[tokio::test]
    async fn comparison_distinguishes_missing_games_from_zero_published_achievements() {
        let workspace = tempfile::tempdir().unwrap();
        let library = Library::open(workspace.path().join("library.sqlite3"))
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO ra_public_system_catalog
             (system_id, system_name, source_url, captured_at, capture_sha256, game_count, pages)
             VALUES (4, 'Fixture system', 'https://retroachievements.org', '2026-01-01T00:00:00Z', ?, 2, '[]'),
                    (7, 'Other system', 'https://retroachievements.org', '2026-01-01T00:00:00Z', ?, 1, '[]')",
        )
        .bind("a".repeat(64))
        .bind("b".repeat(64))
        .execute(&library.pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO ra_public_system_games
             (system_id, game_id, title, search_title, published_achievements)
             VALUES (4, 17, 'Game with a set', 'game with a set', 3),
                    (4, 28, 'Game 109', 'game 109', 0),
                    (7, 109, 'Other system game', 'other system game', 8)",
        )
        .execute(&library.pool)
        .await
        .unwrap();

        let comparison = library
            .compare_ra_public_catalog_games(4, &[28, 109, 17, 28])
            .await
            .unwrap()
            .unwrap();
        assert_eq!(comparison.catalog.system_id, 4);
        assert_eq!(comparison.catalog.capture_sha256, "a".repeat(64));
        let selections = comparison
            .selections
            .iter()
            .map(|entry| {
                (
                    entry.game_id,
                    entry.game.as_ref().map(|game| game.published_achievements),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(selections, [(28, Some(0)), (109, None), (17, Some(3))]);
        assert!(
            library
                .compare_ra_public_catalog_games(9, &[28])
                .await
                .unwrap()
                .is_none()
        );
        assert!(matches!(
            library.compare_ra_public_catalog_games(4, &[0]).await,
            Err(Error::InvalidLibraryPage(_))
        ));
    }

    #[tokio::test]
    async fn lists_only_saved_systems_after_the_requested_system() {
        let workspace = tempfile::tempdir().unwrap();
        let library = Library::open(workspace.path().join("library.sqlite3"))
            .await
            .unwrap();
        assert!(
            library
                .ra_public_catalog_systems(None)
                .await
                .unwrap()
                .systems
                .is_empty()
        );
        for system_id in [4, 7] {
            sqlx::query(
                "INSERT INTO ra_public_system_catalog
                 (system_id, system_name, source_url, captured_at, capture_sha256, game_count, pages)
                 VALUES (?, 'Fixture system', 'https://retroachievements.org', '2026-01-01T00:00:00Z', ?, 0, '[]')",
            )
            .bind(system_id)
            .bind("a".repeat(64))
            .execute(&library.pool)
            .await
            .unwrap();
        }
        let systems = library.ra_public_catalog_systems(Some(4)).await.unwrap();
        assert_eq!(systems.systems.len(), 1);
        assert_eq!(systems.systems[0].system_id, 7);
        assert!(systems.next_system_id.is_none());
    }
}

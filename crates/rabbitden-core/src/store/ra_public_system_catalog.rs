#[cfg(feature = "ra-public-html")]
use super::ra_catalog::{
    PublicCatalogValidator, RaPublicSystemCatalogScope, capture_updates, invalid,
    parse_capture_time,
};
use super::ra_catalog::{
    RaPublicSystemCatalogPage, RaPublicSystemGame, source_url, valid_game_title,
};
use crate::{Error, Library, Result};
use serde::{Deserialize, Serialize};
#[cfg(feature = "ra-public-html")]
use sha2::{Digest, Sha256};
#[cfg(feature = "ra-public-html")]
use sqlx::Connection;
#[cfg(feature = "ra-public-html")]
use std::path::PathBuf;

const MAX_PAGE_SIZE: u16 = 100;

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

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaSavedPublicCatalogGame {
    pub system: RaPublicCatalogSystem,
    pub game: RaPublicSystemGame,
    pub captured_at: String,
}

#[derive(Deserialize, Serialize)]
struct Cursor {
    system_id: u32,
    revision: String,
    query: Option<String>,
    achievements: RaCatalogAchievementFilter,
    after: u32,
}

impl Library {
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
                 published_achievements INTEGER NOT NULL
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
                         published_achievements) VALUES (?, ?, ?, ?)",
                )
                .bind(i64::from(game.game_id))
                .bind(game.title)
                .bind(search_title)
                .bind(i64::from(game.published_achievements))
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
        let updated = capture_updates(
            previous
                .as_ref()
                .map(|row| (row.captured_at.as_str(), row.capture_sha256.as_str())),
            observed_at,
            &capture_sha256,
        )?;
        let captured_at = if updated {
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
                     published_achievements)
                 SELECT ?, game_id, title, search_title, published_achievements
                 FROM temp.staged_public_games",
            )
            .bind(system_id)
            .execute(&mut *write)
            .await?;
            catalog.captured_at
        } else {
            previous
                .ok_or_else(|| Error::InvalidStoredValue("Missing saved public catalog".into()))?
                .captured_at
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

    /// Resolve the canonical public game ID across complete captures in this workspace.
    pub async fn ra_saved_public_catalog_game(
        &self,
        game_id: u32,
    ) -> Result<Option<RaSavedPublicCatalogGame>> {
        let database_id = i64::from(game_id);
        let rows = sqlx::query!(
            "SELECT c.system_id, c.system_name, c.captured_at, g.title, g.published_achievements
             FROM ra_public_system_games g JOIN ra_public_system_catalog c USING (system_id)
             WHERE g.game_id = ? ORDER BY g.system_id LIMIT 2",
            database_id
        )
        .fetch_all(&self.pool)
        .await?;
        match rows.as_slice() {
            [] => Ok(None),
            [row] => Ok(Some(RaSavedPublicCatalogGame {
                system: RaPublicCatalogSystem {
                    system_id: row.system_id as u32,
                    system_name: row.system_name.clone(),
                },
                game: RaPublicSystemGame {
                    game_id,
                    title: row.title.clone(),
                    published_achievements: row.published_achievements as u32,
                    hashes_page_url: source_url(database_id),
                },
                captured_at: row.captured_at.clone(),
            })),
            _ => Err(Error::InvalidStoredValue(
                "Saved public catalogs assign this game to more than one system".into(),
            )),
        }
    }

    /// Read one page and the originating file provenance for an explicit report.
    pub async fn ra_public_catalog_page(
        &self,
        request: RaPublicCatalogRequest,
    ) -> Result<Option<RaPublicCatalogPage>> {
        let Some((page, sources)) = self.read_ra_public_catalog_page(request, true).await? else {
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
            .read_ra_public_catalog_page(request, false)
            .await?
            .map(|(page, _)| page))
    }

    async fn read_ra_public_catalog_page(
        &self,
        mut request: RaPublicCatalogRequest,
        include_sources: bool,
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
        let limit = i64::from(request.page_size) + 1;
        let rows = sqlx::query!(
            "SELECT game_id, title, published_achievements FROM ra_public_system_games
             WHERE system_id = ? AND game_id > ?
                 AND (COALESCE(?, published_achievements > 0) = (published_achievements > 0))
                 AND (? IS NULL OR instr(search_title, ?) > 0 OR game_id = ?)
             ORDER BY game_id LIMIT ?",
            system_id,
            after,
            has_achievements,
            query,
            query,
            exact_id,
            limit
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

    #[tokio::test]
    async fn resolves_a_public_game_before_local_files_and_refuses_conflicting_systems() {
        let workspace = tempfile::tempdir().unwrap();
        let library = Library::open(workspace.path().join("library.sqlite3"))
            .await
            .unwrap();
        let game_id = 81;
        assert!(
            library
                .ra_saved_public_catalog_game(game_id)
                .await
                .unwrap()
                .is_none()
        );

        for system_id in [4, 7] {
            sqlx::query(
                "INSERT INTO ra_public_system_catalog
                 (system_id, system_name, source_url, captured_at, capture_sha256, game_count, pages)
                 VALUES (?, 'Fixture system', 'https://retroachievements.org', '2026-01-01T00:00:00Z', ?, 1, '[]')",
            )
            .bind(system_id)
            .bind("a".repeat(64))
            .execute(&library.pool)
            .await
            .unwrap();
            sqlx::query(
                "INSERT INTO ra_public_system_games
                 (system_id, game_id, title, search_title, published_achievements)
                 VALUES (?, ?, 'Fixture game', 'fixture game', 0)",
            )
            .bind(system_id)
            .bind(game_id)
            .execute(&library.pool)
            .await
            .unwrap();
            if system_id == 4 {
                let saved = library
                    .ra_saved_public_catalog_game(game_id)
                    .await
                    .unwrap()
                    .unwrap();
                assert_eq!(saved.system.system_id, 4);
                assert_eq!(saved.game.published_achievements, 0);
                assert_eq!(
                    saved.game.hashes_page_url,
                    "https://retroachievements.org/game/81/hashes"
                );
            }
        }
        let systems = library.ra_public_catalog_systems(Some(4)).await.unwrap();
        assert_eq!(systems.systems.len(), 1);
        assert_eq!(systems.systems[0].system_id, 7);
        assert!(systems.next_system_id.is_none());
        assert!(matches!(
            library.ra_saved_public_catalog_game(game_id).await,
            Err(Error::InvalidStoredValue(_))
        ));
    }
}

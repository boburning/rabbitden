//! The global Blind choice. While it is on, consumers keep spoilers hidden and allow
//! only a deliberate reveal of one item at a time.

use super::ra_public_set_routes::route_database_path;
use crate::{Error, LibraryLocation, Result, schema};
use jiff::Timestamp;
use serde::Serialize;
use sqlx::SqliteConnection;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BlindMode {
    pub enabled: bool,
    /// When the choice was last saved. `None` means it was never saved, so Blind is off.
    pub updated_at: Option<String>,
}

/// Read the choice inside an open transaction, so a consumer's read uses the same snapshot.
pub(super) async fn blind_enabled(connection: &mut SqliteConnection) -> Result<bool> {
    let enabled = sqlx::query_scalar!(
        r#"SELECT enabled AS "enabled!: bool" FROM blind_mode WHERE singleton = 1"#
    )
    .fetch_optional(connection)
    .await?;
    Ok(enabled.unwrap_or(false))
}

async fn read(connection: &mut SqliteConnection) -> Result<BlindMode> {
    let row = sqlx::query!(
        r#"SELECT enabled AS "enabled!: bool", updated_at AS "updated_at!: String"
           FROM blind_mode WHERE singleton = 1"#
    )
    .fetch_optional(connection)
    .await?;
    Ok(row.map_or(
        BlindMode {
            enabled: false,
            updated_at: None,
        },
        |row| BlindMode {
            enabled: row.enabled,
            updated_at: Some(row.updated_at),
        },
    ))
}

impl LibraryLocation {
    /// Read the Blind choice without creating or updating a workspace.
    pub async fn blind_mode(&self) -> Result<BlindMode> {
        let path = route_database_path(self)?;
        let pool = schema::open_read_only(&path).await?;
        let mut transaction = pool.begin().await?;
        if !schema::inspect_workspace(&mut transaction, &path).await? {
            return Err(Error::InvalidWorkspaceSchema(
                "Open this workspace in RAbbitDen to update it before reading the Blind choice.",
            ));
        }
        let mode = read(&mut transaction).await?;
        transaction.commit().await?;
        Ok(mode)
    }

    /// Turn Blind on or off. Saving the current choice again leaves it unchanged.
    pub async fn set_blind_mode(&self, enabled: bool) -> Result<BlindMode> {
        let library = self.open().await?;
        let mut write = library.pool.begin_with("BEGIN IMMEDIATE").await?;
        let current = read(&mut write).await?;
        if current.enabled == enabled && current.updated_at.is_some() {
            write.commit().await?;
            return Ok(current);
        }
        let now = Timestamp::now().to_string();
        sqlx::query!(
            "INSERT INTO blind_mode (singleton, enabled, updated_at) VALUES (1, ?, ?)
             ON CONFLICT (singleton) DO UPDATE SET enabled = excluded.enabled,
                                                   updated_at = excluded.updated_at",
            enabled,
            now,
        )
        .execute(&mut *write)
        .await?;
        let saved = read(&mut write).await?;
        write.commit().await?;
        Ok(saved)
    }
}

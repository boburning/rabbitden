use crate::{Error, Library, Result};
use serde::{Deserialize, Serialize};
use std::num::NonZeroU32;

/// A player choice. An emulator can report a different observed mode.
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayMode {
    Casual,
    Hardcore,
}

impl PlayMode {
    pub(super) fn stored_value(self) -> &'static str {
        match self {
            Self::Casual => "casual",
            Self::Hardcore => "hardcore",
        }
    }

    pub(super) fn from_name(value: &str) -> Option<Self> {
        match value {
            "casual" => Some(Self::Casual),
            "hardcore" => Some(Self::Hardcore),
            _ => None,
        }
    }

    fn from_stored(value: Option<&str>) -> Result<Option<Self>> {
        value
            .map(|name| {
                Self::from_name(name)
                    .ok_or_else(|| Error::InvalidStoredValue("Invalid saved launch mode".into()))
            })
            .transpose()
    }
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchModePreference {
    pub game_id: Option<NonZeroU32>,
    pub workspace_default: Option<PlayMode>,
    pub game_override: Option<PlayMode>,
    pub preferred_mode: Option<PlayMode>,
}

impl Library {
    /// Return the saved choice for a RetroAchievements game or the workspace default.
    pub async fn launch_mode_preference(
        &self,
        game_id: Option<NonZeroU32>,
    ) -> Result<LaunchModePreference> {
        let stored_id = game_id.map(|id| i64::from(id.get()));
        let row = sqlx::query!(
            "SELECT (SELECT mode FROM workspace_launch_mode WHERE singleton = 1) AS 'workspace_default?',
                    (SELECT mode FROM game_launch_modes WHERE game_id = ?) AS 'game_override?'",
            stored_id
        )
        .fetch_one(&self.pool)
        .await?;
        let workspace_default = PlayMode::from_stored(row.workspace_default.as_deref())?;
        let game_override = PlayMode::from_stored(row.game_override.as_deref())?;
        Ok(LaunchModePreference {
            game_id,
            workspace_default,
            game_override,
            preferred_mode: game_override.or(workspace_default),
        })
    }

    /// Save an explicit choice. Clearing a game override restores inheritance.
    pub async fn save_launch_mode(
        &self,
        game_id: Option<NonZeroU32>,
        choice: Option<PlayMode>,
    ) -> Result<()> {
        match (game_id, choice) {
            (None, Some(mode)) => {
                let mode = mode.stored_value();
                sqlx::query!(
                    "INSERT INTO workspace_launch_mode (singleton, mode) VALUES (1, ?)
                     ON CONFLICT(singleton) DO UPDATE SET mode = excluded.mode",
                    mode
                )
                .execute(&self.pool)
                .await?;
            }
            (Some(game_id), Some(mode)) => {
                let game_id = i64::from(game_id.get());
                let mode = mode.stored_value();
                sqlx::query!(
                    "INSERT INTO game_launch_modes (game_id, mode) VALUES (?, ?)
                     ON CONFLICT(game_id) DO UPDATE SET mode = excluded.mode",
                    game_id,
                    mode
                )
                .execute(&self.pool)
                .await?;
            }
            (Some(game_id), None) => {
                let game_id = i64::from(game_id.get());
                sqlx::query!("DELETE FROM game_launch_modes WHERE game_id = ?", game_id)
                    .execute(&self.pool)
                    .await?;
            }
            (None, None) => {
                sqlx::query!("DELETE FROM workspace_launch_mode WHERE singleton = 1")
                    .execute(&self.pool)
                    .await?;
            }
        }
        Ok(())
    }
}

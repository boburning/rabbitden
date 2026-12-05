use crate::{Result, ra_web_api::RaPublicClient};
use jiff::Timestamp;
use serde::Serialize;
use std::path::Path;

mod cache;
mod http;
#[cfg(test)]
mod tests;

const MAX_ICON_BYTES: usize = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameIconMode {
    CacheOnly,
    Refresh,
    Revalidate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GameIconState {
    NoReference,
    SourceChanged,
    Uncached,
    Cached,
    Downloaded,
    Revalidated,
    Deferred,
    Expired,
    Missing,
    RateLimited,
    InvalidImage,
    Unavailable,
}

impl GameIconState {
    pub const fn message(self) -> &'static str {
        match self {
            Self::NoReference => "The saved catalog has no icon for this game.",
            Self::SourceChanged => {
                "The saved icon changed. Read the current catalog and try again."
            }
            Self::Uncached => "The icon is not in the private cache.",
            Self::Cached => "The icon is available in the private cache.",
            Self::Downloaded => "Downloaded the official game icon.",
            Self::Revalidated => "RetroAchievements confirmed the cached icon.",
            Self::Deferred => "Another icon refresh is in progress. Try again shortly.",
            Self::Expired => "Refresh the cached icon before using it.",
            Self::Missing => "RetroAchievements did not return an icon for this game.",
            Self::RateLimited => {
                "RetroAchievements asked the icon cache to wait before trying again."
            }
            Self::InvalidImage => "The icon failed validation.",
            Self::Unavailable => "The icon service is currently unavailable.",
        }
    }
}

/// Result for one catalog game. Bytes stay in Rust for an authorized local consumer.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameIcon {
    pub system_id: u32,
    pub game_id: u32,
    pub state: GameIconState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capture_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_bytes: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_at_epoch_seconds: Option<i64>,
    #[serde(skip)]
    pub png: Option<Vec<u8>>,
}

impl GameIcon {
    pub(crate) fn new(system_id: u32, game_id: u32, state: GameIconState) -> Self {
        Self {
            system_id,
            game_id,
            state,
            source_path: None,
            capture_sha256: None,
            image_sha256: None,
            size_bytes: None,
            retry_at_epoch_seconds: None,
            png: None,
        }
    }

    fn image(&mut self, png: Option<Vec<u8>>, sha256: Option<String>) {
        self.size_bytes = png.as_ref().map(Vec::len);
        self.image_sha256 = sha256;
        self.png = png;
    }

    pub(crate) async fn resolve(
        mut self,
        root: &Path,
        client: &RaPublicClient,
        mode: GameIconMode,
    ) -> Result<Self> {
        let Some(path) = self.source_path.as_deref() else {
            return Ok(self);
        };
        let online = mode != GameIconMode::CacheOnly;
        let Some(mut cache) = cache::Cache::open(root, online).await? else {
            return Ok(self);
        };
        let refresh = if online { cache.try_refresh()? } else { None };
        let now = Timestamp::now();
        let (mut previous, corrupt) = match cache.record(path, now.as_millisecond()).await? {
            Some(record) if record.verified() => (Some(record), false),
            Some(_) => (None, true),
            None => (None, false),
        };
        if mode != GameIconMode::Revalidate
            && let Some(record) = previous.take_if(|record| record.expires > now.as_second())
        {
            self.state = if record.png.is_some() {
                GameIconState::Cached
            } else {
                GameIconState::Missing
            };
            self.image(record.png, record.sha256);
            return Ok(self);
        }
        if !online {
            self.state = if corrupt {
                GameIconState::InvalidImage
            } else if previous.is_some() {
                GameIconState::Expired
            } else {
                GameIconState::Uncached
            };
            return Ok(self);
        }
        // Hold the lock from before the cache read through publication. Other
        // processes can still read a fresh cache entry while a request runs.
        let Some(_refresh) = refresh else {
            self.state = GameIconState::Deferred;
            if let Some(record) =
                previous.filter(|record| record.expires > Timestamp::now().as_second())
            {
                self.image(record.png, record.sha256);
            }
            return Ok(self);
        };
        if let Some(retry_at) = cache
            .retry_at()
            .await?
            .filter(|retry| *retry > now.as_second())
        {
            self.state = GameIconState::RateLimited;
            self.retry_at_epoch_seconds = Some(retry_at);
            if let Some(record) =
                previous.filter(|record| record.expires > Timestamp::now().as_second())
            {
                self.image(record.png, record.sha256);
            }
            return Ok(self);
        }

        let previous_image = previous.as_ref().filter(|record| record.png.is_some());
        match http::fetch(client, path, previous_image).await {
            http::Fetch::Image(bytes, policy) => {
                let digest = cache::fingerprint(&bytes);
                cache
                    .replace(
                        path,
                        now.as_millisecond(),
                        Some(&bytes),
                        Some(&digest),
                        &policy,
                    )
                    .await?;
                self.state = GameIconState::Downloaded;
                self.image(Some(bytes), Some(digest));
            }
            http::Fetch::Unchanged(policy) => {
                let Some(record) = previous.take() else {
                    self.state = GameIconState::Unavailable;
                    return Ok(self);
                };
                cache
                    .replace(
                        path,
                        now.as_millisecond(),
                        record.png.as_deref(),
                        record.sha256.as_deref(),
                        &policy,
                    )
                    .await?;
                self.state = GameIconState::Revalidated;
                self.image(record.png, record.sha256);
            }
            http::Fetch::Missing(policy) => {
                cache
                    .replace(path, now.as_millisecond(), None, None, &policy)
                    .await?;
                self.state = GameIconState::Missing;
            }
            http::Fetch::RateLimited(retry_at) => {
                cache.limit(retry_at).await?;
                self.retry_at_epoch_seconds = Some(retry_at);
                self.state = GameIconState::RateLimited;
            }
            http::Fetch::Failed(state) => self.state = state,
        }
        if matches!(
            self.state,
            GameIconState::Unavailable | GameIconState::InvalidImage | GameIconState::RateLimited
        ) && let Some(record) =
            previous.filter(|record| record.expires > Timestamp::now().as_second())
        {
            self.image(record.png, record.sha256);
        }
        Ok(self)
    }
}

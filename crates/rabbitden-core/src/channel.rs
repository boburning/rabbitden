use directories::BaseDirs;
use std::path::PathBuf;

const STABLE_ID: &str = "io.github.boburning.rabbitden";
const PREVIEW_ID: &str = "io.github.boburning.rabbitden.preview";

/// Selects an application identity and its platform-local storage namespace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Stable,
    Preview,
}

impl Channel {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Preview => "preview",
        }
    }

    pub const fn application_id(self) -> &'static str {
        match self {
            Self::Stable => STABLE_ID,
            Self::Preview => PREVIEW_ID,
        }
    }

    /// A native package with an unknown identity cannot open either channel.
    pub fn from_application_id(identifier: &str) -> Option<Self> {
        match identifier {
            STABLE_ID => Some(Self::Stable),
            PREVIEW_ID => Some(Self::Preview),
            _ => None,
        }
    }

    /// Resolve default channel paths without creating or migrating them.
    pub fn directories(self) -> Option<ChannelDirectories> {
        let base = BaseDirs::new()?;
        let id = self.application_id();
        Some(ChannelDirectories {
            data: base.data_local_dir().join(id).join("data"),
            config: base.config_dir().join(id).join("config"),
            cache: base.cache_dir().join(id).join("cache"),
        })
    }
}

#[derive(Debug)]
pub struct ChannelDirectories {
    pub data: PathBuf,
    pub config: PathBuf,
    pub cache: PathBuf,
}

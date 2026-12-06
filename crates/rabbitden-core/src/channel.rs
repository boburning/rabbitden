use crate::{
    Error, Library, Result, WorkspaceBackup, backup,
    paths::{open_no_follow, workspace_files},
};
use directories::BaseDirs;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

const STABLE_ID: &str = "io.github.boburning.rabbitden";
const PREVIEW_ID: &str = "io.github.boburning.rabbitden.preview";
pub(crate) const DATABASE: &str = "library.sqlite3";

#[cfg(windows)]
pub(crate) struct WindowsChannelDirectory {
    pub(crate) path: PathBuf,
    _directory: fs::File,
    _namespace: fs::File,
}

#[cfg(all(windows, target_arch = "x86_64"))]
impl WindowsChannelDirectory {
    pub(crate) fn directory(&self) -> &fs::File {
        &self._directory
    }
}

pub(crate) fn is_default_workspace_directory(selected: &same_file::Handle) -> Result<bool> {
    for paths in [Channel::Stable, Channel::Preview]
        .into_iter()
        .filter_map(Channel::directories)
    {
        let canonical = match fs::canonicalize(&paths.data) {
            Ok(path) => path,
            Err(error) if path_missing(&error) => continue,
            Err(error) => return Err(path_error(&paths.data, error)),
        };
        match open_no_follow(&canonical).and_then(same_file::Handle::from_file) {
            Ok(handle) if selected == &handle => return Ok(true),
            Ok(_) => {}
            Err(error) if path_missing(&error) => {}
            Err(error) => return Err(path_error(&canonical, error)),
        }
    }
    Ok(false)
}

/// Selects an application identity and its platform-local storage namespace.
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename = "WorkspaceChannel", rename_all = "snake_case")]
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

    /// Reject a linked namespace before starting a desktop runtime.
    pub fn validate_namespace(self) -> Result<()> {
        self.directories()
            .ok_or(Error::DataDirectoryUnavailable)?
            .validate_namespaces()
    }

    /// Create the cache and pin its directories while using their paths.
    #[cfg(windows)]
    pub(crate) fn hold_local_cache(self) -> Result<WindowsChannelDirectory> {
        let paths = self.directories().ok_or(Error::DataDirectoryUnavailable)?;
        hold_channel_directory(&paths.cache, true)
    }

    #[cfg(all(windows, target_arch = "x86_64"))]
    pub(crate) fn open_local_cache(self) -> Result<Option<WindowsChannelDirectory>> {
        let paths = self.directories().ok_or(Error::DataDirectoryUnavailable)?;
        match hold_channel_directory(&paths.cache, false) {
            Err(Error::Io { source, .. }) if path_missing(&source) => Ok(None),
            result => result.map(Some),
        }
    }

    #[cfg(all(windows, target_arch = "x86_64"))]
    pub(crate) fn hold_emulator_config(
        self,
        create: bool,
    ) -> Result<Option<WindowsChannelDirectory>> {
        let paths = self.directories().ok_or(Error::DataDirectoryUnavailable)?;
        match hold_channel_directory(&paths.data.with_file_name("device-config"), create) {
            Err(Error::Io { source, .. }) if !create && path_missing(&source) => Ok(None),
            result => result.map(Some),
        }
    }

    /// Reject links on application-owned default paths before opening storage.
    pub(crate) fn checked_database_path(self) -> Result<PathBuf> {
        let paths = self.directories().ok_or(Error::DataDirectoryUnavailable)?;
        let database = paths.data.join(DATABASE);
        paths.validate_namespaces()?;
        for directory in [&paths.data, &paths.config, &paths.cache] {
            reject_link(directory)?;
        }
        let other = match self {
            Self::Stable => Self::Preview,
            Self::Preview => Self::Stable,
        };
        let base = BaseDirs::new().ok_or(Error::DataDirectoryUnavailable)?;
        let other_namespace = base.data_local_dir().join(other.application_id());
        let protected = [
            other_namespace.join("data"),
            base.data_local_dir().join("rabbitden"),
        ];
        // An empty directory can already alias another workspace, including
        // via a mount that has no symlink or reparse-point marker.
        let protected_directories = protected
            .iter()
            .map(PathBuf::as_path)
            .chain([other_namespace.as_path(), base.data_local_dir()]);
        if let Some(namespace) = paths.data.parent() {
            reject_shared_path(namespace, protected_directories.clone())?;
        }
        reject_shared_path(&paths.data, protected_directories)?;
        for file in workspace_files(&database) {
            reject_link(&file)?;
            if file.is_file() {
                reject_shared_path(
                    &file,
                    protected
                        .iter()
                        .flat_map(|directory| workspace_files(&directory.join(DATABASE))),
                )?;
            }
        }
        Ok(database)
    }
}

// A redirected Windows user cache can add a package prefix to the launch path.
#[cfg(any(windows, all(target_os = "linux", target_arch = "x86_64")))]
pub(crate) const RETROARCH_WORKSPACE_NAMESPACE: &str = "RAbbitDen-RetroArch";

/// The user-local cache base and the stable key for an already opened database.
#[cfg(any(windows, all(target_os = "linux", target_arch = "x86_64")))]
pub(crate) fn explicit_workspace_cache(database: &Path) -> Result<(PathBuf, String)> {
    let base = BaseDirs::new().ok_or(Error::DataDirectoryUnavailable)?;
    Ok((
        base.cache_dir().to_owned(),
        workspace_scope_digest(database),
    ))
}

#[cfg(any(
    feature = "native-credentials",
    windows,
    all(target_os = "linux", target_arch = "x86_64")
))]
pub(crate) fn workspace_scope_digest(path: &Path) -> String {
    use sha2::{Digest, Sha256};

    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        hex::encode(Sha256::digest(path.as_os_str().as_bytes()))
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let mut digest = Sha256::new();
        for unit in path.as_os_str().encode_wide() {
            digest.update(unit.to_le_bytes());
        }
        hex::encode(digest.finalize())
    }
    #[cfg(not(any(unix, windows)))]
    {
        hex::encode(Sha256::digest(path.as_os_str().as_encoded_bytes()))
    }
}

#[cfg(windows)]
fn explicit_cache_directory(database: &Path, namespace: &str) -> Result<PathBuf> {
    let (base, workspace) = explicit_workspace_cache(database)?;
    Ok(base.join(namespace).join(workspace))
}

#[cfg(windows)]
pub(crate) fn hold_retroarch_cache(
    channel: Option<Channel>,
    database: &Path,
) -> Result<WindowsChannelDirectory> {
    hold_emulator_cache(channel, database, RETROARCH_WORKSPACE_NAMESPACE)
}

#[cfg(windows)]
pub(crate) fn hold_emulator_cache(
    channel: Option<Channel>,
    database: &Path,
    explicit_namespace: &str,
) -> Result<WindowsChannelDirectory> {
    match channel {
        Some(channel) => channel.hold_local_cache(),
        None => hold_channel_directory(
            &explicit_cache_directory(database, explicit_namespace)?,
            true,
        ),
    }
}

#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) fn open_retroarch_cache(
    location: &LibraryLocation,
) -> Result<Option<WindowsChannelDirectory>> {
    match location {
        LibraryLocation::Channel(channel) => channel.open_local_cache(),
        LibraryLocation::Explicit(database) => {
            match hold_channel_directory(
                &explicit_cache_directory(database, RETROARCH_WORKSPACE_NAMESPACE)?,
                false,
            ) {
                Err(Error::Io { source, .. }) if path_missing(&source) => Ok(None),
                result => result.map(Some),
            }
        }
    }
}

#[cfg(windows)]
fn hold_channel_directory(directory: &Path, create: bool) -> Result<WindowsChannelDirectory> {
    use crate::paths::hold_existing_directory;

    let namespace = directory.parent().ok_or(Error::DataDirectoryUnavailable)?;
    if create {
        fs::create_dir_all(namespace).map_err(|error| path_error(namespace, error))?;
    }
    let namespace_guard =
        hold_existing_directory(namespace).map_err(|error| path_error(namespace, error))?;
    if create {
        fs::create_dir_all(directory).map_err(|error| path_error(directory, error))?;
    }
    let directory_guard =
        hold_existing_directory(directory).map_err(|error| path_error(directory, error))?;
    let path = fs::canonicalize(directory).map_err(|error| path_error(directory, error))?;
    Ok(WindowsChannelDirectory {
        path,
        _directory: directory_guard,
        _namespace: namespace_guard,
    })
}

fn reject_shared_path(
    path: &Path,
    protected: impl IntoIterator<Item = impl AsRef<Path>>,
) -> Result<()> {
    let Some(selected) = existing_storage_identity(path)? else {
        return Ok(());
    };
    for other in protected {
        if existing_storage_identity(other.as_ref())?.as_ref() == Some(&selected) {
            return Err(link_error(path));
        }
    }
    Ok(())
}

#[cfg(unix)]
type StorageIdentity = (u64, u64);
#[cfg(windows)]
type StorageIdentity = same_file::Handle;

fn existing_storage_identity(path: &Path) -> Result<Option<StorageIdentity>> {
    let read = || -> io::Result<_> {
        let resolved = fs::canonicalize(path)?;
        let metadata = resolved.symlink_metadata()?;
        if !(metadata.is_file() || metadata.is_dir()) {
            return Ok(None);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;

            // A raw close would release this process's existing SQLite locks.
            Ok(Some((metadata.dev(), metadata.ino())))
        }
        #[cfg(windows)]
        {
            // Do not block on a special file substituted after the metadata read.
            let file = open_no_follow(&resolved)?;
            same_file::Handle::from_file(file).map(Some)
        }
    };
    match read() {
        Ok(handle) => Ok(handle),
        // A destination may not exist yet. SQLite can also remove sidecars.
        Err(source) if path_missing(&source) => Ok(None),
        Err(source) => Err(path_error(path, source)),
    }
}

#[derive(Debug)]
pub struct ChannelDirectories {
    pub data: PathBuf,
    pub config: PathBuf,
    pub cache: PathBuf,
}

impl ChannelDirectories {
    fn validate_namespaces(&self) -> Result<()> {
        for directory in [&self.data, &self.config, &self.cache] {
            if let Some(namespace) = directory.parent() {
                reject_link(namespace)?;
            }
        }
        Ok(())
    }
}

/// The workspace selected by a package or an explicit local path.
pub enum LibraryLocation {
    Channel(Channel),
    Explicit(PathBuf),
}

impl LibraryLocation {
    /// Export desktop identity anchors from an existing workspace.
    pub async fn export_portable_library(
        &self,
        output: impl AsRef<Path>,
    ) -> Result<crate::PortableLibrary> {
        let path = match self {
            Self::Channel(channel) => channel.checked_database_path()?,
            Self::Explicit(path) => {
                std::fs::canonicalize(path).map_err(|error| backup::file_error(path, error))?
            }
        };
        crate::transfer::export(&path, output.as_ref()).await
    }

    pub async fn open(&self) -> Result<Library> {
        match self {
            Self::Channel(channel) => Library::open(channel.checked_database_path()?).await,
            Self::Explicit(path) => Library::open(path).await,
        }
    }

    /// Copy a workspace that already exists without opening it for updates.
    pub async fn backup_workspace(&self, output: impl AsRef<Path>) -> Result<WorkspaceBackup> {
        let output = output.as_ref();
        match self {
            Self::Channel(channel) => {
                backup::create(&channel.checked_database_path()?, Some(*channel), output).await
            }
            Self::Explicit(path) => backup::create(path, None, output).await,
        }
    }
}

pub(crate) fn reject_link(path: &Path) -> Result<()> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(source) if path_missing(&source) => return Ok(()),
        Err(source) => return Err(path_error(path, source)),
    };
    #[cfg(windows)]
    let linked = {
        use std::os::windows::fs::MetadataExt;
        // FILE_ATTRIBUTE_REPARSE_POINT also covers directory junctions.
        metadata.file_attributes() & 0x0400 != 0
    };
    #[cfg(not(windows))]
    let linked = metadata.file_type().is_symlink();
    if linked {
        return Err(link_error(path));
    }
    Ok(())
}

fn path_missing(source: &io::Error) -> bool {
    matches!(
        source.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}

fn link_error(path: &Path) -> Error {
    path_error(
        path,
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "The default channel path points to linked storage",
        ),
    )
}

fn path_error(path: &Path, source: io::Error) -> Error {
    Error::Io {
        path: path.into(),
        source,
    }
}

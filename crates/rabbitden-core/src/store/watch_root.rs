use crate::{
    Error, Library, Result, ScanReport,
    paths::{SCAN_SCRATCH_PREFIX, verify_saved_root_path, workspace_files},
    scan::{self, ScanTarget, watched_desktop_binding},
    scanner::{WatchAnchor, open_watch_anchor},
};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

/// The saved binding and current directory identity for one foreground watch.
/// A watch must be selected again after relocation or replacement.
#[derive(Clone)]
pub struct DesktopWatchRoot {
    pub(crate) root_id: String,
    pub(crate) path: PathBuf,
    rebind_sequence: Option<i64>,
    replacement_generation: i64,
    pub(crate) anchor: Arc<WatchAnchor>,
    database: PathBuf,
    workspace_files: [PathBuf; 6],
}

impl DesktopWatchRoot {
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Filter events from the watch's own database, sidecars, and scan scratch.
    pub fn ignores_notification(&self, path: &Path, directory_notice: bool) -> bool {
        let workspace = self.database.parent();
        self.workspace_files.iter().any(|file| file == path)
            || (directory_notice && workspace == Some(path))
            || (path.parent() == workspace
                && path.file_name().is_some_and(|name| {
                    name.as_encoded_bytes()
                        .starts_with(SCAN_SCRATCH_PREFIX.as_bytes())
                }))
    }

    pub(crate) async fn require_current_binding(&self, pool: &sqlx::SqlitePool) -> Result<()> {
        let (stored, rebind_sequence, replacement_generation) =
            watched_desktop_binding(pool, &self.root_id).await?;
        if Path::new(&stored) != self.path
            || rebind_sequence != self.rebind_sequence
            || replacement_generation != self.replacement_generation
        {
            return Err(Error::RootBindingChanged);
        }
        Ok(())
    }
}

impl Library {
    /// Inspect a registered desktop root before scheduling background refreshes.
    /// The adapter owns notification collection and the watch's lifetime.
    pub async fn review_watch_root(&self, root_id: &str) -> Result<DesktopWatchRoot> {
        let (path, rebind_sequence, replacement_generation) =
            watched_desktop_binding(&self.pool, root_id).await?;
        let path = PathBuf::from(path);
        let read_error = |source| Error::ScanSource {
            path: path.clone(),
            source,
        };
        verify_saved_root_path(&path)?;
        let anchor = open_watch_anchor(&path).map_err(read_error)?;
        verify_saved_root_path(&path)?;
        let database = self.database_path().to_owned();
        Ok(DesktopWatchRoot {
            root_id: root_id.into(),
            path,
            rebind_sequence,
            replacement_generation,
            anchor: Arc::new(anchor),
            workspace_files: workspace_files(&database),
            database,
        })
    }

    /// Whether the watch still belongs to the registered workspace and folder binding.
    pub async fn watch_binding_is_current(&self, root: &DesktopWatchRoot) -> Result<bool> {
        if self.database_path() != root.database {
            return Ok(false);
        }
        match root.require_current_binding(&self.pool).await {
            Ok(()) => Ok(true),
            Err(Error::RootBindingChanged | Error::RootNotFound(_)) => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Refresh only while the originally chosen binding and directory still match.
    pub async fn refresh_watched_root(&self, root: &DesktopWatchRoot) -> Result<ScanReport> {
        if self.database_path() != root.database {
            return Err(Error::RootBindingChanged);
        }
        scan::schedule(
            &self.pool,
            self.database_path(),
            &self.scan_updates,
            ScanTarget::Watch(Box::new(root.clone())),
            None,
        )
        .await
    }
}

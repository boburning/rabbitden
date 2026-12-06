use crate::{AppState, CommandError};
use serde::Serialize;
use specta::Type;
use tauri::State;

#[cfg_attr(
    not(any(target_os = "linux", target_os = "macos", windows)),
    allow(dead_code, reason = "shared command types include desktop-only states")
)]
#[derive(Clone, Default, Serialize, Type)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub(crate) enum FolderWatchStatus {
    #[default]
    Idle,
    Watching {
        root_id: String,
        notifications: bool,
    },
    Stopping {
        root_id: String,
    },
    Stopped {
        root_id: String,
        message: String,
    },
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn get_folder_watch(
    state: State<'_, AppState>,
) -> Result<FolderWatchStatus, CommandError> {
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    {
        let Some(library) = state.library.get() else {
            return Ok(FolderWatchStatus::Idle);
        };
        state.folder_watch.status(library).await
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = state;
        Ok(FolderWatchStatus::Idle)
    }
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn start_folder_watch(
    state: State<'_, AppState>,
    root_id: String,
) -> Result<FolderWatchStatus, CommandError> {
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    {
        let library = state.library().await?;
        state.folder_watch.start(library, root_id).await
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = (state, root_id);
        Ok(FolderWatchStatus::Idle)
    }
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn stop_folder_watch(
    state: State<'_, AppState>,
    root_id: String,
) -> Result<FolderWatchStatus, CommandError> {
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    {
        Ok(state.folder_watch.stop(&root_id).await)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = (state, root_id);
        Ok(FolderWatchStatus::Idle)
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
pub(crate) use desktop::FolderWatch;

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
mod desktop {
    use super::{CommandError, FolderWatchStatus};
    use rabbitden_core::{DesktopNotifications, DesktopWatchRoot, Error, Library};
    use std::{sync::Arc, time::Duration};
    use tokio::{
        sync::{Mutex, oneshot},
        time::sleep,
    };

    const RECONCILE_INTERVAL: Duration = Duration::from_secs(900);
    const BUSY_DELAY: Duration = Duration::from_secs(2);

    #[derive(Default)]
    struct Watch {
        status: FolderWatchStatus,
        stop: Option<oneshot::Sender<()>>,
        root: Option<DesktopWatchRoot>,
        binding_changed: bool,
    }

    #[derive(Default)]
    pub(crate) struct FolderWatch(Arc<Mutex<Watch>>);

    impl FolderWatch {
        pub(super) async fn status(
            &self,
            library: &Library,
        ) -> Result<FolderWatchStatus, CommandError> {
            let mut watch = self.0.lock().await;
            if let FolderWatchStatus::Watching { root_id, .. } = &watch.status
                && let Some(root) = &watch.root
                && !library
                    .watch_binding_is_current(root)
                    .await
                    .map_err(CommandError::inventory)?
            {
                let root_id = root_id.clone();
                watch.binding_changed = true;
                watch.stop(&root_id);
            }
            Ok(watch.status.clone())
        }

        pub(super) async fn start(
            &self,
            library: &Library,
            root_id: String,
        ) -> Result<FolderWatchStatus, CommandError> {
            let mut watch = self.0.lock().await;
            if matches!(
                watch.status,
                FolderWatchStatus::Watching { .. } | FolderWatchStatus::Stopping { .. }
            ) {
                return Ok(watch.status.clone());
            }
            let root = library
                .review_watch_root(&root_id)
                .await
                .map_err(CommandError::inventory)?;
            let watched_root = root.clone();
            let notifications = tokio::task::spawn_blocking(move || {
                DesktopNotifications::subscribe(watched_root)
                    .unwrap_or_else(|_| DesktopNotifications::periodic_only())
            })
            .await
            .map_err(Error::from)
            .map_err(CommandError::inventory)?;
            let (stop, stopping) = oneshot::channel();
            watch.status = FolderWatchStatus::Watching {
                root_id: root_id.clone(),
                notifications: notifications.has_notifications(),
            };
            watch.stop = Some(stop);
            watch.root = Some(root.clone());
            let state = Arc::clone(&self.0);
            let library = library.clone();
            tauri::async_runtime::spawn(async move {
                let result = refresh_while_watching(&library, &root, notifications, stopping).await;
                let mut watch = state.lock().await;
                watch.stop = None;
                watch.root = None;
                let binding_changed = std::mem::take(&mut watch.binding_changed);
                watch.status = match result {
                    Ok(()) if binding_changed => FolderWatchStatus::Stopped {
                        root_id,
                        message: Error::RootBindingChanged.to_string(),
                    },
                    Ok(()) => FolderWatchStatus::Idle,
                    Err(error) => FolderWatchStatus::Stopped {
                        root_id,
                        message: error.to_string(),
                    },
                };
            });
            Ok(watch.status.clone())
        }

        pub(super) async fn stop(&self, root_id: &str) -> FolderWatchStatus {
            let mut watch = self.0.lock().await;
            watch.stop(root_id);
            watch.status.clone()
        }
    }

    impl Watch {
        fn stop(&mut self, root_id: &str) {
            if matches!(&self.status, FolderWatchStatus::Watching { root_id: current, .. } if current == root_id)
                && let Some(stop) = self.stop.take()
            {
                self.status = FolderWatchStatus::Stopping {
                    root_id: root_id.to_owned(),
                };
                let _ = stop.send(());
            }
        }
    }

    async fn refresh_while_watching(
        library: &Library,
        root: &DesktopWatchRoot,
        mut notifications: DesktopNotifications,
        mut stopping: oneshot::Receiver<()>,
    ) -> rabbitden_core::Result<()> {
        loop {
            // Finish an already-started scan so its normal publication or cancellation can settle.
            if !matches!(
                stopping.try_recv(),
                Err(oneshot::error::TryRecvError::Empty)
            ) {
                return Ok(());
            }
            match library.refresh_watched_root(root).await {
                Ok(_) => {
                    tokio::select! {
                        biased;
                        _ = &mut stopping => return Ok(()),
                        _ = notifications.next(RECONCILE_INTERVAL) => {}
                    }
                }
                Err(Error::ScanInProgress) => {
                    tokio::select! {
                        biased;
                        _ = &mut stopping => return Ok(()),
                        () = sleep(BUSY_DELAY) => {}
                    }
                }
                Err(error) => return Err(error),
            }
        }
    }
}

//! Shared desktop filesystem notifications for a reviewed folder binding.

use crate::DesktopWatchRoot;
use notify::{
    Config, EventKind, RecommendedWatcher, RecursiveMode, Watcher,
    event::{EventKindMask, ModifyKind},
};
use serde::Serialize;
use std::time::Duration;
use tokio::{sync::mpsc, time::sleep};

const EVENT_DELAY: Duration = Duration::from_millis(400);

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DesktopWatchTrigger {
    Startup,
    Notification,
    Periodic,
}

/// Delivers coalesced hints. The caller decides when to refresh and when to stop.
pub struct DesktopNotifications {
    source: Option<(RecommendedWatcher, mpsc::Receiver<()>)>,
}

impl DesktopNotifications {
    pub fn subscribe(root: DesktopWatchRoot) -> std::result::Result<Self, notify::Error> {
        let path = root.path().to_owned();
        // One pending hint covers a burst. All hints trigger ordinary reconciliation.
        let (sender, notifications) = mpsc::channel(1);
        let mut watcher = RecommendedWatcher::new(
            move |result: notify::Result<notify::Event>| {
                if result.as_ref().is_ok_and(|event| {
                    // Some backends report the scratch file's parent as modified.
                    let directory_notice = matches!(
                        event.kind,
                        EventKind::Modify(ModifyKind::Any | ModifyKind::Metadata(_))
                    );
                    !event.need_rescan()
                        && !event.paths.is_empty()
                        && event
                            .paths
                            .iter()
                            .all(|path| root.ignores_notification(path, directory_notice))
                }) {
                    return;
                }
                let _ = sender.try_send(());
            },
            Config::default()
                .with_follow_symlinks(false)
                .with_event_kinds(EventKindMask::CORE),
        )?;
        watcher.watch(&path, RecursiveMode::Recursive)?;
        Ok(Self {
            source: Some((watcher, notifications)),
        })
    }

    pub fn periodic_only() -> Self {
        Self { source: None }
    }

    pub fn has_notifications(&self) -> bool {
        self.source.is_some()
    }

    pub async fn next(&mut self, interval: Duration) -> DesktopWatchTrigger {
        let Some((_, notifications)) = &mut self.source else {
            sleep(interval).await;
            return DesktopWatchTrigger::Periodic;
        };
        tokio::select! {
            notice = notifications.recv() => {
                if notice.is_none() {
                    self.source = None;
                    sleep(interval).await;
                    return DesktopWatchTrigger::Periodic;
                }
                sleep(EVENT_DELAY).await;
                let _ = notifications.try_recv();
                DesktopWatchTrigger::Notification
            }
            () = sleep(interval) => DesktopWatchTrigger::Periodic,
        }
    }
}

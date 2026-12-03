use notify::{
    Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher,
    event::{EventKindMask, ModifyKind},
};
use rabbitden_core::{DesktopWatchRoot, Error, Library, Result, ScanReport};
use serde::Serialize;
use std::{cell::Cell, path::PathBuf, time::Duration};
use tokio::{pin, signal, sync::mpsc, time::sleep};

const EVENT_DELAY: Duration = Duration::from_millis(400);
const BUSY_DELAY: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Trigger {
    Startup,
    Notification,
    Periodic,
}

#[derive(Serialize)]
struct WatchReport {
    trigger: Trigger,
    scan: ScanReport,
}

pub(super) async fn run(
    library: &Library,
    root_id: &str,
    interval: Duration,
    periodic_only: bool,
    json: bool,
) -> Result<u8> {
    let root = library.review_watch_root(root_id).await?;
    // One pending hint is sufficient even under an event burst.
    let (sender, mut notifications) = mpsc::channel(1);
    let _watcher = if periodic_only {
        None
    } else {
        match native_notifications(root.clone(), sender.clone()) {
            Ok(watcher) => Some(watcher),
            Err(error) => {
                eprintln!(
                    "Filesystem notifications unavailable. Periodic checks will continue. {error}"
                );
                None
            }
        }
    };

    let stop = signal::ctrl_c();
    pin!(stop);
    let mut trigger = Trigger::Startup;
    loop {
        let started = Cell::new(false);
        let refresh = async {
            started.set(true);
            library.refresh_watched_root(&root).await
        };
        pin!(refresh);
        let (result, stopping) = tokio::select! {
            biased;
            stopped = &mut stop => {
                stopped.map_err(interrupt_error)?;
                if !started.get() {
                    return Ok(0);
                }
                (refresh.await, true)
            }
            result = &mut refresh => (result, false),
        };
        match result {
            Ok(scan) => {
                if json {
                    super::write_json(&WatchReport { trigger, scan }, true).map_err(|source| {
                        Error::Io {
                            path: PathBuf::from("stdout"),
                            source,
                        }
                    })?;
                } else {
                    super::scan_output(scan, false)?;
                }
            }
            Err(Error::ScanInProgress) if stopping => return Ok(0),
            Err(Error::ScanInProgress) => {
                tokio::select! {
                    biased;
                    stopped = &mut stop => {
                        stopped.map_err(interrupt_error)?;
                        return Ok(0);
                    }
                    () = sleep(BUSY_DELAY) => continue,
                }
            }
            Err(error) => return Err(error),
        }
        if stopping {
            return Ok(0);
        }
        trigger = tokio::select! {
            biased;
            stopped = &mut stop => {
                stopped.map_err(interrupt_error)?;
                return Ok(0);
            }
            _ = notifications.recv() => {
                tokio::select! {
                    biased;
                    stopped = &mut stop => {
                        stopped.map_err(interrupt_error)?;
                        return Ok(0);
                    }
                    () = sleep(EVENT_DELAY) => {}
                }
                let _ = notifications.try_recv();
                Trigger::Notification
            }
            () = sleep(interval) => Trigger::Periodic,
        };
    }
}

fn native_notifications(
    root: DesktopWatchRoot,
    sender: mpsc::Sender<()>,
) -> notify::Result<RecommendedWatcher> {
    let path = root.path().to_owned();
    let mut watcher = RecommendedWatcher::new(
        move |result: notify::Result<Event>| {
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
    Ok(watcher)
}

fn interrupt_error(source: std::io::Error) -> Error {
    Error::Io {
        path: PathBuf::from("Ctrl+C"),
        source,
    }
}

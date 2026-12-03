use notify::{Config, Event, RecommendedWatcher, RecursiveMode, Watcher, event::EventKindMask};
use rabbitden_core::{DesktopWatchRoot, Error, Library, Result, ScanReport};
use serde::Serialize;
use std::{path::PathBuf, time::Duration};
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
        let refresh = library.refresh_watched_root(&root);
        pin!(refresh);
        let (result, stopping) = tokio::select! {
            result = &mut refresh => (result, false),
            stopped = &mut stop => {
                stopped.map_err(interrupt_error)?;
                (refresh.await, true)
            }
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
                    () = sleep(BUSY_DELAY) => continue,
                    stopped = &mut stop => {
                        stopped.map_err(interrupt_error)?;
                        return Ok(0);
                    }
                }
            }
            Err(error) => return Err(error),
        }
        if stopping {
            return Ok(0);
        }
        trigger = tokio::select! {
            _ = notifications.recv() => {
                tokio::select! {
                    () = sleep(EVENT_DELAY) => {}
                    stopped = &mut stop => {
                        stopped.map_err(interrupt_error)?;
                        return Ok(0);
                    }
                }
                let _ = notifications.try_recv();
                Trigger::Notification
            }
            () = sleep(interval) => Trigger::Periodic,
            stopped = &mut stop => {
                stopped.map_err(interrupt_error)?;
                return Ok(0);
            }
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
                !event.need_rescan()
                    && !event.paths.is_empty()
                    && event
                        .paths
                        .iter()
                        .all(|path| root.ignores_notification(path))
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

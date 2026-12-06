use rabbitden_core::{
    DesktopNotifications, DesktopWatchTrigger, Error, Library, Result, ScanReport,
};
use serde::Serialize;
use std::{cell::Cell, path::PathBuf, time::Duration};
use tokio::{pin, signal, time::sleep};

const BUSY_DELAY: Duration = Duration::from_secs(2);

#[derive(Serialize)]
struct WatchReport {
    trigger: DesktopWatchTrigger,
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
    let mut notifications = if periodic_only {
        DesktopNotifications::periodic_only()
    } else {
        match DesktopNotifications::subscribe(root.clone()) {
            Ok(notifications) => notifications,
            Err(error) => {
                eprintln!(
                    "Filesystem notifications unavailable. Periodic checks will continue. {error}"
                );
                DesktopNotifications::periodic_only()
            }
        }
    };

    let stop = signal::ctrl_c();
    pin!(stop);
    let mut trigger = DesktopWatchTrigger::Startup;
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
            trigger = notifications.next(interval) => trigger,
        };
    }
}

fn interrupt_error(source: std::io::Error) -> Error {
    Error::Io {
        path: PathBuf::from("Ctrl+C"),
        source,
    }
}

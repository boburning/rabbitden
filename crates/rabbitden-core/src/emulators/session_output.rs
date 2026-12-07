use std::{io, process::ExitStatus, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncReadExt as _},
    time::timeout,
};

const LOG_CLOSE_TIMEOUT: Duration = Duration::from_secs(2);

// Keep reading after the retained prefix fills so a long session cannot block
// on a full pipe. Stop waiting for EOF if another process inherited the writer.
pub(super) async fn collect_exit(
    status: impl Future<Output = io::Result<ExitStatus>>,
    mut stderr: impl AsyncRead + Unpin,
    log: &mut Vec<u8>,
    limit: usize,
    // Called with the collected log after each read, so a caller can act on
    // a line while the emulator is still running.
    mut on_read: impl FnMut(&[u8]),
) -> io::Result<(ExitStatus, bool)> {
    let drain = async {
        let mut chunk = [0; 4096];
        loop {
            let read = stderr.read(&mut chunk).await?;
            if read == 0 {
                return Ok::<_, io::Error>(());
            }
            let remaining = limit + 1 - log.len();
            log.extend_from_slice(&chunk[..read.min(remaining)]);
            on_read(log);
        }
    };
    tokio::pin!(drain, status);
    tokio::select! {
        result = &mut drain => {
            result?;
            Ok((status.await?, true))
        }
        status = &mut status => {
            let status = status?;
            let log_complete = match timeout(LOG_CLOSE_TIMEOUT, &mut drain).await {
                Ok(result) => { result?; true }
                Err(_) => false,
            };
            Ok((status, log_complete))
        }
    }
}

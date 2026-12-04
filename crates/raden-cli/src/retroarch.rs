use rabbitden_core::{
    Channel, Error, Library, RaPreparation, RetroArchSaveCapture, RetroArchSelection,
    RetroArchSession, RetroArchSessionResult, run_retroarch_session,
};
use std::io;

pub(super) async fn run(
    library: &Library,
    channel: Channel,
    selection: RetroArchSelection<'_>,
    session: RetroArchSession,
    json: bool,
) -> Result<u8, Error> {
    let cancelled = interruptions().map_err(|source| Error::Io {
        path: selection.executable.to_owned(),
        source,
    })?;
    if !json {
        match session {
            RetroArchSession::HeadlessProbe => {}
            RetroArchSession::TemporaryPlay => eprintln!(
                "Temporary play discards progress. Close the RetroArch window to end the session."
            ),
            RetroArchSession::RecordLocalSave if selection.input_snapshot_id.is_none() => {
                eprintln!(
                    "Starts a fresh game. Close RetroArch normally to keep the save it writes."
                )
            }
            RetroArchSession::RecordLocalSave => eprintln!(
                "RADen will check the selected snapshot before play. Close RetroArch normally to keep the save it writes."
            ),
        }
    }
    let result = run_retroarch_session(library, channel, selection, session, cancelled).await?;
    if json {
        super::emit_json(&result)?;
    } else {
        print(&result);
    }
    let saved = matches!(
        &result,
        RetroArchSessionResult::ProcessExited { receipt }
            if matches!(receipt.save_capture, Some(RetroArchSaveCapture::Stored { .. }))
    );
    Ok(u8::from(
        !result.completed() || matches!(session, RetroArchSession::RecordLocalSave) && !saved,
    ))
}

fn print(result: &RetroArchSessionResult) {
    match result {
        RetroArchSessionResult::PreparationRefused { preparation } => match preparation.as_ref() {
            RaPreparation::CopyRejected { reason } => super::print_ra_probe(reason),
            RaPreparation::ListingUnverified { ra_hash } => {
                eprintln!("Hash {ra_hash} needs a unique match to the selected listing.");
            }
            _ => eprintln!("RADen could not prepare the temporary cartridge."),
        },
        RetroArchSessionResult::ProcessExited { receipt } => {
            if let Some(id) = &receipt.input_snapshot_id {
                println!("Supplied snapshot {id} to this RetroArch session.");
            }
            if let Some(code) = receipt.exit_code {
                println!("RetroArch exited with code {code}.");
            } else {
                println!("RetroArch ended without an exit code.");
            }
            if result.completed() {
                println!("RetroArch reported loading and running the verified cartridge.");
            } else {
                eprintln!("RADen could not confirm that RetroArch ran the cartridge.");
            }
            match &receipt.save_capture {
                Some(RetroArchSaveCapture::Stored { snapshot }) => {
                    println!("Stored the local save as snapshot {}.", snapshot.id);
                }
                Some(RetroArchSaveCapture::NoSaveReported) => {
                    eprintln!("RetroArch did not report writing a save.");
                }
                Some(RetroArchSaveCapture::IncompleteSession) => {
                    eprintln!("RADen could not verify a complete session for save capture.");
                }
                Some(RetroArchSaveCapture::Failed {
                    message,
                    retained_file,
                    ..
                }) => {
                    eprintln!("Could not store the new save. {message}");
                    if let Some(path) = retained_file {
                        eprintln!("Kept a recovery copy at {path}.");
                    }
                }
                None => {}
            }
            if let Some(message) = &receipt.cleanup_warning {
                eprintln!("Could not finish cleaning the session files. {message}");
            }
        }
        RetroArchSessionResult::TimedOut => {
            eprintln!("RetroArch did not exit before the probe timed out.");
        }
        RetroArchSessionResult::Interrupted => eprintln!("The RetroArch session was interrupted."),
    }
}

#[cfg(target_os = "linux")]
fn interruptions() -> io::Result<impl Future<Output = ()>> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    Ok(async move {
        tokio::select! {
            _ = interrupt.recv() => {},
            _ = terminate.recv() => {},
        }
    })
}

#[cfg(windows)]
fn interruptions() -> io::Result<impl Future<Output = ()>> {
    use tokio::signal::windows::{ctrl_break, ctrl_c};
    let mut interrupt = ctrl_c()?;
    let mut terminate = ctrl_break()?;
    Ok(async move {
        tokio::select! {
            _ = interrupt.recv() => {},
            _ = terminate.recv() => {},
        }
    })
}

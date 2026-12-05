use super::emulator_signals::interruptions;
use rabbitden_core::{
    Channel, Error, Library, RetroArchProbe, RetroArchSaveCapture, RetroArchSelection,
    RetroArchSession, RetroArchSessionResult, run_retroarch_probe, run_retroarch_session,
};

pub(super) async fn run(
    library: &Library,
    channel: Channel,
    selection: RetroArchSelection<'_>,
    session: RetroArchSession,
    probe: Option<RetroArchProbe<'_>>,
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
            RetroArchSession::RecordCheckpoint => {
                eprintln!("Close RetroArch normally to keep a checkpoint of the current game.")
            }
        }
    }
    let result = match (session, probe) {
        #[cfg(any(target_os = "linux", all(windows, target_arch = "x86_64")))]
        (
            RetroArchSession::TemporaryPlay
            | RetroArchSession::RecordLocalSave
            | RetroArchSession::RecordCheckpoint,
            Some(probe),
        ) => {
            rabbitden_core::play_retroarch_game_boy(
                library,
                channel,
                selection,
                probe.patch,
                session,
                cancelled,
            )
            .await
        }
        (_, Some(probe)) => {
            run_retroarch_probe(library, channel, selection, probe, cancelled).await
        }
        (_, None) => run_retroarch_session(library, channel, selection, session, cancelled).await,
    }?;
    if json {
        super::emit_json(&result)?;
    } else {
        print(&result);
    }
    let saved = matches!(
        &result,
        RetroArchSessionResult::ProcessExited { receipt, .. }
            if matches!(receipt.save_capture, Some(RetroArchSaveCapture::Stored { .. }))
                || matches!(receipt.checkpoint_capture, Some(RetroArchSaveCapture::Stored { .. }))
    );
    let finalization_failed = matches!(
        &result,
        RetroArchSessionResult::ProcessExited { receipt, .. }
            if receipt.play_record_warning.is_some()
                || matches!(session, RetroArchSession::TemporaryPlay)
                    && receipt.cleanup_warning.is_some()
    );
    Ok(u8::from(
        !result.completed()
            || finalization_failed
            || matches!(
                session,
                RetroArchSession::RecordLocalSave | RetroArchSession::RecordCheckpoint
            ) && !saved,
    ))
}

fn print(result: &RetroArchSessionResult) {
    match result {
        RetroArchSessionResult::PreparationRefused { preparation } => {
            super::print_ra_preparation(preparation);
        }
        RetroArchSessionResult::ProcessExited {
            receipt,
            preparation_patch,
        } => {
            if let Some(patch) = preparation_patch {
                println!(
                    "Prepared the temporary cartridge with {} patch {}.",
                    patch.format.to_ascii_uppercase(),
                    patch.patch_sha256
                );
            }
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
            match receipt.checkpoint_load_confirmed {
                Some(true) => println!("RetroArch loaded the verified checkpoint."),
                Some(false) => {
                    eprintln!("RADen could not confirm that RetroArch loaded the checkpoint.")
                }
                None => {}
            }
            match &receipt.checkpoint_capture {
                Some(RetroArchSaveCapture::Stored { snapshot }) => {
                    println!("Stored the checkpoint as snapshot {}.", snapshot.id);
                }
                Some(RetroArchSaveCapture::Failed {
                    message,
                    retained_file,
                    ..
                }) => {
                    eprintln!("Could not store the checkpoint. {message}");
                    if let Some(path) = retained_file {
                        eprintln!("Kept a recovery copy at {path}.");
                    }
                }
                Some(_) => eprintln!("RADen could not verify a new checkpoint."),
                None => {}
            }
            if let Some(message) = &receipt.play_record_warning {
                eprintln!("Could not save the local play record. {message}");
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

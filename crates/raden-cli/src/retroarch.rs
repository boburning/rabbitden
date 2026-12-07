use super::emulator_signals::interruptions;
use rabbitden_core::{
    Channel, Error, Library, RetroArchProbe, RetroArchSaveCapture, RetroArchSelection,
    RetroArchSession, RetroArchSessionResult, run_retroarch_probe, run_retroarch_session,
};

const TEMPORARY_PLAY_NOTICE: &str =
    "Temporary play discards progress. Close the RetroArch window to end the session.";

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
use super::RetroArchPathArguments;
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
use rabbitden_core::{RetroArchSetupSystem, read_retroarch_setup};
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
use std::path::Path;
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
use std::path::PathBuf;

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[derive(Clone, Copy)]
pub(super) enum LinuxSetup {
    Nes,
    GameBoy,
    SuperNintendo,
    GameBoyAdvance,
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub(super) async fn linux_setup(
    channel: Option<Channel>,
    files: &RetroArchPathArguments,
    profile: LinuxSetup,
    json: bool,
) -> Result<u8, Error> {
    let channel = channel.ok_or(Error::InvalidEmulatorInstallation(match profile {
        LinuxSetup::Nes => "Choose the Stable or Preview channel to use a saved Linux NES setup",
        LinuxSetup::GameBoy => {
            "Choose the Stable or Preview channel to use a saved Linux Game Boy setup"
        }
        LinuxSetup::SuperNintendo => {
            "Choose the Stable or Preview channel to use a saved Linux Super Nintendo setup"
        }
        LinuxSetup::GameBoyAdvance => {
            "Choose the Stable or Preview channel to use a saved Linux Game Boy Advance setup"
        }
    }))?;
    let (system, system_name, core_name) = match profile {
        LinuxSetup::Nes => (RetroArchSetupSystem::NesFamicom, "NES", "FCEUmm"),
        LinuxSetup::GameBoy => (RetroArchSetupSystem::GameBoy, "Game Boy", "Gambatte"),
        LinuxSetup::SuperNintendo => (
            RetroArchSetupSystem::SuperNintendo,
            "Super Nintendo",
            "Snes9x",
        ),
        LinuxSetup::GameBoyAdvance => (
            RetroArchSetupSystem::GameBoyAdvance,
            "Game Boy Advance",
            "mGBA",
        ),
    };
    let selected =
        if let Some((executable, core)) = files.executable.as_deref().zip(files.core.as_deref()) {
            let files = rabbitden_core::RetroArchFiles {
                executable: absolute_path(executable)?,
                core: absolute_path(core)?,
            };
            rabbitden_core::save_retroarch_setup(channel, files.clone(), system).await?;
            Some(files)
        } else {
            read_retroarch_setup(channel, system).await?.map(Into::into)
        };
    if json {
        super::emit_json(&selected)?;
    } else if let Some(files) = selected {
        println!("Linux {system_name} setup for {}:", channel.name());
        println!("RetroArch  {}", files.executable);
        println!("{core_name:<11}{}", files.core);
    } else {
        println!(
            "No Linux {system_name} setup is saved for {}.",
            channel.name()
        );
    }
    Ok(0)
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub(super) async fn linux_game_boy_play_paths(
    channel: Option<Channel>,
    files: &RetroArchPathArguments,
    managed_save: bool,
) -> Result<(PathBuf, PathBuf), Error> {
    if let Some((executable, core)) = files.executable.as_ref().zip(files.core.as_ref()) {
        return Ok((executable.clone(), core.clone()));
    }
    if !managed_save {
        return Err(Error::InvalidEmulatorInstallation(
            "Supply --executable and --core for temporary Linux Game Boy play",
        ));
    }
    let channel = channel.ok_or(Error::InvalidEmulatorInstallation(
        "Supply --executable and --core when selecting a data directory",
    ))?;
    let files = read_retroarch_setup(channel, RetroArchSetupSystem::GameBoy)
        .await?
        .ok_or(Error::InvalidEmulatorInstallation(
            "Run raden retroarch-game-boy-setup to save the emulator paths or supply --executable and --core",
        ))?;
    Ok((PathBuf::from(files.executable), PathBuf::from(files.core)))
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub(super) async fn raw_play_paths(
    channel: Option<Channel>,
    files: &RetroArchPathArguments,
    system: RawPlay,
) -> Result<(PathBuf, PathBuf), Error> {
    if let Some((executable, core)) = files.executable.as_ref().zip(files.core.as_ref()) {
        return Ok((executable.clone(), core.clone()));
    }
    let channel = channel.ok_or(Error::InvalidEmulatorInstallation(
        "Supply --executable and --core when selecting a data directory",
    ))?;
    #[cfg(windows)]
    let missing = match system {
        RawPlay::SuperNintendo => {
            "Save the Super Nintendo setup in the desktop Emulators screen or supply --executable and --core"
        }
        RawPlay::GameBoyAdvance => {
            "Save the Game Boy Advance setup in the desktop Emulators screen or supply --executable and --core"
        }
    };
    #[cfg(target_os = "linux")]
    let missing = match system {
        RawPlay::SuperNintendo => {
            "Run raden retroarch-super-nintendo-setup to save the emulator paths or supply --executable and --core"
        }
        RawPlay::GameBoyAdvance => {
            "Run raden retroarch-game-boy-advance-setup to save the emulator paths or supply --executable and --core"
        }
    };
    let system = match system {
        RawPlay::SuperNintendo => RetroArchSetupSystem::SuperNintendo,
        RawPlay::GameBoyAdvance => RetroArchSetupSystem::GameBoyAdvance,
    };
    let files = read_retroarch_setup(channel, system)
        .await?
        .ok_or(Error::InvalidEmulatorInstallation(missing))?;
    Ok((PathBuf::from(files.executable), PathBuf::from(files.core)))
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn absolute_path(path: &Path) -> Result<String, Error> {
    let absolute = std::path::absolute(path).map_err(|source| Error::Io {
        path: path.to_owned(),
        source,
    })?;
    absolute
        .into_os_string()
        .into_string()
        .map_err(|path| Error::UnsupportedPath(PathBuf::from(path)))
}

pub(super) async fn run(
    library: &Library,
    channel: Option<Channel>,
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
        print_play_notice(session, selection.input_snapshot_id);
    }
    // Keep the emulator futures out of the CLI dispatcher's Windows stack.
    let result = match (session, probe) {
        #[cfg(all(windows, target_arch = "x86_64"))]
        (RetroArchSession::TrackedCasual, Some(_)) => {
            Box::pin(rabbitden_core::play_retroarch_game_boy_tracked(
                library, channel, selection, cancelled,
            ))
            .await
        }
        #[cfg(any(target_os = "linux", all(windows, target_arch = "x86_64")))]
        (
            RetroArchSession::TemporaryPlay
            | RetroArchSession::RecordLocalSave
            | RetroArchSession::RecordCheckpoint,
            Some(probe),
        ) => {
            Box::pin(rabbitden_core::play_retroarch_game_boy(
                library,
                channel,
                selection,
                probe.patch,
                session,
                cancelled,
            ))
            .await
        }
        (_, Some(probe)) => {
            Box::pin(run_retroarch_probe(
                library, channel, selection, probe, cancelled,
            ))
            .await
        }
        (_, None) => {
            Box::pin(run_retroarch_session(
                library, channel, selection, session, cancelled,
            ))
            .await
        }
    }?;
    if json {
        super::emit_json(&result)?;
    } else {
        print(&result);
    }
    Ok(exit_code(&result, session))
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub(super) async fn run_game_boy_color(
    library: &Library,
    channel: Option<Channel>,
    selection: RetroArchSelection<'_>,
    session: RetroArchSession,
    json: bool,
) -> Result<u8, Error> {
    let cancelled = interruptions().map_err(|source| Error::Io {
        path: selection.executable.to_owned(),
        source,
    })?;
    if !json {
        print_play_notice(session, selection.input_snapshot_id);
    }
    let result = rabbitden_core::play_retroarch_game_boy_color(
        library, channel, selection, session, cancelled,
    )
    .await?;
    emit_raw_play(&result, 6, session, json)
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
#[derive(Clone, Copy)]
pub(super) enum RawPlay {
    SuperNintendo,
    GameBoyAdvance,
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub(super) async fn run_raw(
    library: &Library,
    channel: Option<Channel>,
    selection: RetroArchSelection<'_>,
    system: RawPlay,
    session: RetroArchSession,
    json: bool,
) -> Result<u8, Error> {
    let cancelled = interruptions().map_err(|source| Error::Io {
        path: selection.executable.to_owned(),
        source,
    })?;
    if !json {
        print_play_notice(session, selection.input_snapshot_id);
    }
    // Pin each session future on the heap so raw play and checkpoint capture
    // fit on the Windows CLI's default stack in debug builds.
    let (system_id, result) = match system {
        RawPlay::SuperNintendo => {
            let result = if matches!(session, RetroArchSession::RecordCheckpoint) {
                Box::pin(rabbitden_core::checkpoint_retroarch_super_nintendo(
                    library, channel, selection, cancelled,
                ))
                .await?
            } else {
                Box::pin(rabbitden_core::play_retroarch_super_nintendo(
                    library, channel, selection, cancelled,
                ))
                .await?
            };
            (3, result)
        }
        RawPlay::GameBoyAdvance => {
            let result = if matches!(session, RetroArchSession::RecordCheckpoint) {
                Box::pin(rabbitden_core::checkpoint_retroarch_game_boy_advance(
                    library, channel, selection, cancelled,
                ))
                .await?
            } else {
                Box::pin(rabbitden_core::play_retroarch_game_boy_advance(
                    library, channel, selection, cancelled,
                ))
                .await?
            };
            (5, result)
        }
    };
    emit_raw_play(&result, system_id, session, json)
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
fn emit_raw_play(
    result: &RetroArchSessionResult,
    system_id: u32,
    session: RetroArchSession,
    json: bool,
) -> Result<u8, Error> {
    if json {
        #[derive(serde::Serialize)]
        #[serde(rename_all = "camelCase")]
        struct RawPlayResult<'a> {
            system_id: u32,
            #[serde(flatten)]
            result: &'a RetroArchSessionResult,
        }
        super::emit_json(&RawPlayResult { system_id, result })?;
    } else {
        print(result);
    }
    Ok(exit_code(result, session))
}

fn print_play_notice(session: RetroArchSession, input_snapshot_id: Option<&str>) {
    match session {
        RetroArchSession::HeadlessProbe => {}
        RetroArchSession::TemporaryPlay => eprintln!("{TEMPORARY_PLAY_NOTICE}"),
        RetroArchSession::TrackedCasual => eprintln!(
            "Tracked Casual play: RetroArch signs in and submits unlocks. Nothing is saved. Close the RetroArch window to end the session."
        ),
        RetroArchSession::RecordLocalSave if input_snapshot_id.is_none() => {
            eprintln!("Starts a fresh game. Close RetroArch normally to keep the save it writes.")
        }
        RetroArchSession::RecordLocalSave => eprintln!(
            "RADen will check the selected snapshot before play. Close RetroArch normally to keep the save it writes."
        ),
        RetroArchSession::RecordCheckpoint => {
            eprintln!("Close RetroArch normally to keep a checkpoint of the current game.")
        }
    }
}

fn exit_code(result: &RetroArchSessionResult, session: RetroArchSession) -> u8 {
    let saved = matches!(
        result,
        RetroArchSessionResult::ProcessExited { receipt, .. }
            if matches!(receipt.save_capture, Some(RetroArchSaveCapture::Stored { .. }))
                || matches!(receipt.checkpoint_capture, Some(RetroArchSaveCapture::Stored { .. }))
    );
    let finalization_failed = matches!(
        result,
        RetroArchSessionResult::ProcessExited { receipt, .. }
            if receipt.play_record_warning.is_some()
                || matches!(
                    session,
                    RetroArchSession::TemporaryPlay | RetroArchSession::TrackedCasual
                ) && receipt.cleanup_warning.is_some()
    );
    let untracked = matches!(session, RetroArchSession::TrackedCasual)
        && !matches!(
            result,
            RetroArchSessionResult::ProcessExited { receipt, .. }
                if receipt.tracking().is_some_and(|tracking| tracking.tracked)
        );
    u8::from(
        !result.completed()
            || untracked
            || finalization_failed
            || matches!(
                session,
                RetroArchSession::RecordLocalSave | RetroArchSession::RecordCheckpoint
            ) && !saved,
    )
}

fn print_tracking(tracking: &rabbitden_core::TrackedObservation, removed: bool) {
    use rabbitden_core::{TrackedGameState, TrackedSignInState};
    match tracking.sign_in {
        TrackedSignInState::NotAttempted => eprintln!("RetroArch did not try to sign in."),
        TrackedSignInState::Started => {
            eprintln!("RetroArch started signing in but logged no result.")
        }
        TrackedSignInState::Succeeded if tracking.display_name_matches == Some(true) => {
            println!("RetroArch signed in as the stored account.")
        }
        TrackedSignInState::Succeeded => {
            eprintln!("RetroArch signed in with a different display name than the stored one.")
        }
        TrackedSignInState::Rejected => eprintln!("RetroAchievements rejected the stored sign-in."),
        TrackedSignInState::Failed => {
            eprintln!("Sign-in failed; the cause is not established.");
            eprintln!(
                "If this repeats, set up tracked play again with raden ra-credentials set-up-tracked."
            );
        }
    }
    match &tracking.game {
        TrackedGameState::Identified { game_id, ra_hash } => {
            println!("RetroArch identified game {game_id} from hash {ra_hash}.")
        }
        TrackedGameState::NotRecognized => {
            eprintln!("RetroAchievements did not recognize this file.")
        }
        TrackedGameState::Unknown => {}
    }
    if matches!(tracking.game, TrackedGameState::Identified { .. })
        && tracking.game_matches_copy == Some(false)
    {
        eprintln!("The game RetroArch reported does not match the prepared copy.");
    }
    if tracking.log_truncated {
        eprintln!("The RetroArch log was cut off, so late observations may be missing.");
    }
    if tracking.sign_in != TrackedSignInState::NotAttempted && !tracking.configuration_deleted_early
    {
        eprintln!(
            "RADen could not delete the session configuration when sign-in started. It is removed with the session folder unless a cleanup warning follows."
        );
    }
    if tracking.tracked {
        println!("The session was tracked in Casual. Loaded sets are not reported.");
    } else {
        eprintln!("RADen could not confirm a tracked Casual session.");
    }
    if removed {
        eprintln!(
            "RADen deleted the stored sign-in. Set up tracked play again with raden ra-credentials set-up-tracked."
        );
    } else if tracking.set_up_again {
        eprintln!("Set up tracked play again with raden ra-credentials set-up-tracked.");
    }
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
            if let Some(tracking) = receipt.tracking() {
                print_tracking(tracking, receipt.tracked_sign_in_removed);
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
                        eprintln!(
                            "Kept a recovery copy at {}.",
                            rabbitden_core::display_path(path)
                        );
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
                        eprintln!(
                            "Kept a recovery copy at {}.",
                            rabbitden_core::display_path(path)
                        );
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

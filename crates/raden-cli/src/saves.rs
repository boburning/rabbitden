use super::{Command, emit_json};
use rabbitden_core::{LibraryLocation, Result, SaveRestore};
use std::path::Path;
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
use {
    clap::{Args, Subcommand, ValueEnum},
    rabbitden_core::RetroArchRecoveryKind,
    std::path::PathBuf,
};

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
#[derive(Subcommand)]
pub(super) enum RecoveryCommand {
    /// List verified recovery files for this copy and fingerprint.
    List {
        #[command(flatten)]
        scope: RecoveryScope,
    },
    /// Verify a listed recovery file again and write a separate copy.
    Export {
        #[command(flatten)]
        scope: RecoveryScope,
        /// File shown by the recovery list.
        selected: PathBuf,
        /// Unused output path.
        output: PathBuf,
    },
    /// Verify a listed checkpoint and keep it in the same workspace's save history.
    KeepCheckpoint {
        /// Logical copy ID from the RetroArch session.
        copy_id: String,
        /// File shown by the recovery list.
        selected: PathBuf,
        /// Source SHA-256 from that session.
        #[arg(long)]
        source_sha256: String,
        /// Checkpoint record SHA-256 shown by the recovery list.
        #[arg(long)]
        record_sha256: String,
    },
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
#[derive(Args)]
pub(super) struct RecoveryScope {
    /// Logical copy ID from the RetroArch session.
    copy_id: String,
    /// Source SHA-256 from that session.
    #[arg(long)]
    source_sha256: String,
    /// Kind of file that RetroArch kept.
    #[arg(long, value_enum)]
    kind: RecoveryKind,
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
#[derive(Clone, Copy, ValueEnum)]
enum RecoveryKind {
    CartridgeSave,
    Checkpoint,
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
impl From<RecoveryKind> for RetroArchRecoveryKind {
    fn from(kind: RecoveryKind) -> Self {
        match kind {
            RecoveryKind::CartridgeSave => Self::CartridgeSave,
            RecoveryKind::Checkpoint => Self::Checkpoint,
        }
    }
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub(super) async fn recover(
    location: LibraryLocation,
    command: &RecoveryCommand,
    json: bool,
) -> Result<u8> {
    match command {
        RecoveryCommand::List { scope } => {
            let found = rabbitden_core::read_retroarch_recovery_files(
                location,
                scope.copy_id.clone(),
                scope.source_sha256.clone(),
                scope.kind.into(),
            )
            .await?;
            if json {
                emit_json(&found)?;
            } else {
                if found.files.is_empty() {
                    println!("No verified recovery files returned for this copy and fingerprint.");
                }
                for file in found.files {
                    println!(
                        "{} ({} bytes) · SHA-256 {}",
                        rabbitden_core::display_path(&file.path),
                        file.size_bytes,
                        file.saved_sha256,
                    );
                    if let Some(record_sha256) = file.checkpoint_record_sha256 {
                        println!("  Checkpoint record SHA-256 {record_sha256}");
                    }
                }
                if found.changed > 0 || found.unreadable > 0 {
                    eprintln!(
                        "{} files failed their saved fingerprint check. {} files could not be read.",
                        found.changed, found.unreadable,
                    );
                }
                if found.truncated {
                    eprintln!("The recovery file list is incomplete.");
                }
            }
            Ok(0)
        }
        RecoveryCommand::Export {
            scope,
            selected,
            output,
        } => {
            let saved = rabbitden_core::export_retroarch_recovery_file(
                location,
                scope.copy_id.clone(),
                scope.source_sha256.clone(),
                scope.kind.into(),
                selected.clone(),
                output.clone(),
            )
            .await?;
            if json {
                emit_json(&saved)?;
            } else {
                print_file_write(
                    "Exported to",
                    &saved.output,
                    &saved.sha256,
                    saved.directory_sync_error.as_deref(),
                );
            }
            Ok(u8::from(saved.directory_sync_error.is_some()))
        }
        RecoveryCommand::KeepCheckpoint {
            copy_id,
            selected,
            source_sha256,
            record_sha256,
        } => {
            let channel = match &location {
                LibraryLocation::Channel(channel) => Some(*channel),
                LibraryLocation::Explicit(_) => None,
            };
            let saved = location
                .open()
                .await?
                .keep_recovered_retroarch_checkpoint(
                    channel,
                    copy_id.clone(),
                    source_sha256.clone(),
                    selected.clone(),
                    record_sha256.clone(),
                )
                .await?;
            if json {
                emit_json(&saved)?;
            } else {
                println!("Kept checkpoint {} in Save history.", saved.id);
            }
            Ok(0)
        }
    }
}

pub(super) async fn run(location: LibraryLocation, command: Command, json: bool) -> Result<u8> {
    match command {
        Command::SaveSnapshot { copy_id, path } => {
            let snapshot = location.snapshot_save(&copy_id, &path).await?;
            if json {
                emit_json(&snapshot)?;
            } else {
                println!("Saved snapshot {}", snapshot.id);
                println!("{} ({} bytes)", snapshot.file_name, snapshot.size_bytes);
                println!("SHA-256 {}", snapshot.sha256);
            }
            Ok(0)
        }
        Command::SaveSnapshots { copy_id, before } => {
            let page = location
                .open()
                .await?
                .save_snapshots(&copy_id, before.as_deref())
                .await?;
            if json {
                emit_json(&page)?;
            } else {
                if page.snapshots.is_empty() {
                    println!("No save snapshots for this copy.");
                }
                for snapshot in page.snapshots {
                    println!(
                        "{}  {}  {} ({} bytes)",
                        snapshot.id, snapshot.captured_at, snapshot.file_name, snapshot.size_bytes
                    );
                }
                if let Some(next) = page.next_before {
                    println!("Read the next page with --before {next}.");
                }
            }
            Ok(0)
        }
        Command::CompareSaveSnapshot { snapshot_id, path } => {
            let comparison = location.compare_save_snapshot(&snapshot_id, &path).await?;
            if json {
                emit_json(&comparison)?;
            } else if comparison.bytes_match {
                println!("The file matches the snapshot fingerprint.");
            } else {
                println!("The file differs from the snapshot.");
            }
            Ok(0)
        }
        Command::CompareSaveSnapshots {
            first_id,
            second_id,
        } => {
            let comparison = location
                .open()
                .await?
                .compare_saved_snapshots(&first_id, &second_id)
                .await?;
            if json {
                emit_json(&comparison)?;
            } else {
                for snapshot in [comparison.first, comparison.second] {
                    println!(
                        "Snapshot {} · {} ({} bytes) · SHA-256 {}",
                        snapshot.id, snapshot.file_name, snapshot.size_bytes, snapshot.sha256
                    );
                    println!(
                        "Copy {} · SHA-256 {}",
                        snapshot.copy_id, snapshot.copy_sha256
                    );
                }
                if comparison.bytes_match {
                    println!("The saved bytes match.");
                } else {
                    println!("The saved bytes differ.");
                }
                if comparison.same_copy_version {
                    println!("Both snapshots record the same copy and fingerprint.");
                } else {
                    println!("The snapshots record different copies or fingerprints.");
                }
            }
            Ok(0)
        }
        Command::RestoreSaveSnapshot {
            snapshot_id,
            output,
        } => {
            let restored = location
                .open()
                .await?
                .restore_save_snapshot(&snapshot_id, &output)
                .await?;
            print_restore_result(restored, json, "Restored")
        }
        _ => unreachable!("only save commands reach this handler"),
    }
}

pub(super) async fn verify_restored(receipt: &Path, save: &Path, json: bool) -> Result<u8> {
    let comparison = rabbitden_core::verify_restored_save(receipt, save).await?;
    if json {
        emit_json(&comparison)?;
    } else if comparison.bytes_match {
        println!("The save matches the receipt.");
    } else {
        eprintln!("The save differs from the receipt.");
    }
    Ok(u8::from(!comparison.bytes_match))
}

pub(super) async fn copy_restored(
    receipt: &Path,
    save: &Path,
    output: &Path,
    json: bool,
) -> Result<u8> {
    let result = rabbitden_core::copy_restored_save(receipt, save, output).await?;
    print_restore_result(result, json, "Copied to")
}

fn print_restore_result(result: SaveRestore, json: bool, action: &str) -> Result<u8> {
    if json {
        emit_json(&result)?;
    } else {
        print_file_write(
            action,
            &result.output,
            &result.sha256,
            result.directory_sync_error.as_deref(),
        );
    }
    Ok(u8::from(result.directory_sync_error.is_some()))
}

fn print_file_write(action: &str, output: &str, sha256: &str, sync_error: Option<&str>) {
    println!("{action} {}", rabbitden_core::display_path(output));
    println!("SHA-256 {sha256}");
    if let Some(error) = sync_error {
        eprintln!("The file was created. The operating system could not sync its folder. {error}");
    }
}

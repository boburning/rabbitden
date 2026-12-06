use super::{Command, emit_json};
use rabbitden_core::{LibraryLocation, Result, SaveRestore};
use std::path::Path;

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
        println!("{action} {}", rabbitden_core::display_path(&result.output));
        println!("SHA-256 {}", result.sha256);
        if let Some(error) = &result.directory_sync_error {
            eprintln!(
                "The file was created. The operating system could not sync its folder. {error}"
            );
        }
    }
    Ok(u8::from(result.directory_sync_error.is_some()))
}

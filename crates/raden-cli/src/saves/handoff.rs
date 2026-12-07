use crate::{emit_json, terminal_label};
use clap::{Args, Subcommand};
use rabbitden_core::{
    ArchiveReadLimitOverrides, CartridgeSaveHandoffReview, Channel, Error, LibraryLocation, Result,
    RetroArchPlayScope, export_retroarch_save_receipt,
};
use std::{
    io::{self, Read},
    num::NonZeroU32,
    path::PathBuf,
};

const MAX_REVIEW_BYTES: u64 = 4 * 1024;

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Write a portable JSON receipt for a managed save to an unused path.
    Export {
        #[command(flatten)]
        copy: CopySelection,
        /// The saved cartridge snapshot ID.
        snapshot_id: String,
        /// Unused .json path next to the exported save.
        output: PathBuf,
        /// RetroAchievements hash recorded for this cartridge.
        #[arg(long)]
        ra_hash: String,
    },
    /// Check a receipt and save for a selected local cartridge. Retain the result with --json.
    Review {
        #[command(flatten)]
        copy: CopySelection,
        /// Portable handoff receipt from the sending workspace.
        receipt: PathBuf,
        /// Received cartridge save file.
        save: PathBuf,
    },
    /// Read review JSON from stdin and keep a separate entry in Save history.
    Keep {
        /// The same handoff receipt selected in the review.
        receipt: PathBuf,
        /// The same received save selected in the review.
        save: PathBuf,
    },
}

#[derive(Args)]
pub(crate) struct CopySelection {
    /// Library copy ID of the selected cartridge.
    copy_id: String,
    /// Source SHA-256 from the selected Library copy.
    #[arg(long, value_name = "SHA256")]
    source_sha256: String,
    /// Game ID from the saved Supported Game Hashes page.
    #[arg(long)]
    page_game_id: NonZeroU32,
}

impl CopySelection {
    fn scope(&self) -> RetroArchPlayScope {
        RetroArchPlayScope {
            copy_id: self.copy_id.clone(),
            source_sha256: self.source_sha256.to_ascii_lowercase(),
            page_game_id: self.page_game_id.get(),
        }
    }
}

pub(crate) async fn run(
    location: &LibraryLocation,
    command: &Command,
    read_limits: ArchiveReadLimitOverrides,
    json: bool,
) -> Result<u8> {
    match command {
        Command::Export {
            copy,
            snapshot_id,
            output,
            ra_hash,
        } => {
            let library = location.open().await?;
            let exported = export_retroarch_save_receipt(
                &library,
                &copy.scope(),
                &ra_hash.to_ascii_lowercase(),
                snapshot_id,
                output,
            )
            .await?
            .ok_or(Error::InvalidSaveSnapshot(
                "This platform cannot export a managed cartridge save receipt",
            ))?;
            if json {
                emit_json(&exported)?;
            } else {
                super::print_file_write(
                    "Exported receipt to",
                    &exported.output,
                    &exported.sha256,
                    exported.directory_sync_error.as_deref(),
                );
            }
            Ok(u8::from(exported.directory_sync_error.is_some()))
        }
        Command::Review {
            copy,
            receipt,
            save,
        } => {
            let channel = receiving_channel(location)?;
            let review = location
                .open()
                .await?
                .with_ra_read_limit_overrides(read_limits)
                .review_cartridge_save_handoff(channel, &copy.scope(), receipt, save)
                .await?;
            if json {
                emit_json(&review)?;
            } else {
                println!(
                    "Game {} · RetroArch {}",
                    review.owning_game_id,
                    terminal_label(&review.retroarch_version),
                );
                println!("Copy {} · SHA-256 {}", review.copy_id, review.copy_sha256);
                println!("Source snapshot {}", review.source_snapshot_id);
                println!(
                    "Save: {} bytes · SHA-256 {}",
                    review.size_bytes, review.save_sha256
                );
                println!("Receipt SHA-256 {}", review.receipt_sha256);
                println!(
                    "Run this review with --json and pass the result to cartridge-save-handoff keep."
                );
            }
            Ok(0)
        }
        Command::Keep { receipt, save } => {
            let channel = receiving_channel(location)?;
            let review = read_review(io::stdin().lock())?;
            let scope = RetroArchPlayScope {
                copy_id: review.copy_id.clone(),
                source_sha256: review.copy_sha256.clone(),
                page_game_id: review.page_game_id,
            };
            let snapshot = location
                .open()
                .await?
                .with_ra_read_limit_overrides(read_limits)
                .keep_cartridge_save_handoff(channel, &scope, receipt, save, review)
                .await?;
            if json {
                emit_json(&snapshot)?;
            } else {
                println!("Kept snapshot {} in Save history.", snapshot.id);
            }
            Ok(0)
        }
    }
}

fn receiving_channel(location: &LibraryLocation) -> Result<Channel> {
    match location {
        LibraryLocation::Channel(channel) => Ok(*channel),
        LibraryLocation::Explicit(_) => Err(Error::InvalidEmulatorInstallation(
            "Choose the Stable or Preview channel with the saved RetroArch setup to receive a save",
        )),
    }
}

fn read_review(input: impl Read) -> Result<CartridgeSaveHandoffReview> {
    let mut bytes = Vec::new();
    input
        .take(MAX_REVIEW_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|source| Error::Io {
            path: PathBuf::from("stdin"),
            source,
        })?;
    if bytes.len() as u64 > MAX_REVIEW_BYTES {
        return Err(Error::InvalidSaveSnapshot(
            "The cartridge save review exceeds 4 KiB",
        ));
    }
    serde_json::from_slice(&bytes).map_err(|_| {
        Error::InvalidSaveSnapshot("Supply the successful cartridge save review JSON on stdin")
    })
}

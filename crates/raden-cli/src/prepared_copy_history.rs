use crate::{emit_json, report_ra_preparation, terminal_label};
use clap::{Args, Subcommand};
use rabbitden_core::{
    ArchiveReadLimitOverrides, Availability, Error, LibraryLocation, RaLocalNesPatchFormat,
    RaPreparedCopyHistoryCursor, RaPreparedCopyOpen, RaPreparedCopyRecoveryInput, Result,
};
use std::{num::NonZeroU32, path::PathBuf};

#[derive(Args)]
#[group(id = "patch", multiple = false)]
pub(crate) struct RebuildPatchArguments {
    /// The exact local IPS patch or patch archive used for preparation.
    #[arg(long, value_name = "FILE")]
    ips_patch: Option<PathBuf>,
    /// The exact local BPS patch or patch archive used for preparation.
    #[arg(long, value_name = "FILE")]
    bps_patch: Option<PathBuf>,
    /// Download the original patch from the recorded RAPatches route.
    #[arg(long)]
    catalog_patch: bool,
}

impl RebuildPatchArguments {
    pub(crate) fn recovery_input(self) -> Result<RaPreparedCopyRecoveryInput> {
        use RaPreparedCopyRecoveryInput as Input;

        let input = match (self.ips_patch, self.bps_patch, self.catalog_patch) {
            (Some(patch), None, false) => Input::LocalNes {
                format: RaLocalNesPatchFormat::Ips,
                patch,
            },
            (None, Some(patch), false) => Input::LocalNes {
                format: RaLocalNesPatchFormat::Bps,
                patch,
            },
            (None, None, true) => Input::CatalogBps,
            (None, None, false) => Input::FromOriginal,
            _ => return Err(Error::InvalidStoredValue("Choose one patch route".into())),
        };
        Ok(input)
    }
}

#[derive(Args)]
pub(crate) struct Request {
    /// Library copy ID of the original file.
    source_copy_id: String,
    #[command(subcommand)]
    action: Action,
}

#[derive(Subcommand)]
enum Action {
    /// List one page of saved preparations for the original file.
    List {
        /// Pass the previous page's nextBefore value as JSON.
        #[arg(long, value_name = "JSON", value_parser = parse_cursor)]
        before: Option<RaPreparedCopyHistoryCursor>,
    },
    /// Export one stored receipt to a new JSON file.
    Export {
        /// Original output path from the history row.
        recorded_output: String,
        /// Destination JSON file. It must not already exist.
        destination: PathBuf,
    },
    /// Prepare an unpatched copy and save the exact reviewed receipt.
    Prepare {
        /// New file inside the original copy’s registered Library folder.
        output: PathBuf,
        /// RetroAchievements system ID for the reviewed listing.
        #[arg(long)]
        system_id: NonZeroU32,
        /// Game ID of the reviewed Supported Game Hashes listing.
        #[arg(long)]
        page_game_id: NonZeroU32,
        /// Original file’s SHA-256 from the reviewed inventory entry.
        #[arg(long, value_name = "SHA256")]
        source_sha256: String,
        /// Capture SHA-256 from the reviewed supported listing.
        #[arg(long, value_name = "SHA256")]
        listing_sha256: String,
    },
    /// Rebuild a missing copy from its saved receipt.
    Rebuild {
        #[command(flatten)]
        copy: RecordedCopySelection,
        #[command(flatten)]
        patch: RebuildPatchArguments,
    },
    /// Show the recorded output and last stored Library location for a preparation.
    Status {
        /// Original output path from the history row.
        recorded_output: String,
    },
    /// Verify the prepared copy and register it in Library.
    Open(RecordedCopySelection),
}

#[derive(Args)]
struct RecordedCopySelection {
    /// Original output path from the history row.
    recorded_output: String,
    /// Source SHA-256 from the selected history row.
    #[arg(long, value_name = "SHA256")]
    source_sha256: String,
}

fn parse_cursor(
    value: &str,
) -> std::result::Result<RaPreparedCopyHistoryCursor, serde_json::Error> {
    serde_json::from_str(value)
}

pub(crate) async fn run(
    location: &LibraryLocation,
    request: Request,
    read_limits: ArchiveReadLimitOverrides,
    json: bool,
) -> Result<u8> {
    let Request {
        source_copy_id,
        action,
    } = request;
    match action {
        Action::List { before } => {
            let page = location
                .prepared_copy_history(&source_copy_id, before)
                .await?;
            if json {
                emit_json(&page)?;
            } else if page.copies.is_empty() {
                println!("No saved preparations on this page.");
            } else {
                for copy in page.copies {
                    println!(
                        "{} · {}",
                        terminal_label(&copy.recorded_at),
                        terminal_label(&copy.listing_title)
                    );
                    println!("  Recorded output · {}", terminal_label(&copy.output));
                    println!("  Source SHA-256 · {}", copy.source_sha256);
                    if let Some(relocated) = copy.relocated_output {
                        println!("  Current Library path · {}", terminal_label(&relocated));
                    }
                }
                if page.next_before.is_some() {
                    println!("Use --json to copy the nextBefore value for --before.");
                }
            }
        }
        Action::Export {
            recorded_output,
            destination,
        } => {
            let result = location
                .export_saved_prepared_copy_receipt(&source_copy_id, &recorded_output, &destination)
                .await?;
            if json {
                emit_json(&result)?;
            } else {
                println!(
                    "Exported the saved receipt to {}.",
                    terminal_label(&result.output.to_string_lossy())
                );
                if let Some(error) = result.directory_sync_error {
                    eprintln!(
                        "Could not sync the output folder · {}",
                        terminal_label(&error)
                    );
                }
            }
        }
        Action::Prepare {
            output,
            system_id,
            page_game_id,
            source_sha256,
            listing_sha256,
        } => {
            let library = location
                .open()
                .await?
                .with_ra_read_limit_overrides(read_limits);
            let preparation = library
                .prepare_saved_cartridge_copy(
                    &source_copy_id,
                    system_id.get(),
                    source_sha256,
                    page_game_id.get(),
                    listing_sha256,
                    &output,
                )
                .await?;
            return report_ra_preparation(&preparation, json);
        }
        Action::Rebuild { copy, patch } => {
            let input = patch.recovery_input()?;
            let library = location
                .open()
                .await?
                .with_ra_read_limit_overrides(read_limits);
            let preparation = library
                .rebuild_saved_prepared_copy(
                    &source_copy_id,
                    &copy.source_sha256,
                    &copy.recorded_output,
                    input,
                )
                .await?;
            return report_ra_preparation(&preparation, json);
        }
        Action::Status { recorded_output } => {
            let status = location
                .saved_prepared_copy_status(&source_copy_id, &recorded_output)
                .await?;
            if json {
                emit_json(&status)?;
            } else {
                println!(
                    "Recorded output · {}",
                    terminal_label(&status.recorded_output)
                );
                println!("Output SHA-256 · {}", status.output_sha256);
                if let Some(copy) = status.registered_copy {
                    println!("Library copy ID · {}", terminal_label(&copy.copy_id));
                    println!(
                        "Last recorded Library path · {}",
                        terminal_label(&copy.path)
                    );
                    let availability = match copy.last_recorded_availability {
                        Availability::Present => "present",
                        Availability::Missing => "missing",
                    };
                    println!("Last recorded availability · {availability}");
                    if !copy.stored_fingerprint_matches_receipt {
                        println!("Library’s stored fingerprint differs from the receipt.");
                    } else if copy.last_recorded_availability == Availability::Missing
                        && copy.locate_extension.is_some()
                    {
                        println!(
                            "If you have located the file, run raden relink-cartridge <copy-id> <output-sha256> <found-path> to verify and relink it."
                        );
                    }
                } else {
                    println!("There is no Library copy registered to this receipt.");
                }
            }
        }
        Action::Open(copy) => {
            let library = location
                .open()
                .await?
                .with_ra_read_limit_overrides(read_limits);
            let outcome = library
                .open_saved_prepared_copy(
                    &source_copy_id,
                    &copy.source_sha256,
                    &copy.recorded_output,
                )
                .await?;
            return report_open(&outcome, json);
        }
    }
    Ok(0)
}

fn report_open(outcome: &RaPreparedCopyOpen, json: bool) -> Result<u8> {
    use RaPreparedCopyOpen as Outcome;

    if json {
        emit_json(outcome)?;
    } else {
        match outcome {
            Outcome::Opened { entry } => println!(
                "Verified Library copy {} at {}.",
                terminal_label(&entry.id),
                terminal_label(&entry.path),
            ),
            Outcome::OutsideLibraryFolder => {
                eprintln!("The recorded output is outside its registered Library folder.");
            }
            Outcome::ReceiptForAnotherSource => {
                eprintln!("The receipt differs from the selected source copy or fingerprint.");
            }
            Outcome::ReceiptVersionChanged => {
                eprintln!("The cartridge check version changed. Prepare a new copy.");
            }
            Outcome::ReceiptNotRecorded => {
                eprintln!("This preparation is no longer recorded in this workspace.");
            }
            Outcome::SourceChanged => {
                eprintln!(
                    "Check that the original file is available and matches the source fingerprint from history."
                );
            }
            Outcome::OutputMissing => {
                eprintln!(
                    "The prepared copy is missing. Use status with the recorded output to check its last known location."
                );
            }
            Outcome::OutputChanged => {
                eprintln!("The prepared file differs from the recorded output.");
            }
            Outcome::ListingChanged => {
                eprintln!(
                    "The current supported hash listing no longer confirms this prepared copy."
                );
            }
            Outcome::LocationOccupied => {
                eprintln!("Another Library copy occupies the recorded output location.");
            }
            Outcome::ReadLimitExceeded => {
                eprintln!("A cartridge read limit prevented verification.")
            }
        }
    }
    Ok(u8::from(!matches!(outcome, Outcome::Opened { .. })))
}

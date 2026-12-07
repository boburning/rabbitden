use crate::{emit_json, terminal_label};
use clap::{Args, Subcommand};
use rabbitden_core::{LibraryLocation, RaPreparedCopyHistoryCursor, Result};
use std::path::PathBuf;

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
}

fn parse_cursor(
    value: &str,
) -> std::result::Result<RaPreparedCopyHistoryCursor, serde_json::Error> {
    serde_json::from_str(value)
}

pub(crate) async fn run(location: &LibraryLocation, request: Request, json: bool) -> Result<u8> {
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
    }
    Ok(0)
}

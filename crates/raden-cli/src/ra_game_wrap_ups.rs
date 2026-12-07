use crate::{emit_json, terminal_label};
use clap::{Args, Subcommand};
use rabbitden_core::{LibraryLocation, Result};
use std::{num::NonZeroU32, path::PathBuf};

#[derive(Args)]
pub(crate) struct Request {
    game_id: NonZeroU32,
    /// Use this saved profile instead of the local account selection.
    #[arg(long, value_name = "ULID")]
    account: Option<String>,
    #[command(subcommand)]
    action: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Save where you left off or what you plan to do next.
    Save {
        /// Read Where I left off from a local UTF-8 file.
        #[arg(long, required_unless_present = "next_step")]
        left_off: Option<PathBuf>,
        /// Read My next step from a local UTF-8 file.
        #[arg(long)]
        next_step: Option<PathBuf>,
        /// Supply the same 32 hexadecimal characters to retry the same save.
        #[arg(long)]
        entry_id: Option<String>,
    },
    /// List wrap-up dates from newest to oldest.
    List {
        #[arg(long, default_value_t = 50, value_parser = clap::value_parser!(u16).range(1..=100))]
        limit: u16,
        /// Continue after the entry ID printed by the previous page.
        #[arg(long)]
        after: Option<String>,
    },
    /// Read both private fields of one saved wrap-up.
    Show { entry_id: String },
}

pub(crate) async fn run(location: &LibraryLocation, request: Request, json: bool) -> Result<u8> {
    let Request {
        game_id,
        account,
        action,
    } = request;
    let account = account.as_deref();
    match action {
        Action::Save {
            left_off,
            next_step,
            entry_id,
        } => {
            let receipt = location
                .save_ra_game_wrap_up_from_files(
                    account,
                    game_id,
                    entry_id.as_deref(),
                    left_off,
                    next_step,
                )
                .await?;
            if json {
                emit_json(&receipt)?;
            } else if receipt.added {
                println!("Saved wrap-up {}.", receipt.entry_id);
            } else {
                println!("Wrap-up {} was already saved.", receipt.entry_id);
            }
        }
        Action::List { limit, after } => {
            let page = location
                .ra_game_wrap_ups(account, game_id, limit, after.as_deref())
                .await?;
            if json {
                emit_json(&page)?;
            } else if page.entries.is_empty() {
                println!("No saved wrap-ups on this page.");
            } else {
                for summary in page.entries {
                    println!(
                        "{} · {}",
                        summary.entry_id,
                        terminal_label(&summary.saved_at)
                    );
                }
                if let Some(after) = page.next_after_entry_id {
                    println!("Use --after {after} with the same profile and game to continue.");
                }
            }
        }
        Action::Show { entry_id } => {
            let entry = location
                .ra_game_wrap_up(account, game_id, &entry_id)
                .await?;
            if json {
                emit_json(&entry)?;
            } else if let Some(entry) = entry {
                println!("Saved {}", terminal_label(&entry.saved_at));
                for (heading, text) in [
                    ("Where I left off", entry.left_off),
                    ("My next step", entry.next_step),
                ] {
                    if !text.is_empty() {
                        println!("\n{heading}");
                        for line in text.lines() {
                            println!("{}", terminal_label(line));
                        }
                    }
                }
            } else {
                println!("This wrap-up could not be found for the selected profile and game.");
            }
        }
    }
    Ok(0)
}

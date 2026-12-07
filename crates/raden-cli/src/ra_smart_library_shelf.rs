use super::{emit_json, terminal_label};
use clap::{Args, Subcommand};
use rabbitden_core::{LibraryLocation, RaSmartLibraryShelf, RaSmartLibraryShelfEdit, Result};
use std::num::NonZeroU32;

#[derive(Debug, Args)]
pub(super) struct Rules {
    /// Match one exact RetroAchievements system.
    #[arg(long)]
    system_id: Option<NonZeroU32>,
    /// Match a literal saved title substring or exact game ID.
    #[arg(long)]
    query: Option<String>,
}

#[derive(Debug, Subcommand)]
pub(super) enum Command {
    /// Save a new named rule over active Library games.
    Create {
        name: String,
        #[command(flatten)]
        rules: Rules,
    },
    /// Browse saved smart shelves by ID.
    List {
        #[arg(long)]
        after: Option<String>,
        #[arg(long, default_value_t = 50, value_parser = clap::value_parser!(u16).range(1..=100))]
        limit: u16,
    },
    /// Replace the name and rules for one inspected shelf revision.
    Edit {
        shelf_id: String,
        #[arg(long, value_name = "REVISION")]
        from: String,
        #[arg(long)]
        name: String,
        #[command(flatten)]
        rules: Rules,
    },
    /// Read the current active Library games that match a saved rule.
    Matches {
        shelf_id: String,
        #[arg(long)]
        cursor: Option<String>,
        #[arg(long, default_value_t = 50, value_parser = clap::value_parser!(u16).range(1..=100))]
        limit: u16,
    },
}

pub(super) async fn run(location: &LibraryLocation, command: &Command, json: bool) -> Result<u8> {
    match command {
        Command::Create { name, rules } => {
            let shelf = location
                .create_ra_smart_library_shelf(name, rules.system_id, rules.query.as_deref())
                .await?;
            if json {
                emit_json(&shelf)?;
            } else {
                print_shelf(&shelf);
            }
        }
        Command::List { after, limit } => {
            let page = location
                .ra_smart_library_shelves(after.as_deref(), *limit)
                .await?;
            if json {
                emit_json(&page)?;
            } else {
                if page.shelves.is_empty() {
                    println!("No smart shelves on this page.");
                }
                for shelf in &page.shelves {
                    print_shelf(shelf);
                }
                if let Some(after) = &page.next_after_shelf_id {
                    println!("Use --after {after} for the next page.");
                }
            }
        }
        Command::Edit {
            shelf_id,
            from,
            name,
            rules,
        } => {
            let result = location
                .edit_ra_smart_library_shelf(
                    shelf_id,
                    from,
                    name,
                    rules.system_id,
                    rules.query.as_deref(),
                )
                .await?;
            let changed = matches!(result, RaSmartLibraryShelfEdit::Changed { .. });
            if json {
                emit_json(&result)?;
            } else {
                match &result {
                    RaSmartLibraryShelfEdit::Saved { shelf } => print_shelf(shelf),
                    RaSmartLibraryShelfEdit::Changed { shelf } => {
                        println!(
                            "The smart shelf changed. Review its current rules before editing."
                        );
                        print_shelf(shelf);
                    }
                }
            }
            return Ok(u8::from(changed));
        }
        Command::Matches {
            shelf_id,
            cursor,
            limit,
        } => {
            let page = location
                .ra_smart_library_shelf_matches(shelf_id, cursor.as_deref(), *limit)
                .await?;
            if json {
                emit_json(&page)?;
            } else {
                print_shelf(&page.shelf);
                if page.games.is_empty() {
                    println!("No active Library games match on this page.");
                }
                for game in &page.games {
                    println!(
                        "{} (RetroAchievements game {})",
                        terminal_label(&game.title),
                        game.game_id
                    );
                }
                if let Some(cursor) = &page.next_cursor {
                    println!("Use --cursor {cursor} with the same shelf for the next page.");
                }
            }
        }
    }
    Ok(0)
}

fn print_shelf(shelf: &RaSmartLibraryShelf) {
    println!("{} ({})", terminal_label(&shelf.name), shelf.shelf_id);
    println!("Revision {}", shelf.revision);
    if let Some(system) = shelf.system_id {
        println!("RetroAchievements system {system}");
    } else {
        println!("All systems");
    }
    if let Some(query) = &shelf.query {
        println!("Search {}", terminal_label(query));
    } else {
        println!("All saved titles");
    }
}

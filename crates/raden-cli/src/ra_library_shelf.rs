use crate::{emit_json, terminal_label};
use clap::Subcommand;
use rabbitden_core::{
    Library, RaAdoptedGameChecklist, RaChecklistReference, RaLibraryShelf, Result,
};
use serde::Serialize;
use std::num::NonZeroU32;

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Create an empty shelf.
    Create { name: String },
    /// List saved shelves.
    List {
        #[arg(long, default_value_t = 50, value_parser = clap::value_parser!(u16).range(1..=100))]
        limit: u16,
        /// Continue after the shelf ID from the previous page.
        #[arg(long)]
        after: Option<String>,
    },
    /// Show games in their saved shelf order.
    Show {
        shelf_id: String,
        #[arg(long, default_value_t = 50, value_parser = clap::value_parser!(u16).range(1..=100))]
        limit: u16,
        /// Continue after the member position from the previous page.
        #[arg(long, value_parser = clap::value_parser!(i64).range(1..))]
        after: Option<i64>,
    },
    /// Add a saved Library game to the shelf.
    Add {
        shelf_id: String,
        game_id: NonZeroU32,
    },
    /// Remove a game from the shelf.
    Remove {
        shelf_id: String,
        game_id: NonZeroU32,
    },
    /// Pin a previewed RetroAchievements game checklist to a new manual shelf.
    AdoptChecklist { name: String, link: String },
    /// Show the pinned checklist source and its initial matches.
    ChecklistSource { shelf_id: String },
}

#[derive(Serialize)]
struct ShelfChange {
    updated: bool,
}

pub(crate) async fn run(library: &Library, command: Command, json: bool) -> Result<u8> {
    match command {
        Command::Create { name } => {
            let shelf = library.create_ra_library_shelf(&name).await?;
            if json {
                emit_json(&shelf)?;
            } else {
                print_shelf(&shelf);
            }
        }
        Command::List { limit, after } => {
            let page = library.ra_library_shelves(limit, after.as_deref()).await?;
            if json {
                emit_json(&page)?;
            } else if page.shelves.is_empty() {
                println!("No saved shelves on this page.");
            } else {
                for shelf in &page.shelves {
                    print_shelf(shelf);
                }
                if let Some(after) = page.next_after_shelf_id {
                    println!("Use --after {after} for the next shelf page.");
                }
            }
        }
        Command::Show {
            shelf_id,
            limit,
            after,
        } => {
            let page = library
                .ra_library_shelf_games(&shelf_id, limit, after)
                .await?;
            if json {
                emit_json(&page)?;
            } else {
                print_shelf(&page.shelf);
                if page.games.is_empty() {
                    println!("No shelf games on this page.");
                }
                for game in &page.games {
                    let title = terminal_label(&game.title);
                    if game.in_library {
                        println!("{} (RetroAchievements game {})", title, game.game_id);
                    } else {
                        println!(
                            "{} (RetroAchievements game {}, removed from Library)",
                            title, game.game_id
                        );
                    }
                }
                if let Some(after) = page.next_after_position {
                    println!("Use --after {after} for the next game page.");
                }
            }
        }
        Command::Add { shelf_id, game_id } => {
            let updated = library
                .add_ra_library_shelf_game(&shelf_id, game_id)
                .await?;
            print_change(
                json,
                updated,
                "Added the game to the shelf.",
                "The game is already on this shelf.",
            )?;
        }
        Command::Remove { shelf_id, game_id } => {
            let updated = library
                .remove_ra_library_shelf_game(&shelf_id, game_id)
                .await?;
            print_change(
                json,
                updated,
                "Removed the game from the shelf.",
                "The shelf already has no active entry for this game.",
            )?;
        }
        Command::AdoptChecklist { name, link } => {
            let adopted = library.adopt_ra_game_checklist(&name, &link).await?;
            if json {
                emit_json(&adopted)?;
            } else {
                print_checklist_source(&adopted);
            }
        }
        Command::ChecklistSource { shelf_id } => {
            let source = library.ra_library_shelf_checklist_source(&shelf_id).await?;
            if json {
                emit_json(&source)?;
            } else if let Some(source) = source {
                print_checklist_source(&source);
            } else {
                println!("This shelf has no adopted checklist source.");
            }
        }
    }
    Ok(0)
}

fn print_shelf(shelf: &RaLibraryShelf) {
    println!("{} (shelf {})", terminal_label(&shelf.name), shelf.shelf_id);
}

fn print_checklist_source(adoption: &RaAdoptedGameChecklist) {
    print_shelf(&adoption.shelf);
    println!(
        "Checklist for {} adopted {}",
        terminal_label(&adoption.contents.target_account),
        adoption.adopted_at
    );
    println!("{}", terminal_label(&adoption.source_url));
    for group in &adoption.contents.groups {
        println!();
        if let Some(heading) = &group.heading {
            println!("{}", terminal_label(heading));
        }
        for entry in &group.entries {
            let reference = match entry.reference {
                RaChecklistReference::Game { game_id } => format!("Game {game_id}"),
                RaChecklistReference::GameSet { game_id, set_id } => {
                    format!("Game {game_id}, set {set_id}")
                }
                RaChecklistReference::Achievement { achievement_id } => {
                    format!("Achievement {achievement_id}")
                }
            };
            let status = match (
                &entry.verified_set,
                entry.initial_shelf_game_id,
                &entry.reference,
            ) {
                (_, Some(id), _) => format!("shelf game {id} at adoption"),
                (Some(set), None, _) => {
                    format!("backing game {} was outside Library", set.backing_game_id)
                }
                (None, None, RaChecklistReference::Game { .. }) => {
                    "outside Library at adoption".into()
                }
                (None, None, _) => "unresolved at adoption".into(),
            };
            println!("- {reference} ({status})");
        }
    }
}

fn print_change(json: bool, updated: bool, changed: &str, unchanged: &str) -> Result<()> {
    if json {
        emit_json(&ShelfChange { updated })
    } else {
        println!("{}", if updated { changed } else { unchanged });
        Ok(())
    }
}

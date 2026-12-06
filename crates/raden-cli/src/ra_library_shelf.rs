use crate::{checklist_reference_label, emit_json, print_ra_checklist, terminal_label};
use clap::{Subcommand, ValueEnum};
use rabbitden_core::{
    Library, LibraryLocation, RaAdoptedGameChecklist, RaChecklistReference, RaLibraryShelf,
    RaLibraryShelfMoveDirection, Result,
};
use serde::Serialize;
use std::{
    num::NonZeroU32,
    path::{Path, PathBuf},
};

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
        /// Browse archived shelves.
        #[arg(long)]
        archived: bool,
    },
    /// Hide a shelf from the active list and keep its contents.
    Archive { shelf_id: String },
    /// Return an archived shelf to the active list.
    Restore { shelf_id: String },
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
    /// Move a visible game earlier or later by one position.
    Move {
        shelf_id: String,
        game_id: NonZeroU32,
        #[arg(value_enum)]
        direction: ShelfMove,
    },
    /// Pin a previewed RetroAchievements game checklist to a new manual shelf.
    AdoptChecklist { name: String, link: String },
    /// Adopt a reviewed game checklist revision into the same shelf.
    AdoptRevision {
        shelf_id: String,
        link: String,
        /// Pinned revision token from compare-checklist.
        #[arg(long)]
        from: String,
    },
    /// Show the current or an earlier checklist source.
    ChecklistSource {
        shelf_id: String,
        #[arg(long)]
        revision: Option<NonZeroU32>,
    },
    /// Compare a proposed checklist link with the pinned source.
    CompareChecklist { shelf_id: String, link: String },
    /// Export a saved checklist as a draft offline HTML reference.
    ExportReadingReference {
        shelf_id: String,
        /// Path to a new HTML file in an existing directory.
        output: PathBuf,
        /// Export this saved revision instead of the current pin.
        #[arg(long)]
        revision: Option<NonZeroU32>,
        /// Include the current private shelf note in the HTML.
        #[arg(long)]
        include_private_note: bool,
    },
    /// Rename a saved shelf.
    Rename { shelf_id: String, name: String },
    /// Read or change one shelf's private notes.
    Notes {
        shelf_id: String,
        #[command(subcommand)]
        change: Option<NotesChange>,
    },
}

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum ShelfMove {
    Earlier,
    Later,
}

#[derive(Subcommand)]
pub(crate) enum NotesChange {
    /// Replace the notes with text from a local UTF-8 file.
    Set { file: PathBuf },
    /// Clear the saved notes.
    Clear,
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
        Command::List {
            limit,
            after,
            archived,
        } => {
            let page = library
                .ra_library_shelves(limit, after.as_deref(), archived)
                .await?;
            if json {
                emit_json(&page)?;
            } else if page.shelves.is_empty() {
                println!(
                    "{}",
                    if archived {
                        "No archived shelves on this page."
                    } else {
                        "No saved shelves on this page."
                    }
                );
            } else {
                for shelf in &page.shelves {
                    print_shelf(shelf);
                }
                if let Some(after) = page.next_after_shelf_id {
                    println!(
                        "Use --after {after} with the same list options for the next shelf page."
                    );
                }
            }
        }
        Command::Archive { shelf_id } => {
            let updated = library
                .set_ra_library_shelf_archived(&shelf_id, true)
                .await?;
            print_change(
                json,
                updated,
                "Archived the shelf.",
                "The shelf is already archived.",
            )?;
        }
        Command::Restore { shelf_id } => {
            let updated = library
                .set_ra_library_shelf_archived(&shelf_id, false)
                .await?;
            print_change(
                json,
                updated,
                "Restored the shelf.",
                "The shelf is already active.",
            )?;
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
        Command::Move {
            shelf_id,
            game_id,
            direction,
        } => {
            let (direction, moved, boundary) = match direction {
                ShelfMove::Earlier => (
                    RaLibraryShelfMoveDirection::Earlier,
                    "Moved the game earlier.",
                    "The game is already first on this shelf.",
                ),
                ShelfMove::Later => (
                    RaLibraryShelfMoveDirection::Later,
                    "Moved the game later.",
                    "The game is already last on this shelf.",
                ),
            };
            let updated = library
                .move_ra_library_shelf_game(&shelf_id, game_id, direction)
                .await?;
            print_change(json, updated, moved, boundary)?;
        }
        Command::AdoptChecklist { name, link } => {
            let adopted = library.adopt_ra_game_checklist(&name, &link).await?;
            if json {
                emit_json(&adopted)?;
            } else {
                print_checklist_source(&adopted);
            }
        }
        Command::ChecklistSource { shelf_id, revision } => {
            let source = library
                .ra_library_shelf_checklist_source(&shelf_id, revision)
                .await?;
            if json {
                emit_json(&source)?;
            } else if let Some(source) = source {
                print_checklist_source(&source);
            } else {
                println!(
                    "{}",
                    match revision {
                        Some(_) => "This checklist revision could not be found.",
                        None => "This shelf has no adopted checklist source.",
                    }
                );
            }
        }
        Command::AdoptRevision { .. } => unreachable!("adoption opens an existing workspace"),
        Command::CompareChecklist { .. } => unreachable!("comparison opens an existing workspace"),
        Command::ExportReadingReference { .. } => {
            unreachable!("reading references open an existing workspace")
        }
        Command::Rename { shelf_id, name } => {
            let shelf = library.rename_ra_library_shelf(&shelf_id, &name).await?;
            if json {
                emit_json(&shelf)?;
            } else {
                print_shelf(&shelf);
            }
        }
        Command::Notes { shelf_id, change } => {
            shelf_notes(library, &shelf_id, change, json).await?;
        }
    }
    Ok(0)
}

fn print_shelf(shelf: &RaLibraryShelf) {
    println!("{} (shelf {})", terminal_label(&shelf.name), shelf.shelf_id);
}

async fn shelf_notes(
    library: &Library,
    shelf_id: &str,
    change: Option<NotesChange>,
    json: bool,
) -> Result<()> {
    let message = match change {
        Some(NotesChange::Set { file }) => {
            library
                .set_ra_library_shelf_notes_from_file(shelf_id, file)
                .await?;
            "Shelf notes saved."
        }
        Some(NotesChange::Clear) => {
            library.set_ra_library_shelf_notes(shelf_id, "").await?;
            "Shelf notes cleared."
        }
        None => {
            let notes = library.ra_library_shelf_notes(shelf_id).await?;
            if json {
                emit_json(&serde_json::json!({ "notes": notes }))?;
            } else if notes.is_empty() {
                println!("This shelf has no notes.");
            } else {
                for line in notes.lines() {
                    println!("{}", terminal_label(line));
                }
            }
            return Ok(());
        }
    };
    if json {
        emit_json(&serde_json::json!({ "saved": true }))?;
    } else {
        println!("{message}");
    }
    Ok(())
}

fn print_checklist_source(adoption: &RaAdoptedGameChecklist) {
    print_shelf(&adoption.shelf);
    println!(
        "Checklist revision {} for {} adopted {}",
        adoption.revision,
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
            let reference = checklist_reference_label(&entry.reference);
            let status = match (
                &entry.verified_set,
                entry.initial_shelf_game_id,
                &entry.reference,
            ) {
                (_, Some(id), _) => format!("shelf game {id} at adoption"),
                (Some(set), None, _) => {
                    format!(
                        "backing game {} was ineligible for checklist adoption",
                        set.backing_game_id
                    )
                }
                (None, None, RaChecklistReference::Game { .. }) => {
                    "ineligible for checklist adoption".into()
                }
                (None, None, _) => "unresolved at adoption".into(),
            };
            println!("- {reference} ({status})");
        }
    }
}

pub(crate) async fn adopt_revision(
    location: &LibraryLocation,
    shelf_id: &str,
    link: &str,
    from: &str,
    json: bool,
) -> Result<u8> {
    let result = location
        .adopt_ra_game_checklist_revision(shelf_id, link, from)
        .await?;
    if json {
        emit_json(&result)?;
    } else if result.updated {
        println!(
            "Pinned checklist revision {} and added {} shelf games.",
            result.adoption.revision, result.added_games
        );
    } else {
        println!(
            "This link is already pinned at revision {}.",
            result.adoption.revision
        );
    }
    Ok(0)
}

pub(crate) async fn compare_checklist(
    location: &LibraryLocation,
    shelf_id: &str,
    link: &str,
    json: bool,
) -> Result<u8> {
    let comparison = location
        .compare_ra_library_shelf_checklist(shelf_id, link)
        .await?;
    if json {
        emit_json(&comparison)?;
    } else if let Some(comparison) = comparison {
        print_checklist_comparison(&comparison);
    } else {
        println!("This shelf has no adopted checklist source.");
    }
    Ok(0)
}

pub(crate) async fn export_reading_reference(
    location: &LibraryLocation,
    shelf_id: &str,
    output: &Path,
    revision: Option<NonZeroU32>,
    include_private_note: bool,
    json: bool,
) -> Result<u8> {
    let receipt = location
        .export_ra_checklist_reading_reference(shelf_id, revision, output, include_private_note)
        .await?;
    if json {
        emit_json(&receipt)?;
    } else {
        println!(
            "Saved draft revision {} with {} references to {}.",
            receipt.revision,
            receipt.reference_count,
            terminal_label(&receipt.output)
        );
        if receipt.includes_private_note {
            println!("The file includes your private shelf note.");
        }
        if let Some(error) = &receipt.directory_sync_error {
            eprintln!(
                "The file is visible, but RADen could not sync its directory. {}",
                terminal_label(error)
            );
        }
    }
    Ok(u8::from(receipt.directory_sync_error.is_some()))
}

fn print_checklist_comparison(comparison: &rabbitden_core::RaGameChecklistComparison) {
    println!("Pinned revision {}", comparison.pinned_revision);
    println!("Pinned revision token {}", comparison.pinned_revision_token);
    if comparison.target_account_changed {
        println!("The target account name changed.");
    }
    if comparison.ordered_groups_changed {
        println!("The ordered checklist groups changed.");
    }
    if !comparison.target_account_changed && !comparison.ordered_groups_changed {
        println!("Both links describe the same checklist.");
    }
    for reference in &comparison.added_references {
        println!(
            "Added in proposed link · {}",
            checklist_reference_label(reference)
        );
    }
    for reference in &comparison.absent_references {
        println!(
            "Absent from proposed link · {}",
            checklist_reference_label(reference)
        );
    }
    println!("\nPinned checklist");
    print_ra_checklist(&comparison.pinned, None);
    println!("{}", terminal_label(&comparison.pinned.source_url));
    println!("\nProposed checklist");
    print_ra_checklist(&comparison.candidate, None);
    println!("{}", terminal_label(&comparison.candidate.source_url));
}

fn print_change(json: bool, updated: bool, changed: &str, unchanged: &str) -> Result<()> {
    if json {
        emit_json(&ShelfChange { updated })
    } else {
        println!("{}", if updated { changed } else { unchanged });
        Ok(())
    }
}

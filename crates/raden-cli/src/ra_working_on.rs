use crate::{emit_json, terminal_label};
use clap::{Args, Subcommand, ValueEnum};
use rabbitden_core::{
    LibraryLocation, RaWorkingOnAdd, RaWorkingOnMove, RaWorkingOnMoveDirection,
    RaWorkingOnNoteSave, Result,
};
use std::{num::NonZeroU32, path::PathBuf};

#[derive(Args)]
pub(crate) struct Request {
    game_id: NonZeroU32,
    set_id: NonZeroU32,
    /// Use this saved profile instead of the local account selection.
    #[arg(long, value_name = "ULID")]
    account: Option<String>,
    #[command(subcommand)]
    action: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Read objectives in their saved order.
    List {
        #[arg(long, default_value_t = 50, value_parser = clap::value_parser!(u16).range(1..=100))]
        limit: u16,
        /// Continue using the cursor from the previous page.
        #[arg(long)]
        cursor: Option<String>,
    },
    /// Add an achievement listed in the saved published set.
    Add { achievement_id: NonZeroU32 },
    /// Remove an achievement from this plan.
    Remove { achievement_id: NonZeroU32 },
    /// Move an objective earlier or later in this plan.
    Move {
        achievement_id: NonZeroU32,
        #[arg(value_enum)]
        direction: MoveDirection,
    },
    /// Read or change private notes for this objective.
    Notes {
        achievement_id: NonZeroU32,
        #[command(subcommand)]
        change: Option<NotesChange>,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum MoveDirection {
    Earlier,
    Later,
}

#[derive(Subcommand)]
enum NotesChange {
    /// Save the exact UTF-8 text from a local file.
    Set { file: PathBuf },
    /// Remove the saved note.
    Clear,
}

pub(crate) async fn run(location: &LibraryLocation, request: &Request, json: bool) -> Result<u8> {
    let Request {
        game_id,
        set_id,
        account,
        action,
    } = request;
    let account = account.as_deref();
    match action {
        Action::List { limit, cursor } => {
            let page = location
                .ra_working_on_page(account, *game_id, *set_id, *limit, cursor.as_deref())
                .await?;
            if json {
                emit_json(&page)?;
            } else if page.entries.is_empty() {
                println!("No saved objectives on this page.");
            } else {
                for entry in page.entries {
                    let achievement_id = entry.achievement_id;
                    match entry.published_in_saved_set {
                        Some(true) => println!("Achievement {achievement_id}"),
                        Some(false) => println!(
                            "Achievement {achievement_id} is absent from the saved published set."
                        ),
                        None => println!(
                            "Achievement {achievement_id} (saved set membership unavailable)"
                        ),
                    }
                }
                if let Some(cursor) = page.next_cursor {
                    println!(
                        "Use --cursor '{cursor}' with the same profile, game and set to continue."
                    );
                }
            }
            Ok(0)
        }
        Action::Add { achievement_id } => {
            let result = location
                .open()
                .await?
                .add_ra_working_on(account, *game_id, *set_id, *achievement_id)
                .await?;
            if json {
                emit_json(&result)?;
            } else {
                match result {
                    RaWorkingOnAdd::Added => {
                        println!("Added achievement {achievement_id} to Working on.")
                    }
                    RaWorkingOnAdd::AlreadyAdded => {
                        println!("Achievement {achievement_id} is already in Working on.")
                    }
                    RaWorkingOnAdd::MembershipUnavailable => println!(
                        "Import a public capture with the published IDs for this exact set before adding an objective."
                    ),
                    RaWorkingOnAdd::AchievementNotPublished => println!(
                        "The saved published set does not list achievement {achievement_id}."
                    ),
                }
            }
            Ok(u8::from(matches!(
                result,
                RaWorkingOnAdd::MembershipUnavailable | RaWorkingOnAdd::AchievementNotPublished
            )))
        }
        Action::Notes {
            achievement_id,
            change,
        } => match change {
            None => {
                let notes = location
                    .ra_working_on_note(account, *game_id, *set_id, *achievement_id)
                    .await?;
                if json {
                    emit_json(&serde_json::json!({ "notes": notes }))?;
                } else if let Some(notes) = notes {
                    for line in notes.lines() {
                        println!("{}", terminal_label(line));
                    }
                } else {
                    println!("This objective has no saved note.");
                }
                Ok(0)
            }
            Some(NotesChange::Set { file }) => {
                let result = location
                    .open()
                    .await?
                    .save_ra_working_on_note_from_file(
                        account,
                        *game_id,
                        *set_id,
                        *achievement_id,
                        file,
                    )
                    .await?;
                if json {
                    emit_json(&result)?;
                } else {
                    match result {
                        RaWorkingOnNoteSave::Saved => println!("Working on note saved."),
                        RaWorkingOnNoteSave::ObjectiveUnavailable => println!(
                            "Add this objective to Working on before saving its first note."
                        ),
                        RaWorkingOnNoteSave::NoteChanged => {
                            println!("The saved note changed. Read it again before editing.")
                        }
                        RaWorkingOnNoteSave::InvalidNoteLength => {
                            println!("Choose a nonempty UTF-8 notes file of at most 64 KiB.")
                        }
                    }
                }
                Ok(u8::from(!matches!(result, RaWorkingOnNoteSave::Saved)))
            }
            Some(NotesChange::Clear) => {
                let cleared = location
                    .open()
                    .await?
                    .clear_ra_working_on_note(account, *game_id, *set_id, *achievement_id)
                    .await?;
                if json {
                    emit_json(&cleared)?;
                } else if cleared {
                    println!("Working on note cleared.");
                } else {
                    println!("This objective has no saved note.");
                }
                Ok(0)
            }
        },
        Action::Move {
            achievement_id,
            direction,
        } => {
            let direction = match direction {
                MoveDirection::Earlier => RaWorkingOnMoveDirection::Earlier,
                MoveDirection::Later => RaWorkingOnMoveDirection::Later,
            };
            let result = location
                .open()
                .await?
                .move_ra_working_on(account, *game_id, *set_id, *achievement_id, direction)
                .await?;
            if json {
                emit_json(&result)?;
            } else {
                match result {
                    RaWorkingOnMove::Moved => println!("Moved achievement {achievement_id}."),
                    RaWorkingOnMove::AtBoundary => println!(
                        "Achievement {achievement_id} is already at the end of the list in that direction."
                    ),
                    RaWorkingOnMove::ObjectiveNotFound => {
                        println!("Achievement {achievement_id} is absent from Working on.")
                    }
                }
            }
            Ok(0)
        }
        Action::Remove { achievement_id } => {
            let removed = location
                .open()
                .await?
                .remove_ra_working_on(account, *game_id, *set_id, *achievement_id)
                .await?;
            if json {
                emit_json(&removed)?;
            } else if removed {
                println!("Removed achievement {achievement_id} from Working on.");
            } else {
                println!("Achievement {achievement_id} is absent from Working on.");
            }
            Ok(0)
        }
    }
}

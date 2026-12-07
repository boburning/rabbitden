use crate::{emit_json, terminal_label};
use clap::{Args, Subcommand, ValueEnum};
use rabbitden_core::{
    Error, LibraryLocation, Memory, MemoryFields, MemoryFilter, MemoryImageChange, MemorySummary,
    Result,
};
use std::{num::NonZeroU32, path::PathBuf};

#[derive(Subcommand)]
pub(crate) enum Request {
    /// Save a new memory. An image is copied in; the original file is not changed.
    Add {
        /// The calendar day of the memory, as YYYY-MM-DD.
        #[arg(long)]
        day: String,
        /// Up to 120 visible characters.
        #[arg(long)]
        title: String,
        /// Up to 64 KiB of text.
        #[arg(long, default_value = "")]
        note: String,
        /// RetroAchievements game ID.
        #[arg(long)]
        game: Option<NonZeroU32>,
        #[arg(long, value_enum, default_value_t = Switch::Off)]
        favorite: Switch,
        /// Hide the title in lists until spoilers are revealed.
        #[arg(long, value_enum, default_value_t = Switch::Off)]
        spoiler: Switch,
        /// A PNG, JPEG, WebP or GIF image of 8 MiB or less.
        #[arg(long)]
        image: Option<PathBuf>,
    },
    /// List memories, newest day first.
    List {
        /// Only memories for this RetroAchievements game ID.
        #[arg(long)]
        game: Option<NonZeroU32>,
        /// Only favorite memories.
        #[arg(long)]
        favorites: bool,
        /// Show the titles of spoiler memories.
        #[arg(long)]
        reveal_spoilers: bool,
        #[arg(long, default_value_t = 50, value_parser = clap::value_parser!(u16).range(1..=100))]
        limit: u16,
        /// Continue after the memory ID printed by the previous page.
        #[arg(long)]
        after: Option<String>,
    },
    /// Show one memory, including a spoiler memory's title and note.
    Show { memory_id: String },
    /// Change a memory. Options you leave out keep their saved values.
    Edit {
        memory_id: String,
        /// The `updated` value printed when you last read the memory.
        #[arg(long)]
        expected_updated_at: String,
        #[arg(long)]
        day: Option<String>,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        note: Option<String>,
        #[arg(long, conflicts_with = "no_game")]
        game: Option<NonZeroU32>,
        /// Remove the game from the memory.
        #[arg(long)]
        no_game: bool,
        #[arg(long, value_enum)]
        favorite: Option<Switch>,
        #[arg(long, value_enum)]
        spoiler: Option<Switch>,
        /// Replace the image with a copy of this file.
        #[arg(long, conflicts_with = "remove_image")]
        image: Option<PathBuf>,
        #[arg(long)]
        remove_image: bool,
    },
    /// Remove a memory and its image.
    Remove {
        memory_id: String,
        /// The `updated` value printed when you last read the memory.
        #[arg(long)]
        expected_updated_at: String,
    },
    /// Write a copy of a memory's image to a new file. This does not publish it.
    ExportImage(ExportArgs),
}

#[derive(Args)]
pub(crate) struct ExportArgs {
    memory_id: String,
    /// The new file to create. An existing file is never replaced.
    #[arg(long)]
    to: PathBuf,
}

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum Switch {
    On,
    Off,
}

impl From<Switch> for bool {
    fn from(value: Switch) -> Self {
        matches!(value, Switch::On)
    }
}

const LOCAL_ONLY: &str = "Memories are private local records. They are not shared, and they do not change points, awards, sessions or playtime.";

pub(crate) async fn run(location: &LibraryLocation, request: Request, json: bool) -> Result<u8> {
    match request {
        Request::Add {
            day,
            title,
            note,
            game,
            favorite,
            spoiler,
            image,
        } => {
            let fields = MemoryFields {
                day,
                game_id: game,
                title,
                note,
                favorite: favorite.into(),
                spoiler: spoiler.into(),
            };
            let memory = location.add_memory(fields, image).await?;
            if json {
                emit_json(&memory)?;
            } else {
                println!("Saved the memory.");
                print_memory(&memory);
                println!("{LOCAL_ONLY}");
            }
        }
        Request::List {
            game,
            favorites,
            reveal_spoilers,
            limit,
            after,
        } => {
            let filter = MemoryFilter {
                game_id: game,
                favorites_only: favorites,
                reveal_spoilers,
            };
            let page = location.memories(filter, limit, after.as_deref()).await?;
            if json {
                emit_json(&page)?;
            } else if page.memories.is_empty() {
                println!("No memories on this page.");
            } else {
                for memory in &page.memories {
                    print_summary(memory);
                }
                if let Some(after) = page.next_after {
                    println!("Use --after {} to continue.", terminal_label(&after));
                }
            }
        }
        Request::Show { memory_id } => {
            let memory = location
                .memory(&memory_id)
                .await?
                .ok_or(Error::InvalidMemory("No saved memory has this ID"))?;
            if json {
                emit_json(&memory)?;
            } else {
                print_memory(&memory);
            }
        }
        Request::Edit {
            memory_id,
            expected_updated_at,
            day,
            title,
            note,
            game,
            no_game,
            favorite,
            spoiler,
            image,
            remove_image,
        } => {
            let saved = location
                .memory(&memory_id)
                .await?
                .ok_or(Error::InvalidMemory("No saved memory has this ID"))?;
            let fields = MemoryFields {
                day: day.unwrap_or(saved.day),
                game_id: if no_game {
                    None
                } else {
                    game.or(saved.game_id)
                },
                title: title.unwrap_or(saved.title),
                note: note.unwrap_or(saved.note),
                favorite: favorite.map_or(saved.favorite, bool::from),
                spoiler: spoiler.map_or(saved.spoiler, bool::from),
            };
            let image = match (image, remove_image) {
                (Some(path), _) => MemoryImageChange::Replace(path),
                (None, true) => MemoryImageChange::Remove,
                (None, false) => MemoryImageChange::Keep,
            };
            // The core refuses the edit if the memory changed after `expected_updated_at`.
            let memory = location
                .edit_memory(&memory_id, &expected_updated_at, fields, image)
                .await?;
            if json {
                emit_json(&memory)?;
            } else {
                println!("Saved the memory.");
                print_memory(&memory);
            }
        }
        Request::Remove {
            memory_id,
            expected_updated_at,
        } => {
            location
                .remove_memory(&memory_id, &expected_updated_at)
                .await?;
            if json {
                emit_json(&serde_json::json!({ "memoryId": memory_id, "removed": true }))?;
            } else {
                println!("Removed the memory and its image.");
            }
        }
        Request::ExportImage(ExportArgs { memory_id, to }) => {
            let export = location.export_memory_image(&memory_id, &to).await?;
            if json {
                emit_json(&export)?;
            } else {
                println!(
                    "Wrote a copy of the image ({}, {} bytes) to {}.",
                    export.image_type,
                    export.bytes,
                    terminal_label(&export.path.display().to_string())
                );
                println!("The copy is a local file. RAbbitDen did not share it.");
            }
        }
    }
    Ok(0)
}

fn game_label(game: Option<NonZeroU32>) -> String {
    game.map_or_else(|| "no game".into(), |game| format!("game {game}"))
}

fn print_summary(memory: &MemorySummary) {
    let title = memory
        .title
        .as_deref()
        .map_or_else(|| "Spoiler hidden".into(), terminal_label);
    let mut marks = Vec::new();
    if memory.favorite {
        marks.push("favorite");
    }
    if memory.spoiler {
        marks.push("spoiler");
    }
    if memory.has_image {
        marks.push("image");
    }
    let marks = if marks.is_empty() {
        String::new()
    } else {
        format!(" [{}]", marks.join(", "))
    };
    println!(
        "{} · {} · {title}{marks}",
        memory.day,
        game_label(memory.game_id)
    );
    println!(
        "  {} · updated {}",
        memory.memory_id,
        terminal_label(&memory.updated_at)
    );
}

fn print_memory(memory: &Memory) {
    println!("{}", terminal_label(&memory.title));
    println!("  ID: {}", memory.memory_id);
    println!("  Day: {}", memory.day);
    println!("  Game: {}", game_label(memory.game_id));
    println!("  Favorite: {}", if memory.favorite { "yes" } else { "no" });
    println!("  Spoiler: {}", if memory.spoiler { "yes" } else { "no" });
    match (&memory.image_type, memory.image_bytes) {
        (Some(kind), Some(bytes)) => println!("  Image: {kind}, {bytes} bytes"),
        _ => println!("  Image: none"),
    }
    println!("  Updated: {}", terminal_label(&memory.updated_at));
    if !memory.note.is_empty() {
        println!("  Note:");
        for line in memory.note.lines() {
            println!("    {}", terminal_label(line));
        }
    }
}

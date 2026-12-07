use crate::{emit_json, terminal_label};
use clap::Subcommand;
use rabbitden_core::{BlindMode, LibraryLocation, Result};

#[derive(Subcommand)]
pub(crate) enum Request {
    /// Show whether Blind is on.
    Status,
    /// Keep spoiler memories hidden in lists. You can still open one memory at a time.
    On,
    /// Turn Blind off. Lists keep spoilers hidden until you ask to show them.
    Off,
}

pub(crate) async fn run(location: &LibraryLocation, request: Request, json: bool) -> Result<u8> {
    let mode = match request {
        Request::Status => location.blind_mode().await?,
        Request::On => location.set_blind_mode(true).await?,
        Request::Off => location.set_blind_mode(false).await?,
    };
    if json {
        emit_json(&mode)?;
    } else {
        print_mode(&mode);
    }
    Ok(0)
}

fn print_mode(mode: &BlindMode) {
    if mode.enabled {
        println!("Blind is on. Spoiler memories stay hidden in lists; open one to see it.");
    } else {
        println!("Blind is off.");
    }
    if let Some(updated) = &mode.updated_at {
        println!("Saved {}", terminal_label(updated));
    }
}

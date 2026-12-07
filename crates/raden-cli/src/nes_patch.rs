use crate::{emit_json, print_ra_probe, terminal_label};
use clap::Subcommand;
use rabbitden_core::{
    ArchiveReadLimitOverrides, Error, LibraryLocation, RaNesPatchResult, RaNesPatchReview, Result,
};
use serde::Deserialize;
use std::{
    io::{self, Read},
    num::NonZeroU32,
    path::PathBuf,
};

const MAX_REVIEW_BYTES: u64 = 4 * 1024;

#[derive(Subcommand)]
pub(crate) enum Request {
    /// Preview a supplied local BPS or IPS patch. Use --json to retain the review for save.
    Review {
        /// Library copy ID of the original file.
        copy_id: String,
        /// The local patch file or an archive containing one patch.
        patch: PathBuf,
        /// Source file SHA-256 from the saved inventory entry.
        #[arg(long, value_name = "SHA256")]
        source_sha256: String,
        /// Game ID from the saved NES/Famicom Supported Game Hashes listing.
        #[arg(long)]
        page_game_id: NonZeroU32,
        /// Select IPS and supply its expected decoded NES input SHA-256. Omit for BPS.
        #[arg(long, value_name = "SHA256")]
        ips_source_sha256: Option<String>,
    },
    /// Read successful review JSON from stdin, then save a separate copy and its history receipt.
    Save {
        /// The same local patch selected in the review.
        patch: PathBuf,
        /// New file inside the original copy’s registered Library folder.
        output: PathBuf,
    },
}

#[derive(Deserialize)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
enum ReviewInput {
    Ready { review: RaNesPatchReview },
}

pub(crate) async fn run(
    location: &LibraryLocation,
    request: Request,
    read_limits: ArchiveReadLimitOverrides,
    json: bool,
) -> Result<u8> {
    let result = match request {
        Request::Review {
            copy_id,
            patch,
            source_sha256,
            page_game_id,
            ips_source_sha256,
        } => {
            location
                .review_saved_nes_patch(
                    &copy_id,
                    &source_sha256.to_ascii_lowercase(),
                    page_game_id.get(),
                    &patch,
                    ips_source_sha256.as_deref(),
                    read_limits,
                )
                .await?
        }
        Request::Save { patch, output } => {
            let ReviewInput::Ready { review } = read_review(io::stdin().lock())?;
            location
                .save_nes_patch_in_history(review, &patch, &output, read_limits)
                .await?
        }
    };
    if json {
        emit_json(&result)?;
    } else {
        print_result(&result);
    }
    let complete = matches!(
        result,
        RaNesPatchResult::Ready { .. }
            | RaNesPatchResult::Saved {
                directory_sync_error: None,
                ..
            }
    );
    Ok(u8::from(!complete))
}

fn read_review(input: impl Read) -> Result<ReviewInput> {
    let mut bytes = Vec::new();
    input
        .take(MAX_REVIEW_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|source| Error::Io {
            path: PathBuf::from("stdin"),
            source,
        })?;
    if bytes.len() as u64 > MAX_REVIEW_BYTES {
        return Err(Error::InvalidStoredValue(
            "The patch review exceeds 4 KiB".into(),
        ));
    }
    serde_json::from_slice(&bytes).map_err(|_| {
        Error::InvalidStoredValue("Supply the successful NES patch review JSON on stdin".into())
    })
}

fn print_result(result: &RaNesPatchResult) {
    use RaNesPatchResult as State;

    match result {
        State::Ready { review } => {
            println!(
                "NES/Famicom game {} · {}",
                review.page_game_id,
                terminal_label(&review.listing_title)
            );
            println!("Listing capture SHA-256 {}", review.listing_capture_sha256);
            println!("Source file SHA-256 {}", review.source_sha256);
            if let Some(ips_source) = &review.ips_source_sha256 {
                println!("Decoded IPS input SHA-256 {ips_source}");
            }
            println!("Patch file SHA-256 {}", review.patch_sha256);
            println!("Output SHA-256 {}", review.output_sha256);
            println!("RetroAchievements hash {}", review.ra_hash);
            println!(
                "Run this review with --json and pass the result to nes-patch save to continue."
            );
        }
        State::Saved {
            output,
            directory_sync_error,
            copy,
            ..
        } => {
            println!("Prepared {}", terminal_label(&output.to_string_lossy()));
            println!("Output SHA-256 {}", copy.output_sha256);
            println!("RetroAchievements hash {}", copy.ra_hash);
            if let Some(error) = directory_sync_error {
                eprintln!(
                    "The file is visible but its history receipt was not saved. Could not sync the output folder · {}",
                    terminal_label(error)
                );
            } else {
                println!("Saved the receipt in preparation history.");
            }
        }
        State::UnsupportedPlatform => eprintln!("NES patch preparation is unavailable here."),
        State::CopyRejected { reason } => print_ra_probe(reason),
        State::PatchRejected { reason } => eprintln!("Patch rejected · {}", terminal_label(reason)),
        State::ListingUnverified { ra_hash } => {
            eprintln!("Hash {ra_hash} needs a unique match to the selected listing.")
        }
        State::ReviewChanged => {
            eprintln!("The patch or saved listing changed. Review the patch again.")
        }
        State::OutputExists => eprintln!("The output file already exists."),
        State::DestinationRecorded => {
            eprintln!("An earlier preparation uses this path. Choose a new filename or folder.")
        }
        State::InvalidOutputExtension => eprintln!("Choose an output file ending in .nes."),
    }
}

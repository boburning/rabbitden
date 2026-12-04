use rabbitden_core::{Library, RaPreparation, RaPreparationBatchOutcome, Result};
use std::path::Path;

pub(super) async fn run(library: &Library, request: &Path, json: bool) -> Result<u8> {
    let batch = library.prepare_ra_batch_from_file(request).await?;
    if json {
        super::emit_json(&batch)?;
    } else {
        for (index, item) in batch.items.iter().enumerate() {
            let output = item.output.display();
            print!("Item {} ({output}) ", index + 1);
            match &item.outcome {
                RaPreparationBatchOutcome::Reviewed { preparation } => match preparation.as_ref() {
                    RaPreparation::Prepared { copy } => {
                        println!("prepared with RA hash {}", copy.ra_hash);
                        if let Some(error) = &copy.directory_sync_error {
                            println!(
                                "  The file was created. Its directory could not be synced. {error}"
                            );
                        }
                    }
                    RaPreparation::CopyRejected { reason } => super::print_ra_probe(reason),
                    RaPreparation::PatchRejected { reason } => println!("patch rejected. {reason}"),
                    RaPreparation::ListingUnverified { ra_hash } => {
                        println!("hash {ra_hash} has no unique match to the selected listing.");
                    }
                    RaPreparation::InvalidOutputExtension { expected } => {
                        println!("choose an output ending in .{expected}.");
                    }
                    RaPreparation::InvalidOutputExtensions { allowed } => {
                        println!(
                            "choose an output ending in one of .{}.",
                            allowed.join(", .")
                        );
                    }
                    RaPreparation::OutputExists { .. } => println!("output already exists."),
                    _ => println!("preparation refused. Use --json to read the full result."),
                },
                RaPreparationBatchOutcome::Failed { message, .. } => println!("{message}"),
            }
        }
    }
    Ok(u8::from(!batch.items.iter().all(|item| item.completed())))
}

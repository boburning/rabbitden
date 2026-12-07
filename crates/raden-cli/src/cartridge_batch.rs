use rabbitden_core::{
    ArchiveReadLimitOverrides, Library, RaPreparation, RaPreparationBatchOutcome,
    RaPreparationBatchResume, RaPreparationBatchVerificationOutcome, RaPreparedVerificationState,
    Result, verify_ra_preparation_batch_from,
};
use std::path::Path;

pub(super) async fn verify(
    request: &Path,
    previous: RaPreparationBatchResume,
    overrides: ArchiveReadLimitOverrides,
    json: bool,
) -> Result<u8> {
    use RaPreparationBatchVerificationOutcome as Outcome;

    let reviewed = verify_ra_preparation_batch_from(request, previous, overrides).await?;
    if json {
        super::emit_json(&reviewed)?;
    } else {
        for (index, item) in reviewed.items.iter().enumerate() {
            println!("Item {} ({:?})", index + 1, item.output);
            match &item.outcome {
                Outcome::ReceiptChecked { verification } => {
                    super::print_prepared_verification(&verification.state);
                }
                Outcome::NoReceipt => println!("The saved result has no receipt for this item."),
                Outcome::NotRecorded => {
                    println!("There is no complete checkpoint record for this item.")
                }
                Outcome::Failed { message, .. } => println!("{}", message.escape_debug()),
            }
        }
    }
    Ok(u8::from(!reviewed.items.iter().all(|item| {
        matches!(
            &item.outcome,
            Outcome::ReceiptChecked { verification }
                if matches!(verification.state, RaPreparedVerificationState::Verified { .. })
        )
    })))
}

pub(super) async fn run(
    library: &Library,
    request: &Path,
    previous: Option<RaPreparationBatchResume>,
    checkpoint: Option<&Path>,
    json: bool,
) -> Result<u8> {
    let batch = library
        .prepare_ra_batch_from_files(request, previous, checkpoint)
        .await?;
    if json {
        super::emit_json(&batch)?;
    } else {
        for (index, item) in batch.items.iter().enumerate() {
            let output = rabbitden_core::display_path(&item.output.to_string_lossy()).into_owned();
            print!("Item {} ({output}) ", index + 1);
            match &item.outcome {
                RaPreparationBatchOutcome::Reviewed { preparation, .. } => match preparation
                    .as_ref()
                {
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
                    RaPreparation::DestinationRecorded { .. } => {
                        println!("an earlier preparation uses that location.")
                    }
                    RaPreparation::PatchNotListed => {
                        println!("no qualified RAPatches archive is listed for this choice.");
                    }
                    RaPreparation::PatchSelectionRequired { target_ra_hashes } => {
                        println!("several catalog patches match the saved listing.");
                        println!("  Set catalogPatch.targetRaHash to one of these hashes.");
                        for hash in target_ra_hashes {
                            println!("  {hash}");
                        }
                    }
                    RaPreparation::PatchListingsUnverified { target_ra_hashes } => {
                        println!(
                            "the saved listing does not uniquely match these catalog patch targets."
                        );
                        println!("  Refresh the listing and try this item again.");
                        for hash in target_ra_hashes {
                            println!("  {hash}");
                        }
                    }
                    RaPreparation::PatchReferenceChanged => {
                        println!("the catalog patch reference changed during preparation.");
                    }
                    RaPreparation::PatchDownloadFailed { reason } => println!("{reason}"),
                    RaPreparation::PatchTargetMismatch { expected, actual } => {
                        println!("the patched copy has RA hash {actual}. Expected {expected}.");
                    }
                },
                RaPreparationBatchOutcome::Failed { message, .. } => println!("{message}"),
                RaPreparationBatchOutcome::PriorOutput { verification, .. } => {
                    match &verification.state {
                        RaPreparedVerificationState::Verified { ra_hash } => {
                            println!("kept the verified output with RA hash {ra_hash}.");
                        }
                        RaPreparedVerificationState::OutputChanged => {
                            println!("the previous output changed. RADen left it in place.");
                        }
                        RaPreparedVerificationState::EngineChanged
                        | RaPreparedVerificationState::ReaderChanged => {
                            println!("the previous receipt needs a fresh preparation.");
                        }
                        RaPreparedVerificationState::UnsupportedCartridge { reason } => {
                            super::print_ra_probe(reason);
                        }
                        _ => println!("could not verify the previous output."),
                    }
                }
            }
        }
    }
    Ok(u8::from(!batch.items.iter().all(|item| item.completed())))
}

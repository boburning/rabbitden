use rabbitden_core::{
    Error, Library, RaPreparation, RaPreparationBatchOutcome, RaPreparationBatchRequest, Result,
};
use std::{
    fs::{self, File},
    io::{self, Read as _},
    path::Path,
};

const MAX_REQUEST_BYTES: usize = 64 * 1024;

pub(super) async fn run(library: &Library, request: &Path, json: bool) -> Result<u8> {
    let requests = read_request(request)?;
    let batch = library.prepare_ra_batch(requests).await?;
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
                    RaPreparation::OutputExists { .. } => println!("output already exists."),
                    _ => println!("preparation refused. Use --json to read the full result."),
                },
                RaPreparationBatchOutcome::Failed { message, .. } => println!("{message}"),
            }
        }
    }
    Ok(u8::from(!batch.items.iter().all(|item| item.completed())))
}

fn read_request(path: &Path) -> Result<Vec<RaPreparationBatchRequest>> {
    let file_error = |source| Error::Io {
        path: path.to_owned(),
        source,
    };
    if !fs::metadata(path).map_err(file_error)?.is_file() {
        return Err(file_error(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Choose a regular batch request file",
        )));
    }
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(file_error)?
        .take((MAX_REQUEST_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(file_error)?;
    if bytes.len() > MAX_REQUEST_BYTES {
        return Err(Error::InvalidStoredValue(
            "The batch request exceeds 64 KiB".into(),
        ));
    }
    serde_json::from_slice(&bytes)
        .map_err(|error| Error::InvalidStoredValue(format!("Invalid batch request JSON. {error}")))
}

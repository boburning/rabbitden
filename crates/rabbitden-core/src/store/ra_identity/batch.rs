use super::{
    RaPreparation, RaPreparedVerification, RaPreparedVerificationState,
    receipt::verify_batch_receipt,
};
use crate::{Error, ErrorCode, Library, Result, backup::file_error, paths::open_no_follow};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read as _},
    num::NonZeroU32,
    path::{Path, PathBuf},
};

const MAX_BATCH_ITEMS: usize = 32;
const MAX_REQUEST_BYTES: usize = 64 * 1024;
const MAX_REPORT_BYTES: usize = 4 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RaPreparationBatchRequest {
    pub copy_id: String,
    pub system_id: NonZeroU32,
    pub page_game_id: NonZeroU32,
    pub output: PathBuf,
    pub bps_patch: Option<PathBuf>,
    #[cfg(feature = "ra-web-api")]
    pub catalog_patch: Option<RaBatchCatalogPatch>,
}

#[cfg(feature = "ra-web-api")]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RaBatchCatalogPatch {
    Unique,
    TargetRaHash(String),
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPreparationBatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_sha256: Option<String>,
    pub items: Vec<RaPreparationBatchItem>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPreparationBatchItem {
    pub copy_id: String,
    pub output: PathBuf,
    #[serde(flatten)]
    pub outcome: RaPreparationBatchOutcome,
}

#[derive(Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RaPreparationBatchOutcome {
    Reviewed {
        preparation: Box<RaPreparation>,
    },
    PriorOutput {
        preparation: Box<Value>,
        verification: Box<RaPreparedVerification>,
    },
    Failed {
        code: ErrorCode,
        message: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        prior_preparation: Option<Box<Value>>,
    },
}

impl RaPreparationBatchItem {
    pub fn completed(&self) -> bool {
        match &self.outcome {
            RaPreparationBatchOutcome::Reviewed { preparation } => {
                matches!(preparation.as_ref(), RaPreparation::Prepared { copy }
                    if copy.directory_sync_error.is_none())
            }
            RaPreparationBatchOutcome::PriorOutput { verification, .. } => {
                matches!(
                    verification.state,
                    RaPreparedVerificationState::Verified { .. }
                )
            }
            RaPreparationBatchOutcome::Failed { .. } => false,
        }
    }
}

impl Library {
    /// Read a bounded local request before starting any preparation work.
    pub async fn prepare_ra_batch_from_file(&self, path: &Path) -> Result<RaPreparationBatch> {
        self.run_batch_from_files(path, None).await
    }

    /// Retry a saved report for the same request, rechecking its prior outputs.
    pub async fn retry_ra_batch_from_files(
        &self,
        path: &Path,
        report: &Path,
    ) -> Result<RaPreparationBatch> {
        self.run_batch_from_files(path, Some(report)).await
    }

    async fn run_batch_from_files(
        &self,
        path: &Path,
        report: Option<&Path>,
    ) -> Result<RaPreparationBatch> {
        let path = path.to_owned();
        let report = report.map(Path::to_owned);
        let (requests, request_sha256, prior) = tokio::task::spawn_blocking(move || {
            let (requests, request_sha256) = read_request(&path)?;
            let prior = match report {
                Some(report) => read_prior_report(&report, &requests, &request_sha256)?,
                None => Vec::new(),
            };
            Ok::<_, Error>((requests, request_sha256, prior))
        })
        .await??;
        let mut batch = self.prepare_ra_batch_items(requests, prior).await?;
        batch.request_sha256 = Some(request_sha256);
        Ok(batch)
    }

    /// Prepare selected cartridges in order using the single-copy publication engine.
    pub async fn prepare_ra_batch(
        &self,
        requests: Vec<RaPreparationBatchRequest>,
    ) -> Result<RaPreparationBatch> {
        self.prepare_ra_batch_items(requests, Vec::new()).await
    }

    async fn prepare_ra_batch_items(
        &self,
        requests: Vec<RaPreparationBatchRequest>,
        prior: Vec<Option<Value>>,
    ) -> Result<RaPreparationBatch> {
        if requests.is_empty() || requests.len() > MAX_BATCH_ITEMS {
            return Err(Error::InvalidStoredValue(format!(
                "A preparation batch must contain between 1 and {MAX_BATCH_ITEMS} items"
            )));
        }
        if let Some(request) = requests.iter().find(|item| item.output.to_str().is_none()) {
            return Err(Error::UnsupportedPath(request.output.clone()));
        }
        #[cfg(feature = "ra-web-api")]
        if let Some(index) = requests
            .iter()
            .position(|item| item.bps_patch.is_some() && item.catalog_patch.is_some())
        {
            return Err(Error::InvalidStoredValue(format!(
                "Choose either bpsPatch or catalogPatch for batch item {}",
                index + 1
            )));
        }
        let mut items = Vec::with_capacity(requests.len());
        let mut prior = prior.into_iter();
        for request in requests {
            let outcome = match prior.next().flatten() {
                Some(receipt) => prior_output(receipt, &request.output).await,
                None => Ok(None),
            };
            let outcome = match outcome {
                Ok(Some(verified)) => verified,
                Ok(None) => match self.prepare_batch_item(&request).await {
                    Ok(preparation) => RaPreparationBatchOutcome::Reviewed {
                        preparation: Box::new(preparation),
                    },
                    Err(error) => failed(error),
                },
                Err(error) => failed(error),
            };
            items.push(RaPreparationBatchItem {
                copy_id: request.copy_id,
                output: request.output,
                outcome,
            });
        }
        Ok(RaPreparationBatch {
            request_sha256: None,
            items,
        })
    }

    async fn prepare_batch_item(
        &self,
        request: &RaPreparationBatchRequest,
    ) -> Result<RaPreparation> {
        let system = request.system_id.get();
        let page = request.page_game_id.get();
        match request {
            #[cfg(feature = "ra-web-api")]
            RaPreparationBatchRequest {
                catalog_patch: Some(patch),
                ..
            } => {
                let target = match patch {
                    RaBatchCatalogPatch::Unique => None,
                    RaBatchCatalogPatch::TargetRaHash(hash) => Some(hash.as_str()),
                };
                self.prepare_ra_copy_with_catalog_patch(
                    &request.copy_id,
                    system,
                    page,
                    &request.output,
                    target,
                )
                .await
            }
            RaPreparationBatchRequest {
                bps_patch: Some(patch),
                ..
            } => {
                self.prepare_ra_copy_with_bps(
                    &request.copy_id,
                    system,
                    page,
                    &request.output,
                    patch,
                )
                .await
            }
            _ => {
                self.prepare_ra_copy(&request.copy_id, system, page, &request.output)
                    .await
            }
        }
    }
}

fn failed(error: Error) -> RaPreparationBatchOutcome {
    RaPreparationBatchOutcome::Failed {
        code: error.code(),
        message: error.to_string(),
        prior_preparation: None,
    }
}

async fn prior_output(
    preparation: Value,
    output: &Path,
) -> Result<Option<RaPreparationBatchOutcome>> {
    let output = output.to_owned();
    tokio::task::spawn_blocking(move || match check_prior_output(&preparation, &output) {
        Ok(verification)
            if matches!(
                verification.state,
                RaPreparedVerificationState::OutputMissing
            ) =>
        {
            None
        }
        Ok(verification) => Some(RaPreparationBatchOutcome::PriorOutput {
            preparation: Box::new(preparation),
            verification: Box::new(verification),
        }),
        Err(error) => Some(RaPreparationBatchOutcome::Failed {
            code: error.code(),
            message: error.to_string(),
            prior_preparation: Some(Box::new(preparation)),
        }),
    })
    .await
    .map_err(Error::from)
}

fn check_prior_output(preparation: &Value, output: &Path) -> Result<RaPreparedVerification> {
    let verification = verify_batch_receipt(preparation, output)?;
    if matches!(
        verification.state,
        RaPreparedVerificationState::Verified { .. }
    ) {
        let resolved = fs::canonicalize(output).map_err(|error| file_error(output, error))?;
        if preparation["copy"]["output"].as_str().map(Path::new) != Some(resolved.as_path()) {
            return Err(Error::InvalidStoredValue(
                "The prepared output no longer resolves to the path in its batch receipt".into(),
            ));
        }
    }
    Ok(verification)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PriorReport {
    request_sha256: String,
    items: Vec<PriorItem>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PriorItem {
    copy_id: String,
    output: PathBuf,
    #[serde(flatten)]
    outcome: PriorOutcome,
}

#[derive(Deserialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
enum PriorOutcome {
    Reviewed { preparation: Value },
    PriorOutput { preparation: Value },
    Failed { prior_preparation: Option<Value> },
}

fn read_prior_report(
    path: &Path,
    requests: &[RaPreparationBatchRequest],
    request_sha256: &str,
) -> Result<Vec<Option<Value>>> {
    let bytes = read_batch_file(path, MAX_REPORT_BYTES, "batch report")?;
    let report: PriorReport = serde_json::from_slice(&bytes).map_err(|error| {
        Error::InvalidStoredValue(format!("Invalid batch report JSON. {error}"))
    })?;
    if report.request_sha256 != request_sha256 || report.items.len() != requests.len() {
        return Err(Error::InvalidStoredValue(
            "The saved batch report must match the same request and working directory".into(),
        ));
    }
    report
        .items
        .into_iter()
        .zip(requests)
        .map(|(item, request)| {
            if item.copy_id != request.copy_id || item.output != request.output {
                return Err(Error::InvalidStoredValue(
                    "A saved batch result does not match its request item".into(),
                ));
            }
            let preparation = match item.outcome {
                PriorOutcome::Reviewed { preparation } if preparation["state"] != "prepared" => {
                    if !preparation["state"].is_string() {
                        return Err(Error::InvalidStoredValue(
                            "A saved batch item has no preparation result".into(),
                        ));
                    }
                    return Ok(None);
                }
                PriorOutcome::Reviewed { preparation }
                | PriorOutcome::PriorOutput { preparation } => preparation,
                PriorOutcome::Failed { prior_preparation } => match prior_preparation {
                    Some(preparation) => preparation,
                    None => return Ok(None),
                },
            };
            let copy = &preparation["copy"];
            if preparation["state"] != "prepared"
                || copy["copyId"] != request.copy_id
                || copy["systemId"] != request.system_id.get()
                || copy["listing"]["pageGameId"] != request.page_game_id.get()
                || !copy["output"]
                    .as_str()
                    .is_some_and(|path| Path::new(path).is_absolute())
            {
                return Err(Error::InvalidStoredValue(
                    "A saved preparation receipt does not match its request item".into(),
                ));
            }
            Ok(Some(preparation))
        })
        .collect()
}

fn read_request(path: &Path) -> Result<(Vec<RaPreparationBatchRequest>, String)> {
    let bytes = read_batch_file(path, MAX_REQUEST_BYTES, "batch request")?;
    let working_directory = std::env::current_dir().map_err(|error| file_error(path, error))?;
    let digest = Sha256::new()
        .chain_update(working_directory.as_os_str().as_encoded_bytes())
        .chain_update([0])
        .chain_update(&bytes);
    let invalid = |error| Error::InvalidStoredValue(format!("Invalid batch request JSON. {error}"));
    // Require named fields. The struct decoder also accepts positional arrays.
    let request: Vec<Value> = serde_json::from_slice(&bytes).map_err(invalid)?;
    if !request.iter().all(Value::is_object) {
        return Err(Error::InvalidStoredValue(
            "Each batch item must be a JSON object".into(),
        ));
    }
    // Decode the original bytes to retain strict duplicate and unknown field checks.
    let requests = serde_json::from_slice(&bytes).map_err(invalid)?;
    Ok((requests, hex::encode(digest.finalize())))
}

fn read_batch_file(path: &Path, max_bytes: usize, description: &str) -> Result<Vec<u8>> {
    let file = open_no_follow(path).map_err(|error| file_error(path, error))?;
    if !file
        .metadata()
        .map_err(|error| file_error(path, error))?
        .is_file()
    {
        return Err(file_error(
            path,
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Choose a regular {description} file"),
            ),
        ));
    }
    let mut bytes = Vec::new();
    file.take((max_bytes + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|error| file_error(path, error))?;
    if bytes.len() > max_bytes {
        return Err(Error::InvalidStoredValue(format!(
            "The {description} exceeds {} KiB",
            max_bytes / 1024
        )));
    }
    Ok(bytes)
}

use super::{
    ArchiveReadLimitOverrides, NES_SYSTEM_ID, RaPreparation, RaPreparedVerification,
    RaPreparedVerificationState, preparation::valid_ips_source_sha256,
    receipt::verify_batch_receipt,
};
use crate::{
    Error, ErrorCode, Library, Result,
    backup::{file_error, resolve_destination_path},
    paths::open_no_follow,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    io::{self, Read as _},
    num::NonZeroU32,
    path::{Path, PathBuf},
};

const MAX_BATCH_ITEMS: usize = 32;
const MAX_REQUEST_BYTES: usize = 64 * 1024;
const MAX_REPORT_BYTES: usize = 4 * 1024 * 1024;

mod checkpoint;
use checkpoint::BatchCheckpoint;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RaPreparationBatchRequest {
    pub copy_id: String,
    pub system_id: NonZeroU32,
    pub page_game_id: NonZeroU32,
    pub output: PathBuf,
    pub bps_patch: Option<PathBuf>,
    pub ips_patch: Option<RaBatchIpsPatch>,
    #[cfg(feature = "ra-web-api")]
    pub catalog_patch: Option<RaBatchCatalogPatch>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RaBatchIpsPatch {
    pub path: PathBuf,
    pub source_sha256: String,
}

pub enum RaPreparationBatchResume {
    Report(PathBuf),
    Checkpoint(PathBuf),
}

impl RaPreparationBatchResume {
    fn read(
        self,
        requests: &[RaPreparationBatchRequest],
        request_sha256: &str,
    ) -> Result<Vec<Option<Value>>> {
        match self {
            Self::Report(report) => read_prior_report(&report, requests, request_sha256),
            Self::Checkpoint(path) => checkpoint::read_checkpoint(&path, requests, request_sha256),
        }
    }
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
        #[serde(skip_serializing_if = "Option::is_none")]
        prior_preparation: Option<Box<Value>>,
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
            RaPreparationBatchOutcome::Reviewed { preparation, .. } => {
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPreparationBatchVerification {
    pub request_sha256: String,
    pub items: Vec<RaPreparationBatchItemVerification>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPreparationBatchItemVerification {
    pub copy_id: String,
    pub output: PathBuf,
    #[serde(flatten)]
    pub outcome: RaPreparationBatchVerificationOutcome,
}

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RaPreparationBatchVerificationOutcome {
    ReceiptChecked {
        verification: Box<RaPreparedVerification>,
    },
    NoReceipt,
    NotRecorded,
    Failed {
        code: ErrorCode,
        message: String,
    },
}

/// Verify only saved batch output receipts. This operation uses no workspace or network.
pub async fn verify_ra_preparation_batch(
    request: &Path,
    report: &Path,
    overrides: ArchiveReadLimitOverrides,
) -> Result<RaPreparationBatchVerification> {
    verify_ra_preparation_batch_from(
        request,
        RaPreparationBatchResume::Report(report.to_owned()),
        overrides,
    )
    .await
}

/// Verify saved receipts without opening a workspace or changing the report, checkpoint, or outputs.
pub async fn verify_ra_preparation_batch_from(
    request: &Path,
    previous: RaPreparationBatchResume,
    overrides: ArchiveReadLimitOverrides,
) -> Result<RaPreparationBatchVerification> {
    use RaPreparationBatchVerificationOutcome as Outcome;

    let request = request.to_owned();
    tokio::task::spawn_blocking(move || {
        let (requests, request_sha256) = read_request(&request)?;
        validate_requests(&requests)?;
        let mut prior = previous.read(&requests, &request_sha256)?.into_iter();
        let items = requests
            .into_iter()
            .map(|request| RaPreparationBatchItemVerification {
                outcome: match prior.next() {
                    Some(Some(receipt)) => {
                        match check_prior_output(&receipt, &request.output, overrides) {
                            Ok((_, verification)) => Outcome::ReceiptChecked {
                                verification: Box::new(verification),
                            },
                            Err(error) => Outcome::Failed {
                                code: error.code(),
                                message: error.to_string(),
                            },
                        }
                    }
                    Some(None) => Outcome::NoReceipt,
                    None => Outcome::NotRecorded,
                },
                copy_id: request.copy_id,
                output: request.output,
            })
            .collect();
        Ok(RaPreparationBatchVerification {
            request_sha256,
            items,
        })
    })
    .await?
}

impl Library {
    /// Read a bounded local request before starting any preparation work.
    pub async fn prepare_ra_batch_from_file(&self, path: &Path) -> Result<RaPreparationBatch> {
        self.prepare_ra_batch_from_files(path, None, None).await
    }

    /// Retry a saved report for the same request, rechecking its prior outputs.
    pub async fn retry_ra_batch_from_files(
        &self,
        path: &Path,
        report: &Path,
    ) -> Result<RaPreparationBatch> {
        self.prepare_ra_batch_from_files(
            path,
            Some(RaPreparationBatchResume::Report(report.to_owned())),
            None,
        )
        .await
    }

    /// Prepare a request, optionally resuming prior receipts and saving new results as they finish.
    pub async fn prepare_ra_batch_from_files(
        &self,
        path: &Path,
        previous: Option<RaPreparationBatchResume>,
        checkpoint: Option<&Path>,
    ) -> Result<RaPreparationBatch> {
        let path = path.to_owned();
        let checkpoint = checkpoint.map(Path::to_owned);
        let (requests, request_sha256, prior, checkpoint) =
            tokio::task::spawn_blocking(move || {
                let (requests, request_sha256) = read_request(&path)?;
                validate_requests(&requests)?;
                let prior = previous
                    .map(|previous| previous.read(&requests, &request_sha256))
                    .transpose()?
                    .unwrap_or_default();
                let checkpoint = checkpoint
                    .map(|path| BatchCheckpoint::create(&path, &request_sha256, &requests))
                    .transpose()?;
                Ok::<_, Error>((requests, request_sha256, prior, checkpoint))
            })
            .await??;
        let mut batch = self
            .prepare_ra_batch_items(requests, prior, checkpoint)
            .await?;
        batch.request_sha256 = Some(request_sha256);
        Ok(batch)
    }

    /// Prepare selected cartridges in order using the single-copy publication engine.
    pub async fn prepare_ra_batch(
        &self,
        requests: Vec<RaPreparationBatchRequest>,
    ) -> Result<RaPreparationBatch> {
        validate_requests(&requests)?;
        self.prepare_ra_batch_items(requests, Vec::new(), None)
            .await
    }

    async fn prepare_ra_batch_items(
        &self,
        requests: Vec<RaPreparationBatchRequest>,
        prior: Vec<Option<Value>>,
        mut checkpoint: Option<BatchCheckpoint>,
    ) -> Result<RaPreparationBatch> {
        let mut items = Vec::with_capacity(requests.len());
        let mut prior = prior.into_iter();
        for request in requests {
            let outcome = match prior.next().flatten() {
                Some(receipt) => self.retry_batch_item(&request, receipt).await,
                None => {
                    self.prepare_batch_outcome(&request, &request.output, None)
                        .await
                }
            };
            let item = RaPreparationBatchItem {
                copy_id: request.copy_id,
                output: request.output,
                outcome,
            };
            if let Some(checkpoint) = &mut checkpoint {
                checkpoint.record(&item).await?;
            }
            items.push(item);
        }
        Ok(RaPreparationBatch {
            request_sha256: None,
            items,
        })
    }

    async fn retry_batch_item(
        &self,
        request: &RaPreparationBatchRequest,
        preparation: Value,
    ) -> RaPreparationBatchOutcome {
        let output = request.output.clone();
        let checked = tokio::task::spawn_blocking(move || {
            let result =
                check_prior_output(&preparation, &output, ArchiveReadLimitOverrides::default());
            (preparation, result)
        })
        .await;
        match checked {
            Ok((preparation, Ok((destination, verification))))
                if matches!(
                    verification.state,
                    RaPreparedVerificationState::OutputMissing
                ) =>
            {
                self.prepare_batch_outcome(request, &destination, Some(Box::new(preparation)))
                    .await
            }
            Ok((preparation, Ok((_, verification)))) => RaPreparationBatchOutcome::PriorOutput {
                preparation: Box::new(preparation),
                verification: Box::new(verification),
            },
            Ok((preparation, Err(error))) => failed(error, Some(Box::new(preparation))),
            Err(error) => failed(error.into(), None),
        }
    }

    async fn prepare_batch_outcome(
        &self,
        request: &RaPreparationBatchRequest,
        output: &Path,
        prior_preparation: Option<Box<Value>>,
    ) -> RaPreparationBatchOutcome {
        match self.prepare_batch_item(request, output).await {
            Ok(preparation) => {
                let prior_preparation = if matches!(preparation, RaPreparation::Prepared { .. }) {
                    None
                } else {
                    prior_preparation
                };
                RaPreparationBatchOutcome::Reviewed {
                    preparation: Box::new(preparation),
                    prior_preparation,
                }
            }
            Err(error) => failed(error, prior_preparation),
        }
    }

    async fn prepare_batch_item(
        &self,
        request: &RaPreparationBatchRequest,
        output: &Path,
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
                    output,
                    target,
                )
                .await
            }
            RaPreparationBatchRequest {
                bps_patch: Some(patch),
                ..
            } => {
                self.prepare_ra_copy_with_bps(&request.copy_id, system, page, output, patch)
                    .await
            }
            RaPreparationBatchRequest {
                ips_patch: Some(patch),
                ..
            } => {
                self.prepare_ra_copy_with_ips(
                    &request.copy_id,
                    system,
                    page,
                    output,
                    &patch.path,
                    &patch.source_sha256,
                )
                .await
            }
            _ => {
                self.prepare_ra_copy(&request.copy_id, system, page, output)
                    .await
            }
        }
    }
}

fn validate_requests(requests: &[RaPreparationBatchRequest]) -> Result<()> {
    if requests.is_empty() || requests.len() > MAX_BATCH_ITEMS {
        return Err(Error::InvalidStoredValue(format!(
            "A preparation batch must contain between 1 and {MAX_BATCH_ITEMS} items"
        )));
    }
    if let Some(request) = requests.iter().find(|item| item.output.to_str().is_none()) {
        return Err(Error::UnsupportedPath(request.output.clone()));
    }
    if let Some(index) = requests.iter().position(|item| {
        let selected =
            usize::from(item.bps_patch.is_some()) + usize::from(item.ips_patch.is_some());
        #[cfg(feature = "ra-web-api")]
        let selected = selected + usize::from(item.catalog_patch.is_some());
        selected > 1
    }) {
        return Err(Error::InvalidStoredValue(format!(
            "Choose at most one patch for batch item {}",
            index + 1
        )));
    }
    Ok(())
}

fn failed(error: Error, prior_preparation: Option<Box<Value>>) -> RaPreparationBatchOutcome {
    RaPreparationBatchOutcome::Failed {
        code: error.code(),
        message: error.to_string(),
        prior_preparation,
    }
}

fn check_prior_output(
    preparation: &Value,
    output: &Path,
    overrides: ArchiveReadLimitOverrides,
) -> Result<(PathBuf, RaPreparedVerification)> {
    let destination = resolve_destination_path(output)?;
    if preparation["copy"]["output"].as_str().map(Path::new) != Some(destination.as_path()) {
        return Err(Error::InvalidStoredValue(
            "The prepared output no longer resolves to the path in its batch receipt".into(),
        ));
    }
    let verification = verify_batch_receipt(preparation, &destination, overrides)?;
    Ok((destination, verification))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PriorReport {
    request_sha256: String,
    items: Vec<PriorItem>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PriorItem {
    copy_id: String,
    output: PathBuf,
    state: PriorOutcome,
    preparation: Option<Value>,
    prior_preparation: Option<Value>,
    verification: Option<Value>,
    code: Option<String>,
    message: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum PriorOutcome {
    Reviewed,
    PriorOutput,
    Failed,
}

impl PriorItem {
    fn receipt(self) -> Result<Option<Value>> {
        let Self {
            state,
            preparation,
            prior_preparation,
            verification,
            code,
            message,
            ..
        } = self;
        match (
            state,
            preparation,
            prior_preparation,
            verification,
            code,
            message,
        ) {
            (PriorOutcome::Reviewed, Some(preparation), prior, None, None, None) => {
                report_receipt(preparation, prior)
            }
            (
                PriorOutcome::PriorOutput,
                Some(preparation),
                None,
                Some(verification),
                None,
                None,
            ) if verification.is_object() => Ok(Some(preparation)),
            (PriorOutcome::Failed, None, prior, None, Some(code), Some(message))
                if !code.is_empty() && !message.is_empty() =>
            {
                Ok(prior)
            }
            _ => Err(Error::InvalidStoredValue(
                "A saved batch item contains fields that disagree with its outcome".into(),
            )),
        }
    }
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
        .map(|(item, request)| validate_prior_item(item, request))
        .collect()
}

fn validate_prior_item(
    item: PriorItem,
    request: &RaPreparationBatchRequest,
) -> Result<Option<Value>> {
    if item.copy_id != request.copy_id || item.output != request.output {
        return Err(Error::InvalidStoredValue(
            "A saved batch result does not match its request item".into(),
        ));
    }
    let Some(preparation) = item.receipt()? else {
        return Ok(None);
    };
    let copy = &preparation["copy"];
    let patch = &copy["patch"];
    let ips_evidence_matches = match &request.ips_patch {
        Some(requested) => {
            request.system_id.get() == NES_SYSTEM_ID
                && patch["format"] == "ips"
                && valid_ips_source_sha256(&requested.source_sha256)
                && patch["inputSha256"]
                    .as_str()
                    .is_some_and(|digest| digest.eq_ignore_ascii_case(&requested.source_sha256))
        }
        None => patch["format"] != "ips",
    };
    if preparation["state"] != "prepared"
        || !ips_evidence_matches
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
}

fn report_receipt(preparation: Value, prior_preparation: Option<Value>) -> Result<Option<Value>> {
    match preparation["state"].as_str() {
        Some("prepared") if prior_preparation.is_none() => Ok(Some(preparation)),
        Some(
            "copy_rejected"
            | "patch_rejected"
            | "patch_not_listed"
            | "patch_selection_required"
            | "patch_listings_unverified"
            | "patch_reference_changed"
            | "patch_download_failed"
            | "patch_target_mismatch"
            | "listing_unverified"
            | "invalid_output_extension"
            | "invalid_output_extensions"
            | "output_exists",
        ) if preparation.get("copy").is_none() => Ok(prior_preparation),
        _ => Err(Error::InvalidStoredValue(
            "Invalid preparation state in the saved batch report".into(),
        )),
    }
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
    if request.iter().any(|item| {
        item.get("ipsPatch")
            .is_some_and(|patch| !patch.is_null() && !patch.is_object())
    }) {
        return Err(Error::InvalidStoredValue(
            "A batch IPS patch must use named path and sourceSha256 fields".into(),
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

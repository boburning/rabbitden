use super::RaPreparation;
use crate::{Error, ErrorCode, Library, Result, backup::file_error, paths::open_no_follow};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Read as _},
    num::NonZeroU32,
    path::{Path, PathBuf},
};

const MAX_BATCH_ITEMS: usize = 32;
const MAX_REQUEST_BYTES: usize = 64 * 1024;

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
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RaPreparationBatchOutcome {
    Reviewed { preparation: Box<RaPreparation> },
    Failed { code: ErrorCode, message: String },
}

impl RaPreparationBatchItem {
    pub fn completed(&self) -> bool {
        matches!(&self.outcome, RaPreparationBatchOutcome::Reviewed { preparation }
            if matches!(preparation.as_ref(), RaPreparation::Prepared { copy }
                if copy.directory_sync_error.is_none()))
    }
}

impl Library {
    /// Read a bounded local request before starting any preparation work.
    pub async fn prepare_ra_batch_from_file(&self, path: &Path) -> Result<RaPreparationBatch> {
        let path = path.to_owned();
        let requests = tokio::task::spawn_blocking(move || read_request(&path)).await??;
        self.prepare_ra_batch(requests).await
    }

    /// Prepare selected cartridges in order using the single-copy publication engine.
    pub async fn prepare_ra_batch(
        &self,
        requests: Vec<RaPreparationBatchRequest>,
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
        for request in requests {
            let system = request.system_id.get();
            let page = request.page_game_id.get();
            let result = match &request {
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
            };
            items.push(RaPreparationBatchItem {
                copy_id: request.copy_id,
                output: request.output,
                outcome: match result {
                    Ok(preparation) => RaPreparationBatchOutcome::Reviewed {
                        preparation: Box::new(preparation),
                    },
                    Err(error) => RaPreparationBatchOutcome::Failed {
                        code: error.code(),
                        message: error.to_string(),
                    },
                },
            });
        }
        Ok(RaPreparationBatch { items })
    }
}

fn read_request(path: &Path) -> Result<Vec<RaPreparationBatchRequest>> {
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
                "Choose a regular batch request file",
            ),
        ));
    }
    let mut bytes = Vec::new();
    file.take((MAX_REQUEST_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|error| file_error(path, error))?;
    if bytes.len() > MAX_REQUEST_BYTES {
        return Err(Error::InvalidStoredValue(
            "The batch request exceeds 64 KiB".into(),
        ));
    }
    let invalid = |error| Error::InvalidStoredValue(format!("Invalid batch request JSON. {error}"));
    // Require named fields. The struct decoder also accepts positional arrays.
    let request: Vec<serde_json::Value> = serde_json::from_slice(&bytes).map_err(invalid)?;
    if !request.iter().all(serde_json::Value::is_object) {
        return Err(Error::InvalidStoredValue(
            "Each batch item must be a JSON object".into(),
        ));
    }
    // Decode the original bytes to retain strict duplicate and unknown field checks.
    serde_json::from_slice(&bytes).map_err(invalid)
}

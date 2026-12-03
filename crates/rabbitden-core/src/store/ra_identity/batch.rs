use super::RaPreparation;
use crate::{Error, ErrorCode, Library, Result};
use serde::{Deserialize, Serialize};
use std::{num::NonZeroU32, path::PathBuf};

const MAX_BATCH_ITEMS: usize = 32;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RaPreparationBatchRequest {
    pub copy_id: String,
    pub system_id: NonZeroU32,
    pub page_game_id: NonZeroU32,
    pub output: PathBuf,
    pub bps_patch: Option<PathBuf>,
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
        let mut items = Vec::with_capacity(requests.len());
        for request in requests {
            let system = request.system_id.get();
            let page = request.page_game_id.get();
            let result = match &request.bps_patch {
                Some(patch) => {
                    self.prepare_ra_copy_with_bps(
                        &request.copy_id,
                        system,
                        page,
                        &request.output,
                        patch,
                    )
                    .await
                }
                None => {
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

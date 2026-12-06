use super::{
    Library, ListingSelection, PatchInput, PreparationSource, RaPreparation, RaPreparedPatch,
    Result,
};
use crate::{
    Error,
    backup::{file_error, resolve_destination_path},
    paths::open_no_follow,
    store::ra_identity::batch::RaPreparationBatchRequest,
};
use serde::Deserialize;
use serde_json::Value;
use std::path::{Path, PathBuf};

#[cfg(feature = "ra-web-api")]
use {
    super::{
        CartridgeSystem, CatalogPreparation, RaHashStatus, invalid_requested_output, rejected,
    },
    crate::store::ra_identity::batch::RaBatchCatalogPatch,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RecoveryReceipt {
    source_sha256: String,
    output: PathBuf,
    output_sha256: String,
    output_bytes: usize,
    ra_hash: String,
    patch: Option<Value>,
}

pub(in crate::store::ra_identity) struct BatchRecovery {
    receipt: RecoveryReceipt,
    parent: same_file::Handle,
}

impl BatchRecovery {
    pub(in crate::store::ra_identity) fn from_receipt(
        receipt: &Value,
        destination: &Path,
    ) -> Result<Self> {
        let receipt = RecoveryReceipt::deserialize(&receipt["copy"]).map_err(|error| {
            Error::InvalidStoredValue(format!("Invalid preparation recovery evidence. {error}"))
        })?;
        if receipt.output != destination {
            return Err(Error::RootBindingChanged);
        }
        let parent = destination_parent(destination)?;
        Ok(Self { receipt, parent })
    }

    pub(super) fn source_sha256(&self) -> &str {
        &self.receipt.source_sha256
    }

    pub(super) fn ra_hash(&self) -> &str {
        &self.receipt.ra_hash
    }

    pub(super) fn matches_output(&self, output: &Path, sha256: &str, bytes: usize) -> bool {
        self.receipt.output == output
            && self.receipt.output_sha256 == sha256
            && self.receipt.output_bytes == bytes
    }

    pub(super) fn recheck_destination(&self) -> Result<()> {
        let output = &self.receipt.output;
        if resolve_destination_path(output)? != *output
            || destination_parent(output)? != self.parent
        {
            return Err(Error::RootBindingChanged);
        }
        Ok(())
    }

    pub(super) fn check_patch(&self, patch: Option<&RaPreparedPatch>) -> Result<bool> {
        let mut actual = patch
            .map(serde_json::to_value)
            .transpose()
            .map_err(|error| Error::InvalidStoredValue(error.to_string()))?;
        let mut recorded = self.receipt.patch.clone();
        // An unchanged catalog capture can be observed again at a different time.
        for patch in [&mut actual, &mut recorded].into_iter().flatten() {
            if let Some(source) = patch
                .pointer_mut("/catalog/source")
                .and_then(Value::as_object_mut)
            {
                source.remove("capturedAt");
            }
        }
        Ok(actual == recorded)
    }
}

fn destination_parent(output: &Path) -> Result<same_file::Handle> {
    let parent = output
        .parent()
        .ok_or_else(|| Error::UnsupportedPath(output.to_owned()))?;
    let file = open_no_follow(parent).map_err(|error| file_error(parent, error))?;
    if !file
        .metadata()
        .map_err(|error| file_error(parent, error))?
        .is_dir()
    {
        return Err(Error::RootBindingChanged);
    }
    same_file::Handle::from_file(file).map_err(|error| file_error(parent, error))
}

impl Library {
    pub(in crate::store::ra_identity) async fn prepare_batch_item(
        &self,
        request: &RaPreparationBatchRequest,
        output: &Path,
        recovery: Option<BatchRecovery>,
    ) -> Result<RaPreparation> {
        let system = request.system_id.get();
        let page = request.page_game_id.get();
        #[cfg(feature = "ra-web-api")]
        if let Some(patch) = &request.catalog_patch {
            let target = match patch {
                RaBatchCatalogPatch::Unique => None,
                RaBatchCatalogPatch::TargetRaHash(hash) => Some(hash.as_str()),
            };
            if let Some(recovery) = recovery {
                if target.is_some_and(|target| !target.eq_ignore_ascii_case(recovery.ra_hash())) {
                    return Err(Error::InvalidStoredValue(
                        "The catalog target differs from the saved preparation receipt".into(),
                    ));
                }
                let Some(cartridge) = CartridgeSystem::for_system(system) else {
                    return Ok(rejected(RaHashStatus::UnsupportedSystem));
                };
                if let Some(refusal) = invalid_requested_output(output, cartridge) {
                    return Ok(refusal);
                }
                let Some(reference) = self
                    .preparation_patch_reference(system, page, recovery.ra_hash())
                    .await?
                else {
                    return Ok(RaPreparation::PatchNotListed);
                };
                let recorded_url = recovery
                    .receipt
                    .patch
                    .as_ref()
                    .and_then(|patch| patch["catalog"]["downloadUrl"].as_str());
                if recorded_url != Some(reference.download_url.as_str()) {
                    return Ok(RaPreparation::PatchReferenceChanged);
                }
                return self
                    .prepare_resolved_catalog_patch(
                        CatalogPreparation {
                            copy_id: &request.copy_id,
                            source_sha256: None,
                            cartridge,
                            listing: ListingSelection::current(system, page),
                            recovery: Some(recovery),
                        },
                        reference,
                        output,
                        |url| self.fetch_patch_archive(url),
                    )
                    .await;
            }
            return self
                .prepare_ra_copy_with_catalog_patch(&request.copy_id, system, page, output, target)
                .await;
        }
        let patch = match (&request.bps_patch, &request.ips_patch) {
            (Some(path), _) => Some(PatchInput::LocalBps(path.clone())),
            (_, Some(patch)) => Some(PatchInput::LocalIps {
                path: patch.path.clone(),
                source_sha256: patch.source_sha256.to_ascii_lowercase(),
            }),
            _ => None,
        };
        let source = match recovery {
            Some(recovery) => PreparationSource::Recovery(Box::new(recovery)),
            None => PreparationSource::Current,
        };
        self.start_cartridge_preparation(
            &request.copy_id,
            ListingSelection::current(system, page),
            output,
            patch,
            source,
        )
        .await
    }
}

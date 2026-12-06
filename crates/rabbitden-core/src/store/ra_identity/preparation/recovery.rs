use super::{
    Library, ListingSelection, NES_SYSTEM_ID, PatchInput, PreparationSource, ProbeSource,
    RaPreparation, RaPreparedCopyOpenRequest, RaPreparedPatch, Result, valid_ips_source_sha256,
};
use crate::{
    Error,
    backup::{file_error, resolve_destination_path},
    inventory,
    paths::open_no_follow,
    store::copy_relink::{FileLocation, location_is_occupied},
    store::ra_identity::{batch::RaPreparationBatchRequest, receipt::known_prepared_receipt},
};
use serde::Deserialize;
use serde_json::Value;
use sqlx::SqliteConnection;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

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

pub(in crate::store::ra_identity) struct PreparationRecovery {
    receipt: RecoveryReceipt,
    parent: same_file::Handle,
    workspace_fingerprint: Option<String>,
}

impl PreparationRecovery {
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
        Ok(Self {
            receipt,
            parent,
            workspace_fingerprint: None,
        })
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
        self.recheck_resolved_destination(&resolve_destination_path(&self.receipt.output)?)
    }

    pub(super) fn recheck_resolved_destination(&self, resolved: &Path) -> Result<()> {
        if resolved != self.receipt.output || destination_parent(resolved)? != self.parent {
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

    pub(super) async fn check_workspace(
        &self,
        connection: &mut SqliteConnection,
        copy_id: &str,
        source: &ProbeSource,
    ) -> Result<()> {
        let Some(fingerprint) = &self.workspace_fingerprint else {
            return Ok(());
        };
        let output = &self.receipt.output;
        if !known_prepared_receipt(connection, copy_id, output, fingerprint).await? {
            return Err(Error::InvalidStoredValue(
                "Choose a preparation receipt recorded in this workspace".into(),
            ));
        }
        let existing =
            inventory::entry_at_path(connection, &source.root_id, self.relative_output(source)?)
                .await?;
        if existing.as_ref().is_some_and(|entry| {
            entry.id == copy_id
                || entry.sha256 != self.receipt.output_sha256
                || entry.size_bytes != self.receipt.output_bytes as u64
        }) {
            return Err(recorded_location_conflict());
        }
        let output = output.clone();
        let root = PathBuf::from(&source.locator);
        let location =
            tokio::task::spawn_blocking(move || FileLocation::capture_destination(&output, &root))
                .await??;
        let current_id = existing.as_ref().map_or("", |entry| entry.id.as_str());
        if location_is_occupied(connection, &Arc::new(location), current_id).await? {
            return Err(recorded_location_conflict());
        }
        Ok(())
    }

    pub(super) fn is_workspace_rebuild(&self) -> bool {
        self.workspace_fingerprint.is_some()
    }

    pub(super) fn require_workspace_folder(&self, source: &ProbeSource) -> Result<()> {
        if self.is_workspace_rebuild() {
            self.relative_output(source)?;
        }
        Ok(())
    }

    fn relative_output(&self, source: &ProbeSource) -> Result<&str> {
        self.receipt
            .output
            .strip_prefix(&source.locator)
            .ok()
            .and_then(Path::to_str)
            .ok_or(Error::RootBindingChanged)
    }
}

fn recorded_location_conflict() -> Error {
    Error::InvalidStoredValue(
        "Library tracks a different copy or version at the recorded location".into(),
    )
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
    pub(in crate::store::ra_identity) async fn prepare_recorded_nes_ips(
        &self,
        request: RaPreparedCopyOpenRequest,
        patch_path: &Path,
        receipt: Value,
        fingerprint: String,
    ) -> Result<RaPreparation> {
        let output = request.output.clone();
        let mut recovery = tokio::task::spawn_blocking(move || {
            PreparationRecovery::from_receipt(&receipt, &output)
        })
        .await??;
        let source_sha256 = recovery
            .receipt
            .patch
            .as_ref()
            .filter(|patch| patch["format"] == "ips")
            .and_then(|patch| patch["inputSha256"].as_str())
            .filter(|sha256| valid_ips_source_sha256(sha256))
            .ok_or_else(|| {
                Error::InvalidStoredValue(
                    "Choose a receipt for a reviewed local NES IPS patch".into(),
                )
            })?
            .to_owned();
        recovery.workspace_fingerprint = Some(fingerprint);
        self.start_cartridge_preparation(
            &request.source_copy_id,
            ListingSelection {
                system_id: NES_SYSTEM_ID,
                page_game_id: request.page_game_id,
                capture_sha256: Some(request.listing_capture_sha256),
                retain_receipt: false,
            },
            &request.output,
            Some(PatchInput::LocalIps {
                path: patch_path.to_owned(),
                source_sha256,
            }),
            PreparationSource::Recovery(Box::new(recovery)),
        )
        .await
    }

    pub(in crate::store::ra_identity) async fn prepare_batch_item(
        &self,
        request: &RaPreparationBatchRequest,
        output: &Path,
        recovery: Option<PreparationRecovery>,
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

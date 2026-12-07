use super::{
    Library, ListingSelection, PatchInput, PreparationSource, ProbeSource, RaPreparation,
    RaPreparedCopyOpenRequest, RaPreparedPatch, Result,
};
use crate::{
    Error,
    backup::{file_error, resolve_destination_path},
    inventory,
    paths::open_no_follow,
    store::copy_relink::{FileLocation, location_is_occupied},
    store::ra_identity::{batch::RaPreparationBatchRequest, receipt::RecordedPlacement},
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
        CartridgeSystem, CatalogPatchReference, CatalogPreparation, RaHashStatus,
        invalid_requested_output, rejected,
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
    placement: Option<RecordedPlacement>,
}

impl PreparationRecovery {
    pub(in crate::store::ra_identity) fn from_receipt(
        receipt: &Value,
        destination: &Path,
        placement: Option<RecordedPlacement>,
    ) -> Result<Self> {
        let receipt = RecoveryReceipt::deserialize(&receipt["copy"]).map_err(|error| {
            Error::InvalidStoredValue(format!("Invalid preparation recovery evidence. {error}"))
        })?;
        if receipt.output
            != placement
                .as_ref()
                .map_or(destination, RecordedPlacement::original)
            || placement
                .as_ref()
                .is_some_and(|placement| placement.destination() != destination)
        {
            return Err(Error::RootBindingChanged);
        }
        let parent = destination_parent(destination)?;
        Ok(Self {
            receipt,
            parent,
            placement,
        })
    }

    fn destination(&self) -> &Path {
        self.placement.as_ref().map_or(
            self.receipt.output.as_path(),
            RecordedPlacement::destination,
        )
    }

    pub(super) fn source_sha256(&self) -> &str {
        &self.receipt.source_sha256
    }

    pub(super) fn ra_hash(&self) -> &str {
        &self.receipt.ra_hash
    }

    pub(super) fn matches_output(&self, output: &Path, sha256: &str, bytes: usize) -> bool {
        self.destination() == output
            && self.receipt.output_sha256 == sha256
            && self.receipt.output_bytes == bytes
    }

    pub(super) fn recheck_destination(&self) -> Result<()> {
        self.recheck_resolved_destination(&resolve_destination_path(self.destination())?)
    }

    pub(super) fn recheck_resolved_destination(&self, resolved: &Path) -> Result<()> {
        if resolved != self.destination() || destination_parent(resolved)? != self.parent {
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
        for patch in [&mut actual, &mut recorded].into_iter().flatten() {
            if let Some(source) = patch.pointer_mut("/catalog/source") {
                omit_capture_metadata(source, self.is_workspace_rebuild());
            }
        }
        Ok(actual == recorded)
    }

    #[cfg(feature = "ra-web-api")]
    pub(super) fn catalog_route_matches(&self, current: &CatalogPatchReference) -> Result<bool> {
        let Some(catalog) = self
            .receipt
            .patch
            .as_ref()
            .and_then(|patch| patch.get("catalog"))
        else {
            return Ok(false);
        };
        if catalog["targetRaHash"].as_str() != Some(current.target_ra_hash.as_str())
            || catalog["downloadUrl"].as_str() != Some(current.download_url.as_str())
        {
            return Ok(false);
        }

        let mut recorded = catalog["source"].clone();
        let mut current = serde_json::to_value(&current.source)
            .map_err(|error| Error::InvalidStoredValue(error.to_string()))?;
        let allow_recapture = self.is_workspace_rebuild();
        omit_capture_metadata(&mut recorded, allow_recapture);
        omit_capture_metadata(&mut current, allow_recapture);
        Ok(current == recorded)
    }

    pub(super) async fn check_workspace(
        &self,
        connection: &mut SqliteConnection,
        copy_id: &str,
        source: &ProbeSource,
    ) -> Result<()> {
        let Some(placement) = &self.placement else {
            return Ok(());
        };
        placement.require_current(connection, copy_id).await?;
        let output = self.destination();
        let existing =
            inventory::entry_at_path(connection, &source.root_id, self.relative_output(source)?)
                .await?;
        if placement
            .output_copy_id()
            .is_some_and(|id| existing.as_ref().is_none_or(|entry| entry.id != id))
        {
            return Err(recorded_location_conflict());
        }
        if existing.as_ref().is_some_and(|entry| {
            entry.id == copy_id
                || entry.sha256 != self.receipt.output_sha256
                || entry.size_bytes != self.receipt.output_bytes as u64
        }) {
            return Err(recorded_location_conflict());
        }
        let output = output.to_owned();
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
        self.placement.is_some()
    }

    pub(super) fn require_workspace_folder(&self, source: &ProbeSource) -> Result<()> {
        if self.is_workspace_rebuild() {
            self.relative_output(source)?;
        }
        Ok(())
    }

    fn relative_output(&self, source: &ProbeSource) -> Result<&str> {
        self.destination()
            .strip_prefix(&source.locator)
            .ok()
            .and_then(Path::to_str)
            .ok_or(Error::RootBindingChanged)
    }
}

// A fresh capture can confirm the same game, authority, target and archive URL.
fn omit_capture_metadata(source: &mut Value, allow_recapture: bool) {
    if let Some(source) = source.as_object_mut() {
        source.remove("capturedAt");
        if allow_recapture {
            source.remove("captureSha256");
        }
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

pub(in crate::store::ra_identity) enum RecordedRebuild {
    Local(Option<PatchInput>),
    CatalogBps,
}

impl Library {
    pub(in crate::store::ra_identity) async fn prepare_recorded_copy(
        &self,
        request: RaPreparedCopyOpenRequest,
        recipe: RecordedRebuild,
        receipt: Value,
        placement: RecordedPlacement,
    ) -> Result<RaPreparation> {
        let output = request.output.clone();
        let recovery = tokio::task::spawn_blocking(move || {
            PreparationRecovery::from_receipt(&receipt, &output, Some(placement))
        })
        .await??;
        let listing = ListingSelection::current(request.system_id, request.page_game_id);
        match recipe {
            RecordedRebuild::Local(patch) => {
                self.start_cartridge_preparation(
                    &request.source_copy_id,
                    listing,
                    &request.output,
                    patch,
                    PreparationSource::Recovery(Box::new(recovery)),
                )
                .await
            }
            #[cfg(feature = "ra-web-api")]
            RecordedRebuild::CatalogBps => {
                self.prepare_recovered_catalog_patch(
                    &request.source_copy_id,
                    listing,
                    &request.output,
                    recovery,
                )
                .await
            }
            #[cfg(not(feature = "ra-web-api"))]
            RecordedRebuild::CatalogBps => Err(Error::InvalidStoredValue(
                "Catalog patch recovery is unavailable in this build".into(),
            )),
        }
    }

    #[cfg(feature = "ra-web-api")]
    async fn prepare_recovered_catalog_patch(
        &self,
        copy_id: &str,
        listing: ListingSelection,
        output: &Path,
        recovery: PreparationRecovery,
    ) -> Result<RaPreparation> {
        let Some(cartridge) = CartridgeSystem::for_system(listing.system_id) else {
            return Ok(rejected(RaHashStatus::UnsupportedSystem));
        };
        if let Some(refusal) = invalid_requested_output(output, cartridge) {
            return Ok(refusal);
        }
        let Some(reference) = self
            .preparation_patch_reference(
                listing.system_id,
                listing.page_game_id,
                recovery.ra_hash(),
            )
            .await?
        else {
            return Ok(RaPreparation::PatchNotListed);
        };
        self.prepare_resolved_catalog_patch(
            CatalogPreparation {
                copy_id,
                source_sha256: None,
                cartridge,
                listing,
                recovery: Some(recovery),
            },
            reference,
            output,
            |url| self.fetch_patch_archive(url),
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
                return self
                    .prepare_recovered_catalog_patch(
                        &request.copy_id,
                        ListingSelection::current(system, page),
                        output,
                        recovery,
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

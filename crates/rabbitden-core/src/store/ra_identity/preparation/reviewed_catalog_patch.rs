use serde::{Deserialize, Serialize};
use std::path::Path;

use super::{
    CartridgeSystem, CatalogPatchSelection, CatalogPreparation, Library, ListingSelection,
    RaHashStatus, RaListingMatch, RaPreparation, RaSupportedFileSource, Result,
    invalid_requested_output, probe_source, rejected, require_serializable_path, selected_listing,
};

#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaCatalogPatchReview {
    pub copy_id: String,
    pub source_sha256: String,
    pub system_id: u32,
    pub page_game_id: u32,
    pub target_ra_hash: String,
    pub listing_capture_sha256: String,
    pub patch_capture_sha256: String,
    pub download_url: String,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RaCatalogPatchReviewResult {
    CopyRejected {
        reason: RaHashStatus,
    },
    PatchNotListed,
    PatchSelectionRequired,
    ListingUnverified,
    Ready {
        review: Box<RaCatalogPatchReview>,
        listing: RaListingMatch,
        patch_source: RaSupportedFileSource,
        output_extensions: &'static [&'static str],
    },
}

impl Library {
    /// Review one saved route for the exact scanned copy without downloading or writing.
    pub async fn review_catalog_patch(
        &self,
        copy_id: &str,
        source_sha256: &str,
        system_id: u32,
        page_game_id: u32,
    ) -> Result<RaCatalogPatchReviewResult> {
        use RaCatalogPatchReviewResult as Review;

        let Some(cartridge) = CartridgeSystem::for_system(system_id) else {
            return Ok(Review::CopyRejected {
                reason: RaHashStatus::UnsupportedSystem,
            });
        };
        let reference = match self.discover_catalog_patch(system_id, page_game_id).await? {
            CatalogPatchSelection::None => return Ok(Review::PatchNotListed),
            CatalogPatchSelection::Multiple(_) => return Ok(Review::PatchSelectionRequired),
            CatalogPatchSelection::Unverified(_) => return Ok(Review::ListingUnverified),
            CatalogPatchSelection::Single(reference) => reference,
        };
        let mut read = self.pool.begin().await?;
        let Some(source) = probe_source(&mut read, copy_id)
            .await?
            .filter(|source| source.availability == "present")
        else {
            return Ok(Review::CopyRejected {
                reason: RaHashStatus::CopyUnavailable,
            });
        };
        if source.sha256 != source_sha256 {
            return Ok(Review::CopyRejected {
                reason: RaHashStatus::CopyChanged,
            });
        }
        let Some(listing) = selected_listing(
            &mut read,
            system_id,
            page_game_id,
            &reference.target_ra_hash,
        )
        .await?
        else {
            return Ok(Review::ListingUnverified);
        };
        if !super::catalog_patch_reference_is_current(
            &mut read,
            system_id,
            page_game_id,
            &reference.target_ra_hash,
            &reference.source.capture_sha256,
            &reference.download_url,
        )
        .await?
        {
            return Ok(Review::ListingUnverified);
        }
        read.commit().await?;
        Ok(Review::Ready {
            review: Box::new(RaCatalogPatchReview {
                copy_id: copy_id.to_owned(),
                source_sha256: source.sha256,
                system_id,
                page_game_id,
                target_ra_hash: reference.target_ra_hash,
                listing_capture_sha256: listing.capture_sha256.clone(),
                patch_capture_sha256: reference.source.capture_sha256.clone(),
                download_url: reference.download_url,
            }),
            listing,
            patch_source: reference.source,
            output_extensions: cartridge.output_extensions(),
        })
    }

    /// Download the reviewed route, verify the exact source and target, and publish a separate copy.
    pub async fn prepare_reviewed_catalog_patch(
        &self,
        review: RaCatalogPatchReview,
        output: &Path,
    ) -> Result<RaPreparation> {
        let Some(cartridge) = CartridgeSystem::for_system(review.system_id) else {
            return Ok(rejected(RaHashStatus::UnsupportedSystem));
        };
        if let Some(refusal) = invalid_requested_output(output, cartridge) {
            return Ok(refusal);
        }
        require_serializable_path(output)?;
        let Some(reference) = self
            .preparation_patch_reference(
                review.system_id,
                review.page_game_id,
                &review.target_ra_hash,
            )
            .await?
            .filter(|reference| {
                reference.source.capture_sha256 == review.patch_capture_sha256
                    && reference.download_url == review.download_url
            })
        else {
            return Ok(RaPreparation::PatchReferenceChanged);
        };
        self.prepare_resolved_catalog_patch(
            CatalogPreparation {
                copy_id: &review.copy_id,
                source_sha256: Some(&review.source_sha256),
                cartridge,
                listing: ListingSelection {
                    system_id: review.system_id,
                    page_game_id: review.page_game_id,
                    capture_sha256: Some(review.listing_capture_sha256),
                },
            },
            reference,
            output,
            |url| self.fetch_patch_archive(url),
        )
        .await
    }
}

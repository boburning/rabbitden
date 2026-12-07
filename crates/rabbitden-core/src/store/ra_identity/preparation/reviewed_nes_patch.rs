use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;

use super::{
    ArchiveReadLimits, CartridgeSystem, Library, ListingSelection, PatchInput,
    PreparationSourceFormat, PreparedBytes, ProbeSource, RaHashStatus, RaPreparation,
    RaPreparedCopy, RaPreparedCopyOpenRequest, ReceiptRetention, Result, VerifiedImage,
    apply_patch, invalid_requested_output, probe_source, selected_listing, verified_image,
};
use crate::{
    ArchiveReadLimitOverrides, Error, LibraryLocation, schema,
    store::ra_public_set_routes::route_database_path,
};

const NES_FAMICOM_SYSTEM_ID: u32 = 7;

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaNesPatchReview {
    pub copy_id: String,
    pub page_game_id: u32,
    pub listing_title: String,
    pub listing_capture_sha256: String,
    pub source_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ips_source_sha256: Option<String>,
    pub patch_sha256: String,
    pub output_sha256: String,
    pub ra_hash: String,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RaNesPatchResult {
    UnsupportedPlatform,
    Ready {
        review: RaNesPatchReview,
    },
    Saved {
        output: PathBuf,
        directory_sync_error: Option<String>,
        open_request: Option<Box<RaPreparedCopyOpenRequest>>,
        copy: Box<RaPreparedCopy>,
    },
    CopyRejected {
        reason: RaHashStatus,
    },
    PatchRejected {
        reason: String,
    },
    ListingUnverified {
        ra_hash: String,
    },
    ReviewChanged,
    OutputExists,
    DestinationRecorded,
    InvalidOutputExtension,
}

struct CheckedPatch {
    source: ProbeSource,
    image: VerifiedImage,
    review: RaNesPatchReview,
}

impl LibraryLocation {
    /// Verify a local NES patch using read-only access to an existing workspace.
    pub async fn review_saved_nes_patch(
        &self,
        copy_id: &str,
        source_sha256: &str,
        page_game_id: u32,
        patch: &Path,
        ips_source_sha256: Option<&str>,
        read_limits: ArchiveReadLimitOverrides,
    ) -> Result<RaNesPatchResult> {
        let database = route_database_path(self)?;
        let pool = schema::open_read_only(&database).await?;
        let mut read = pool.begin().await?;
        if !schema::inspect_workspace(&mut read, &database).await? {
            return Err(Error::InvalidWorkspaceSchema(
                "Open this workspace in RAbbitDen to update it before reviewing a patch.",
            ));
        }
        read.commit().await?;
        review_nes_patch(
            &pool,
            read_limits,
            copy_id,
            source_sha256,
            page_game_id,
            patch,
            ips_source_sha256,
        )
        .await
    }

    /// Publish and record an exact reviewed patch inside the source's registered Library folder.
    pub async fn save_nes_patch_in_history(
        &self,
        review: RaNesPatchReview,
        patch: &Path,
        output: &Path,
        read_limits: ArchiveReadLimitOverrides,
    ) -> Result<RaNesPatchResult> {
        let database = route_database_path(self)?;
        schema::require_database_file(&database)?;
        Library::open(database)
            .await?
            .with_ra_read_limit_overrides(read_limits)
            .save_reviewed_nes_patch_with_retention(
                review,
                patch,
                output,
                ReceiptRetention::RequireInsideSourceRoot,
            )
            .await
    }
}

impl Library {
    /// Verify a local patch and its prospective output without publishing a copy.
    pub async fn review_nes_patch(
        &self,
        copy_id: &str,
        source_sha256: &str,
        page_game_id: u32,
        patch: &Path,
        ips_source_sha256: Option<&str>,
    ) -> Result<RaNesPatchResult> {
        review_nes_patch(
            &self.pool,
            self.ra_read_limits,
            copy_id,
            source_sha256,
            page_game_id,
            patch,
            ips_source_sha256,
        )
        .await
    }

    /// Repeat the same checks and publish only the bytes and listing the player reviewed.
    pub async fn save_reviewed_nes_patch(
        &self,
        review: RaNesPatchReview,
        patch: &Path,
        output: &Path,
    ) -> Result<RaNesPatchResult> {
        self.save_reviewed_nes_patch_with_retention(
            review,
            patch,
            output,
            ReceiptRetention::InsideSourceRoot,
        )
        .await
    }

    async fn save_reviewed_nes_patch_with_retention(
        &self,
        review: RaNesPatchReview,
        patch: &Path,
        output: &Path,
        receipt: ReceiptRetention,
    ) -> Result<RaNesPatchResult> {
        if let Some(refusal) = invalid_requested_output(output, CartridgeSystem::Nes) {
            return patch_result(refusal);
        }
        let checked = match check_nes_patch(
            &self.pool,
            self.ra_read_limits,
            &review.copy_id,
            &review.source_sha256,
            review.page_game_id,
            patch,
            review.ips_source_sha256.as_deref(),
        )
        .await?
        {
            Ok(checked) if checked.review == review => checked,
            Ok(_) | Err(RaNesPatchResult::ListingUnverified { .. }) => {
                return Ok(RaNesPatchResult::ReviewChanged);
            }
            Err(refusal) => return Ok(refusal),
        };
        let library = self.clone();
        let output = output.to_owned();
        // Retain the atomic publication guard if the caller stops waiting.
        tokio::spawn(async move {
            let prepared = library
                .publish_prepared_image(
                    review.copy_id,
                    ListingSelection {
                        system_id: NES_FAMICOM_SYSTEM_ID,
                        page_game_id: review.page_game_id,
                        capture_sha256: Some(review.listing_capture_sha256),
                        receipt,
                    },
                    output,
                    checked.source,
                    checked.image.map_bytes(PreparedBytes::Buffered),
                    None,
                )
                .await?;
            match prepared {
                RaPreparation::ListingUnverified { .. } => Ok(RaNesPatchResult::ReviewChanged),
                result => patch_result(result),
            }
        })
        .await?
    }
}

async fn review_nes_patch(
    pool: &SqlitePool,
    read_limits: ArchiveReadLimitOverrides,
    copy_id: &str,
    source_sha256: &str,
    page_game_id: u32,
    patch: &Path,
    ips_source_sha256: Option<&str>,
) -> Result<RaNesPatchResult> {
    Ok(
        match check_nes_patch(
            pool,
            read_limits,
            copy_id,
            source_sha256,
            page_game_id,
            patch,
            ips_source_sha256,
        )
        .await?
        {
            Ok(checked) => RaNesPatchResult::Ready {
                review: checked.review,
            },
            Err(refusal) => refusal,
        },
    )
}

async fn check_nes_patch(
    pool: &SqlitePool,
    read_limits: ArchiveReadLimitOverrides,
    copy_id: &str,
    source_sha256: &str,
    page_game_id: u32,
    patch: &Path,
    ips_source_sha256: Option<&str>,
) -> Result<std::result::Result<CheckedPatch, RaNesPatchResult>> {
    let mut read = pool.acquire().await?;
    let Some(source) = probe_source(&mut read, copy_id)
        .await?
        .filter(|source| source.availability == "present")
    else {
        return Ok(Err(RaNesPatchResult::CopyRejected {
            reason: RaHashStatus::CopyUnavailable,
        }));
    };
    if source.sha256 != source_sha256 {
        return Ok(Err(RaNesPatchResult::CopyRejected {
            reason: RaHashStatus::CopyChanged,
        }));
    }
    drop(read);

    let limits = read_limits.resolve(ArchiveReadLimits::default());
    let patch = match ips_source_sha256 {
        Some(source) => PatchInput::LocalIps {
            path: patch.to_owned(),
            source_sha256: source.to_ascii_lowercase(),
        },
        None => PatchInput::LocalBps(patch.to_owned()),
    };
    let cartridge = CartridgeSystem::Nes;
    let (source, image) = tokio::task::spawn_blocking(move || {
        let image = match verified_image(&source, cartridge, limits, PreparationSourceFormat::Auto)?
        {
            Ok(image) => apply_patch(image, cartridge, patch, limits)?,
            Err(refusal) => Err(refusal),
        };
        let image = image.map(|image| {
            let sha256 = hex::encode(Sha256::digest(&image.bytes));
            (image, sha256)
        });
        Ok::<_, Error>((source, image))
    })
    .await??;
    let (image, output_sha256) = match image {
        Ok(image) => image,
        Err(refusal) => return Ok(Err(patch_result(refusal)?)),
    };

    let mut read = pool.begin().await?;
    if probe_source(&mut read, copy_id).await?.as_ref() != Some(&source) {
        return Ok(Err(RaNesPatchResult::CopyRejected {
            reason: RaHashStatus::CopyChanged,
        }));
    }
    let Some(listing) = selected_listing(
        &mut read,
        NES_FAMICOM_SYSTEM_ID,
        page_game_id,
        &image.ra_hash,
    )
    .await?
    else {
        return Ok(Err(RaNesPatchResult::ListingUnverified {
            ra_hash: image.ra_hash,
        }));
    };
    let Some(patch) = image.patch.as_ref() else {
        return Err(Error::InvalidStoredValue(
            "the NES patch check did not return patch evidence".into(),
        ));
    };
    let review = RaNesPatchReview {
        copy_id: copy_id.to_owned(),
        page_game_id,
        listing_title: listing.title,
        listing_capture_sha256: listing.capture_sha256,
        source_sha256: source.sha256.clone(),
        ips_source_sha256: patch.input_sha256.clone(),
        patch_sha256: patch
            .archive_sha256
            .as_ref()
            .unwrap_or(&patch.patch_sha256)
            .clone(),
        output_sha256,
        ra_hash: image.ra_hash.clone(),
    };
    Ok(Ok(CheckedPatch {
        source,
        image,
        review,
    }))
}

fn patch_result(result: RaPreparation) -> Result<RaNesPatchResult> {
    Ok(match result {
        RaPreparation::Prepared { copy } => {
            let open_request = if copy.directory_sync_error.is_none() {
                u32::try_from(copy.output_bytes).ok().map(|output_bytes| {
                    Box::new(RaPreparedCopyOpenRequest {
                        source_copy_id: copy.copy_id.clone(),
                        source_sha256: copy.source_sha256.clone(),
                        output: copy.output.clone(),
                        output_sha256: copy.output_sha256.clone(),
                        output_bytes,
                        ra_hash: copy.ra_hash.clone(),
                        system_id: copy.system_id,
                        page_game_id: copy.listing.page_game_id,
                        listing_capture_sha256: copy.listing.capture_sha256.clone(),
                    })
                })
            } else {
                None
            };
            RaNesPatchResult::Saved {
                output: copy.output.clone(),
                directory_sync_error: copy.directory_sync_error.clone(),
                open_request,
                copy,
            }
        }
        RaPreparation::CopyRejected { reason } => RaNesPatchResult::CopyRejected { reason },
        RaPreparation::PatchRejected { reason } => RaNesPatchResult::PatchRejected { reason },
        RaPreparation::OutputExists { .. } => RaNesPatchResult::OutputExists,
        RaPreparation::DestinationRecorded { .. } => RaNesPatchResult::DestinationRecorded,
        RaPreparation::InvalidOutputExtension { .. } => RaNesPatchResult::InvalidOutputExtension,
        _ => {
            return Err(Error::InvalidStoredValue(
                "the NES patch check returned an unexpected result".into(),
            ));
        }
    })
}

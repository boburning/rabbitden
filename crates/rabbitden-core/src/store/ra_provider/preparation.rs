use super::{
    ProviderProbeSource, provider_document_key, provider_probe_source, read_provider_cartridge,
};
use crate::{
    ArchiveReadLimits, Error, Library, RaHashStatus, RaListingMatch, Result,
    store::ra_identity::{CartridgeSystem, decode_verified_cartridge, selected_listing},
};
use rabbitden_rcheevos::{VALIDATOR_REVISION, VERSION};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::Read;

/// A decoded provider cartridge awaiting the platform's final descriptor check.
pub struct PreparedAndroidRaOutput<'library> {
    library: &'library Library,
    root_id: String,
    key: Vec<u8>,
    system_id: u32,
    page_game_id: u32,
    source: ProviderProbeSource,
    image: std::result::Result<ProviderCartridge, RaHashStatus>,
}

struct ProviderCartridge {
    bytes: Vec<u8>,
    sha256: String,
    ra_hash: String,
    extension: &'static str,
}

#[derive(Debug, Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum AndroidRaPreparation {
    CopyRejected { reason: RaHashStatus },
    ListingUnverified { ra_hash: String },
    Prepared { copy: Box<AndroidPreparedCartridge> },
}

/// Verified cartridge bytes and their evidence, before platform publication.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AndroidPreparedCartridge {
    pub copy_id: String,
    pub system_id: u32,
    pub source_sha256: String,
    pub output_sha256: String,
    pub output_bytes: usize,
    pub extension: &'static str,
    pub ra_hash: String,
    pub engine_version: &'static str,
    pub reader_version: &'static str,
    pub validator_version: &'static str,
    pub listing: RaListingMatch,
    #[serde(skip)]
    bytes: Vec<u8>,
}

impl AndroidPreparedCartridge {
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

impl Library {
    /// Verify and decode a provider copy for a selected public hash listing.
    /// The platform owns the grant and checks the descriptor before completion.
    pub async fn prepare_android_ra_output(
        &self,
        root_id: &str,
        document_id: &[u16],
        system_id: u32,
        page_game_id: u32,
        reader: impl Read + Send + 'static,
    ) -> Result<Option<PreparedAndroidRaOutput<'_>>> {
        let key = provider_document_key(document_id)?;
        let mut read = self.pool.acquire().await?;
        let source = provider_probe_source(&mut read, root_id, &key).await?;
        drop(read);
        let Some(source) = source else {
            return Ok(None);
        };
        let limits = self.ra_read_limits.resolve(ArchiveReadLimits::default());
        let (source, image) = if let Some(cartridge) = CartridgeSystem::for_system(system_id) {
            tokio::task::spawn_blocking(move || {
                let image = read_provider_cartridge(reader, &source, limits)?
                    .and_then(|bytes| decode_verified_cartridge(cartridge, bytes, limits, false))
                    .map(|(bytes, ra_hash)| ProviderCartridge {
                        sha256: hex::encode(Sha256::digest(&bytes)),
                        extension: cartridge.prepared_extension(&bytes),
                        bytes,
                        ra_hash,
                    });
                Ok::<_, Error>((source, image))
            })
            .await??
        } else {
            (source, Err(RaHashStatus::UnsupportedSystem))
        };
        Ok(Some(PreparedAndroidRaOutput {
            library: self,
            root_id: root_id.into(),
            key,
            system_id,
            page_game_id,
            source,
            image,
        }))
    }
}

impl PreparedAndroidRaOutput<'_> {
    /// After the final descriptor check, verify the observation and listing in
    /// one database snapshot before releasing the cartridge to the platform.
    pub async fn complete(self) -> Result<AndroidRaPreparation> {
        let Self {
            library,
            root_id,
            key,
            system_id,
            page_game_id,
            source,
            image,
        } = self;
        let mut read = library.pool.begin().await?;
        let current = provider_probe_source(&mut read, &root_id, &key).await?;
        if !current.is_some_and(|current| source.matches(&current)) {
            return Ok(AndroidRaPreparation::CopyRejected {
                reason: RaHashStatus::CopyChanged,
            });
        }
        let image = match image {
            Ok(image) => image,
            Err(reason) => return Ok(AndroidRaPreparation::CopyRejected { reason }),
        };
        let Some(listing) =
            selected_listing(&mut read, system_id, page_game_id, &image.ra_hash).await?
        else {
            return Ok(AndroidRaPreparation::ListingUnverified {
                ra_hash: image.ra_hash,
            });
        };
        read.commit().await?;
        Ok(AndroidRaPreparation::Prepared {
            copy: Box::new(AndroidPreparedCartridge {
                copy_id: source.copy_id,
                system_id,
                source_sha256: source.sha256,
                output_sha256: image.sha256,
                output_bytes: image.bytes.len(),
                extension: image.extension,
                ra_hash: image.ra_hash,
                engine_version: VERSION,
                reader_version: CartridgeSystem::reader_version_for_system(system_id),
                validator_version: VALIDATOR_REVISION,
                listing,
                bytes: image.bytes,
            }),
        })
    }
}

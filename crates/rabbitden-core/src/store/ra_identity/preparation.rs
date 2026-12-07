use super::{
    AMSTRAD_CPC_SYSTEM_ID, APPLE_II_SYSTEM_ID, ARCADE_SYSTEM_ID, ARDUBOY_SYSTEM_ID,
    ATARI_JAGUAR_SYSTEM_ID, ATARI_LYNX_SYSTEM_ID, ATARI2600_SYSTEM_ID, ATARI7800_SYSTEM_ID,
    ArchiveReadLimits, CHANNEL_F_SYSTEM_ID, COLECOVISION_SYSTEM_ID, CartridgeSystem,
    ELEKTOR_TV_GAMES_COMPUTER_SYSTEM_ID, FAMICOM_DISK_SYSTEM_ID, GAME_BOY_ADVANCE_SYSTEM_ID,
    GAME_BOY_COLOR_SYSTEM_ID, GAME_BOY_SYSTEM_ID, GAME_GEAR_SYSTEM_ID, MASTER_SYSTEM_ID,
    MEGA_DRIVE_SYSTEM_ID, MEGA_DUCK_SYSTEM_ID, MSX_SYSTEM_ID, NEO_GEO_POCKET_SYSTEM_ID,
    NES_SYSTEM_ID, NINTENDO_DS_SYSTEM_ID, NINTENDO_DSI_SYSTEM_ID, NINTENDO64_SYSTEM_ID,
    PC_ENGINE_SYSTEM_ID, PC8800_SYSTEM_ID, POKEMON_MINI_SYSTEM_ID, ProbeSource, RaHashStatus,
    SEGA32X_SYSTEM_ID, SG1000_SYSTEM_ID, SNES_SYSTEM_ID, SUPERVISION_SYSTEM_ID, UZEBOX_SYSTEM_ID,
    VECTREX_SYSTEM_ID, VIRTUAL_BOY_SYSTEM_ID, WONDERSWAN_SYSTEM_ID, apple2_desktop_extension,
    archive, decode_verified_cartridge, probe_source, read_cartridge_source,
    receipt::{prepared_destination_alias, prepared_destination_recorded, record_prepared_receipt},
    selected_listing, verified_arduboy_package, verified_seekable_cartridge,
};
use crate::{
    Error, Library, RaListingMatch, Result,
    backup::{StagedOutput, available_destination, file_error, resolve_destination_path},
    fingerprint::{fingerprint_copy, fingerprint_reader},
    inventory,
    paths::try_claim_scan,
    scanner::{ScanRoot, observe_verified_copy, open_current_copy_root},
    store::copy_relink::FileLocation,
};
use rabbitden_rcheevos::{VALIDATOR_REVISION, VERSION};
use serde::Serialize;
use std::{
    fs::File,
    io::{self, Seek},
    path::{Path, PathBuf},
};

mod bps;
mod ips;
mod open_prepared_copy;
mod patch;
mod recovery;
mod reviewed_catalog_patch;
mod reviewed_nes_patch;

pub(super) fn valid_ips_source_sha256(digest: &str) -> bool {
    digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub use open_prepared_copy::{RaPreparedCopyOpen, RaPreparedCopyOpenRequest};
pub(super) use recovery::{PreparationRecovery, RecordedRebuild};
pub use reviewed_catalog_patch::{RaCatalogPatchReview, RaCatalogPatchReviewResult};
pub use reviewed_nes_patch::{RaNesPatchResult, RaNesPatchReview};

#[cfg(feature = "ra-web-api")]
use {
    crate::{
        RaPatchTransferFailure, RaSupportedFileSource,
        store::ra_supported_files::{
            CatalogPatchReference, CatalogPatchSelection, catalog_patch_reference_is_current,
        },
    },
    std::future::Future,
    zeroize::Zeroizing,
};

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RaPreparation {
    CopyRejected {
        reason: RaHashStatus,
    },
    PatchRejected {
        reason: String,
    },
    #[cfg(feature = "ra-web-api")]
    PatchNotListed,
    #[cfg(feature = "ra-web-api")]
    PatchSelectionRequired {
        target_ra_hashes: Vec<String>,
    },
    #[cfg(feature = "ra-web-api")]
    PatchListingsUnverified {
        target_ra_hashes: Vec<String>,
    },
    #[cfg(feature = "ra-web-api")]
    PatchReferenceChanged,
    #[cfg(feature = "ra-web-api")]
    PatchDownloadFailed {
        reason: RaPatchTransferFailure,
    },
    #[cfg(feature = "ra-web-api")]
    PatchTargetMismatch {
        expected: String,
        actual: String,
    },
    ListingUnverified {
        ra_hash: String,
    },
    InvalidOutputExtension {
        expected: &'static str,
    },
    InvalidOutputExtensions {
        allowed: &'static [&'static str],
    },
    OutputExists {
        output: PathBuf,
    },
    DestinationRecorded {
        output: PathBuf,
    },
    Prepared {
        copy: Box<RaPreparedCopy>,
    },
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaPreparedCopy {
    pub copy_id: String,
    pub system_id: u32,
    pub source_sha256: String,
    pub output: PathBuf,
    pub output_sha256: String,
    // Preparation read limits keep the byte count within JavaScript's exact integer range.
    #[cfg_attr(feature = "bindings", specta(type = f64))]
    pub output_bytes: usize,
    pub directory_sync_error: Option<String>,
    pub ra_hash: String,
    pub engine_version: &'static str,
    pub reader_version: &'static str,
    pub validator_version: &'static str,
    pub listing: RaListingMatch,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub patch: Option<RaPreparedPatch>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaPreparedPatch {
    pub format: &'static str,
    pub patch_sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archive_sha256: Option<String>,
    pub input_ra_hash: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_sha256: Option<String>,
    #[cfg(feature = "ra-web-api")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub catalog: Option<RaPreparedPatchCatalog>,
}

#[cfg(feature = "ra-web-api")]
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaPreparedPatchCatalog {
    pub source: RaSupportedFileSource,
    pub target_ra_hash: String,
    pub download_url: String,
}

pub(super) enum PatchInput {
    LocalBps(PathBuf),
    LocalIps {
        path: PathBuf,
        source_sha256: String,
    },
    #[cfg(feature = "ra-web-api")]
    Catalog {
        reference: CatalogPatchReference,
        bytes: Zeroizing<Vec<u8>>,
    },
}

struct VerifiedImage<T = Vec<u8>> {
    bytes: T,
    ra_hash: String,
    extension: &'static str,
    patch: Option<RaPreparedPatch>,
}

impl<T> VerifiedImage<T> {
    fn map_bytes<U>(self, map: impl FnOnce(T) -> U) -> VerifiedImage<U> {
        VerifiedImage {
            bytes: map(self.bytes),
            ra_hash: self.ra_hash,
            extension: self.extension,
            patch: self.patch,
        }
    }
}

enum PreparedBytes {
    Buffered(Vec<u8>),
    Seekable(File),
}

struct ListingSelection {
    system_id: u32,
    page_game_id: u32,
    capture_sha256: Option<String>,
    receipt: ReceiptRetention,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ReceiptRetention {
    None,
    InsideSourceRoot,
    RequireInsideSourceRoot,
}

enum PreparationSource {
    Current,
    Reviewed(String),
    Recovery(Box<PreparationRecovery>),
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    RawRetroArch,
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
fn raw_retroarch_extension(system_id: u32, path: &Path) -> bool {
    match system_id {
        GAME_BOY_COLOR_SYSTEM_ID => matches_extension(path, "gbc"),
        GAME_BOY_ADVANCE_SYSTEM_ID => matches_extension(path, "gba"),
        SNES_SYSTEM_ID => matches_extension(path, "sfc") || matches_extension(path, "smc"),
        _ => false,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PreparationSourceFormat {
    Auto,
    Raw,
    Zip,
    ArduboyPackage,
}

impl PreparationSourceFormat {
    fn for_reviewed_copy(system_id: u32, path: &Path) -> Option<Self> {
        if system_id == ARDUBOY_SYSTEM_ID {
            return matches_extension(path, "arduboy").then_some(Self::ArduboyPackage);
        }
        if system_id == MEGA_DRIVE_SYSTEM_ID {
            return (matches_extension(path, "md") || matches_extension(path, "gen"))
                .then_some(Self::Raw);
        }
        if system_id == NINTENDO64_SYSTEM_ID {
            return CartridgeSystem::Nintendo64
                .extensions()
                .iter()
                .any(|extension| matches_extension(path, extension))
                .then_some(Self::Raw);
        }
        if system_id == APPLE_II_SYSTEM_ID {
            return apple2_desktop_extension(path).map(|_| Self::Raw);
        }
        if system_id == MSX_SYSTEM_ID {
            return matches_extension(path, "cas").then_some(Self::Raw);
        }
        if let Some(cartridge) = CartridgeSystem::for_system(system_id) {
            if cartridge.is_dedicated_desktop_image() {
                return cartridge
                    .matches_dedicated_desktop_path(path)
                    .then_some(Self::Raw);
            }
            if cartridge.nintendo_ds_mode().is_some() {
                return cartridge
                    .extensions()
                    .iter()
                    .any(|extension| matches_extension(path, extension))
                    .then_some(Self::Raw);
            }
        }
        if system_id == SNES_SYSTEM_ID {
            return (matches_extension(path, "sfc") || matches_extension(path, "smc"))
                .then_some(Self::Raw);
        }
        let raw_extensions: Option<&[&str]> = match system_id {
            ATARI_JAGUAR_SYSTEM_ID => Some(&["jag", "j64"]),
            NEO_GEO_POCKET_SYSTEM_ID => Some(&["ngp", "ngc", "ngpc"]),
            WONDERSWAN_SYSTEM_ID => Some(&["ws", "wsc"]),
            VIRTUAL_BOY_SYSTEM_ID => Some(&["vb", "vboy"]),
            _ => None,
        };
        if let Some(extensions) = raw_extensions {
            return extensions
                .iter()
                .any(|extension| matches_extension(path, extension))
                .then_some(Self::Raw);
        }
        if let Some(extension) = match system_id {
            MASTER_SYSTEM_ID => Some("sms"),
            GAME_GEAR_SYSTEM_ID => Some("gg"),
            SEGA32X_SYSTEM_ID => Some("32x"),
            SG1000_SYSTEM_ID => Some("sg"),
            ATARI2600_SYSTEM_ID => Some("a26"),
            ATARI7800_SYSTEM_ID => Some("a78"),
            ATARI_LYNX_SYSTEM_ID => Some("lnx"),
            FAMICOM_DISK_SYSTEM_ID => Some("fds"),
            POKEMON_MINI_SYSTEM_ID => Some("min"),
            _ => None,
        } {
            return matches_extension(path, extension).then_some(Self::Raw);
        }
        let extension = match system_id {
            GAME_BOY_SYSTEM_ID => "gb",
            GAME_BOY_COLOR_SYSTEM_ID => "gbc",
            GAME_BOY_ADVANCE_SYSTEM_ID => "gba",
            _ => return Some(Self::Auto),
        };
        if matches_extension(path, extension) {
            Some(Self::Raw)
        } else if matches_extension(path, "zip") {
            Some(Self::Zip)
        } else {
            None
        }
    }

    fn accepts(self, bytes: &[u8]) -> bool {
        match self {
            Self::Auto => true,
            Self::Raw => !archive::archive_signature(bytes),
            Self::Zip | Self::ArduboyPackage => archive::zip_signature(bytes),
        }
    }
}

impl ListingSelection {
    fn current(system_id: u32, page_game_id: u32) -> Self {
        Self {
            system_id,
            page_game_id,
            capture_sha256: None,
            receipt: ReceiptRetention::None,
        }
    }

    fn reviewed(
        system_id: u32,
        page_game_id: u32,
        capture_sha256: String,
        receipt: ReceiptRetention,
    ) -> Self {
        Self {
            system_id,
            page_game_id,
            capture_sha256: Some(capture_sha256),
            receipt,
        }
    }

    fn accepts(&self, listing: &RaListingMatch) -> bool {
        self.capture_sha256
            .as_ref()
            .is_none_or(|expected| *expected == listing.capture_sha256)
    }
}

#[cfg(feature = "ra-web-api")]
struct CatalogPreparation<'a> {
    copy_id: &'a str,
    source_sha256: Option<&'a str>,
    cartridge: CartridgeSystem,
    listing: ListingSelection,
    recovery: Option<PreparationRecovery>,
}

impl Library {
    /// Prepare a separate raw cartridge from a locally verified, listed copy.
    pub async fn prepare_ra_copy(
        &self,
        copy_id: &str,
        system_id: u32,
        page_game_id: u32,
        output: &Path,
    ) -> Result<RaPreparation> {
        self.start_cartridge_preparation(
            copy_id,
            ListingSelection::current(system_id, page_game_id),
            output,
            None,
            PreparationSource::Current,
        )
        .await
    }

    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    pub(crate) async fn prepare_raw_retroarch_play(
        &self,
        copy_id: &str,
        system_id: u32,
        page_game_id: u32,
        listing_capture_sha256: Option<&str>,
        output: &Path,
    ) -> Result<RaPreparation> {
        self.start_cartridge_preparation(
            copy_id,
            ListingSelection {
                capture_sha256: listing_capture_sha256.map(str::to_owned),
                ..ListingSelection::current(system_id, page_game_id)
            },
            output,
            None,
            PreparationSource::RawRetroArch,
        )
        .await
    }

    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    pub(crate) async fn observe_current_retroarch_play(
        read: &mut sqlx::SqliteConnection,
        copy: &RaPreparedCopy,
        raw_cartridge: bool,
    ) -> Result<crate::scanner::CopyObservation> {
        let source = probe_source(read, &copy.copy_id)
            .await?
            .filter(|source| {
                source.availability == "present" && source.sha256 == copy.source_sha256
            })
            .ok_or(Error::LibraryChanged)?;
        let expected_bytes = u64::try_from(source.size_bytes).map_err(|_| Error::LibraryChanged)?;
        if raw_cartridge {
            if expected_bytes != copy.output_bytes as u64
                || !raw_retroarch_extension(copy.system_id, Path::new(&source.relative_path))
            {
                return Err(Error::LibraryChanged);
            }
            let listing = selected_listing(
                read,
                copy.system_id,
                copy.listing.page_game_id,
                &copy.ra_hash,
            )
            .await?;
            if listing.is_none_or(|listing| listing.capture_sha256 != copy.listing.capture_sha256) {
                return Err(Error::LibraryChanged);
            }
        }
        match tokio::task::spawn_blocking(move || {
            crate::scanner::observe_launch_copy(
                Path::new(&source.locator),
                Path::new(&source.relative_path),
                expected_bytes,
                &source.sha256,
                source.windows_ntfs_identity.as_deref(),
            )
        })
        .await?
        {
            Ok(Some(observation)) => Ok(observation),
            Ok(None) | Err(Error::ScanSource { .. }) => Err(Error::LibraryChanged),
            Err(error) => Err(error),
        }
    }

    /// Prepare the exact NES selection and public listing shown before choosing a destination.
    pub async fn prepare_reviewed_nes_copy(
        &self,
        copy_id: &str,
        source_sha256: String,
        page_game_id: u32,
        listing_capture_sha256: String,
        output: &Path,
    ) -> Result<RaPreparation> {
        self.prepare_reviewed_cartridge_copy(
            copy_id,
            NES_SYSTEM_ID,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            output,
        )
        .await
    }

    /// Prepare the exact Game Boy selection and public listing shown before choosing a destination.
    pub async fn prepare_reviewed_game_boy_copy(
        &self,
        copy_id: &str,
        source_sha256: String,
        page_game_id: u32,
        listing_capture_sha256: String,
        output: &Path,
    ) -> Result<RaPreparation> {
        self.prepare_reviewed_cartridge_copy(
            copy_id,
            GAME_BOY_SYSTEM_ID,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            output,
        )
        .await
    }

    /// Prepare the exact Game Boy Color selection and public listing shown before choosing a destination.
    pub async fn prepare_reviewed_game_boy_color_copy(
        &self,
        copy_id: &str,
        source_sha256: String,
        page_game_id: u32,
        listing_capture_sha256: String,
        output: &Path,
    ) -> Result<RaPreparation> {
        self.prepare_reviewed_cartridge_copy(
            copy_id,
            GAME_BOY_COLOR_SYSTEM_ID,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            output,
        )
        .await
    }

    /// Prepare the exact Game Boy Advance selection and public listing shown before choosing a destination.
    pub async fn prepare_reviewed_game_boy_advance_copy(
        &self,
        copy_id: &str,
        source_sha256: String,
        page_game_id: u32,
        listing_capture_sha256: String,
        output: &Path,
    ) -> Result<RaPreparation> {
        self.prepare_reviewed_cartridge_copy(
            copy_id,
            GAME_BOY_ADVANCE_SYSTEM_ID,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            output,
        )
        .await
    }

    /// Prepare the exact raw Super Nintendo selection and reviewed public listing.
    pub async fn prepare_reviewed_super_nintendo_copy(
        &self,
        copy_id: &str,
        source_sha256: String,
        page_game_id: u32,
        listing_capture_sha256: String,
        output: &Path,
    ) -> Result<RaPreparation> {
        self.prepare_reviewed_cartridge_copy(
            copy_id,
            SNES_SYSTEM_ID,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            output,
        )
        .await
    }

    /// Prepare the exact raw Nintendo 64 selection and reviewed public listing.
    pub async fn prepare_reviewed_nintendo_64_copy(
        &self,
        copy_id: &str,
        source_sha256: String,
        page_game_id: u32,
        listing_capture_sha256: String,
        output: &Path,
    ) -> Result<RaPreparation> {
        self.prepare_reviewed_cartridge_copy(
            copy_id,
            NINTENDO64_SYSTEM_ID,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            output,
        )
        .await
    }

    /// Prepare the exact raw Mega Drive / Genesis selection and reviewed public listing.
    pub async fn prepare_reviewed_mega_drive_copy(
        &self,
        copy_id: &str,
        source_sha256: String,
        page_game_id: u32,
        listing_capture_sha256: String,
        output: &Path,
    ) -> Result<RaPreparation> {
        self.prepare_reviewed_cartridge_copy(
            copy_id,
            MEGA_DRIVE_SYSTEM_ID,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            output,
        )
        .await
    }

    /// Prepare the exact raw Master System or Game Gear selection and listed hash.
    pub async fn prepare_reviewed_master_system_or_game_gear_copy(
        &self,
        extension: &str,
        copy_id: &str,
        source_sha256: String,
        page_game_id: u32,
        listing_capture_sha256: String,
        output: &Path,
    ) -> Result<RaPreparation> {
        let system_id = match extension {
            "sms" => MASTER_SYSTEM_ID,
            "gg" => GAME_GEAR_SYSTEM_ID,
            _ => return Ok(rejected(RaHashStatus::UnsupportedSystem)),
        };
        self.prepare_reviewed_cartridge_copy(
            copy_id,
            system_id,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            output,
        )
        .await
    }

    /// Prepare a byte-identical separate Sega 32X or SG-1000 cartridge from the reviewed raw file.
    pub async fn prepare_reviewed_sega_32x_or_sg1000_copy(
        &self,
        extension: &str,
        copy_id: &str,
        source_sha256: String,
        page_game_id: u32,
        listing_capture_sha256: String,
        output: &Path,
    ) -> Result<RaPreparation> {
        let system_id = match extension {
            "32x" => SEGA32X_SYSTEM_ID,
            "sg" => SG1000_SYSTEM_ID,
            _ => return Ok(rejected(RaHashStatus::UnsupportedSystem)),
        };
        self.prepare_reviewed_cartridge_copy(
            copy_id,
            system_id,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            output,
        )
        .await
    }

    /// Prepare a separate Atari cartridge using the exact checked source and listing.
    pub async fn prepare_reviewed_atari_copy(
        &self,
        extension: &str,
        copy_id: &str,
        source_sha256: String,
        page_game_id: u32,
        listing_capture_sha256: String,
        output: &Path,
    ) -> Result<RaPreparation> {
        let system_id = match extension {
            "a26" => ATARI2600_SYSTEM_ID,
            "a78" => ATARI7800_SYSTEM_ID,
            "lnx" => ATARI_LYNX_SYSTEM_ID,
            "jag" => ATARI_JAGUAR_SYSTEM_ID,
            _ => return Ok(rejected(RaHashStatus::UnsupportedSystem)),
        };
        self.prepare_reviewed_cartridge_copy(
            copy_id,
            system_id,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            output,
        )
        .await
    }

    /// Prepare a separate Neo Geo Pocket or WonderSwan cartridge using its checked bytes.
    pub async fn prepare_reviewed_pocket_or_wonderswan_copy(
        &self,
        extension: &str,
        copy_id: &str,
        source_sha256: String,
        page_game_id: u32,
        listing_capture_sha256: String,
        output: &Path,
    ) -> Result<RaPreparation> {
        let system_id = match extension {
            "ngp" => NEO_GEO_POCKET_SYSTEM_ID,
            "ws" => WONDERSWAN_SYSTEM_ID,
            _ => return Ok(rejected(RaHashStatus::UnsupportedSystem)),
        };
        self.prepare_reviewed_cartridge_copy(
            copy_id,
            system_id,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            output,
        )
        .await
    }

    /// Prepare an independent copy of a checked native image with a dedicated desktop suffix.
    pub async fn prepare_reviewed_dedicated_desktop_copy(
        &self,
        extension: &str,
        copy_id: &str,
        source_sha256: String,
        page_game_id: u32,
        listing_capture_sha256: String,
        output: &Path,
    ) -> Result<RaPreparation> {
        let system_id = match extension {
            "arduboy" => ARDUBOY_SYSTEM_ID,
            "pce" => PC_ENGINE_SYSTEM_ID,
            "dsk" => AMSTRAD_CPC_SYSTEM_ID,
            "po" | "2mg" => APPLE_II_SYSTEM_ID,
            "cas" => MSX_SYSTEM_ID,
            "d88" => PC8800_SYSTEM_ID,
            "tvc" => ELEKTOR_TV_GAMES_COMPUTER_SYSTEM_ID,
            "uze" => UZEBOX_SYSTEM_ID,
            "duck" => MEGA_DUCK_SYSTEM_ID,
            "neo" => ARCADE_SYSTEM_ID,
            "col" => COLECOVISION_SYSTEM_ID,
            "vec" => VECTREX_SYSTEM_ID,
            "chf" => CHANNEL_F_SYSTEM_ID,
            "sv" => SUPERVISION_SYSTEM_ID,
            _ => return Ok(rejected(RaHashStatus::UnsupportedSystem)),
        };
        self.prepare_reviewed_cartridge_copy(
            copy_id,
            system_id,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            output,
        )
        .await
    }

    /// Prepare the checked DS or DSi image without changing its bytes.
    pub async fn prepare_reviewed_nintendo_ds_copy(
        &self,
        dsi: bool,
        copy_id: &str,
        source_sha256: String,
        page_game_id: u32,
        listing_capture_sha256: String,
        output: &Path,
    ) -> Result<RaPreparation> {
        let system_id = if dsi {
            NINTENDO_DSI_SYSTEM_ID
        } else {
            NINTENDO_DS_SYSTEM_ID
        };
        self.prepare_reviewed_cartridge_copy(
            copy_id,
            system_id,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            output,
        )
        .await
    }

    /// Prepare a separate Virtual Boy or Pokémon Mini cartridge using its checked bytes.
    pub async fn prepare_reviewed_virtual_boy_or_pokemon_mini_copy(
        &self,
        extension: &str,
        copy_id: &str,
        source_sha256: String,
        page_game_id: u32,
        listing_capture_sha256: String,
        output: &Path,
    ) -> Result<RaPreparation> {
        let system_id = match extension {
            "vb" => VIRTUAL_BOY_SYSTEM_ID,
            "min" => POKEMON_MINI_SYSTEM_ID,
            _ => return Ok(rejected(RaHashStatus::UnsupportedSystem)),
        };
        self.prepare_reviewed_cartridge_copy(
            copy_id,
            system_id,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            output,
        )
        .await
    }

    /// Prepare a byte-identical separate Famicom Disk System image from the reviewed raw file.
    pub async fn prepare_reviewed_famicom_disk_copy(
        &self,
        copy_id: &str,
        source_sha256: String,
        page_game_id: u32,
        listing_capture_sha256: String,
        output: &Path,
    ) -> Result<RaPreparation> {
        self.prepare_reviewed_cartridge_copy(
            copy_id,
            FAMICOM_DISK_SYSTEM_ID,
            source_sha256,
            page_game_id,
            listing_capture_sha256,
            output,
        )
        .await
    }

    async fn prepare_reviewed_cartridge_copy(
        &self,
        copy_id: &str,
        system_id: u32,
        source_sha256: String,
        page_game_id: u32,
        listing_capture_sha256: String,
        output: &Path,
    ) -> Result<RaPreparation> {
        self.start_cartridge_preparation(
            copy_id,
            ListingSelection::reviewed(
                system_id,
                page_game_id,
                listing_capture_sha256,
                ReceiptRetention::InsideSourceRoot,
            ),
            output,
            None,
            PreparationSource::Reviewed(source_sha256),
        )
        .await
    }

    /// Prepare and record an exact reviewed original inside its registered Library folder.
    pub async fn prepare_saved_cartridge_copy(
        &self,
        copy_id: &str,
        system_id: u32,
        source_sha256: String,
        page_game_id: u32,
        listing_capture_sha256: String,
        output: &Path,
    ) -> Result<RaPreparation> {
        if [&source_sha256, &listing_capture_sha256]
            .into_iter()
            .any(|value| value.len() != 64 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()))
        {
            return Err(Error::InvalidStoredValue(
                "Use the reviewed source and listing SHA-256 fingerprints".into(),
            ));
        }
        self.start_cartridge_preparation(
            copy_id,
            ListingSelection::reviewed(
                system_id,
                page_game_id,
                listing_capture_sha256.to_ascii_lowercase(),
                ReceiptRetention::RequireInsideSourceRoot,
            ),
            output,
            None,
            PreparationSource::Reviewed(source_sha256.to_ascii_lowercase()),
        )
        .await
    }

    /// Apply a local BPS patch and prepare a separate copy matching the selected listing.
    pub async fn prepare_ra_copy_with_bps(
        &self,
        copy_id: &str,
        system_id: u32,
        page_game_id: u32,
        output: &Path,
        patch: &Path,
    ) -> Result<RaPreparation> {
        self.start_cartridge_preparation(
            copy_id,
            ListingSelection::current(system_id, page_game_id),
            output,
            Some(PatchInput::LocalBps(patch.to_owned())),
            PreparationSource::Current,
        )
        .await
    }

    /// Apply a local IPS patch to an exact NES image and verify the result against a listing.
    pub async fn prepare_ra_copy_with_ips(
        &self,
        copy_id: &str,
        system_id: u32,
        page_game_id: u32,
        output: &Path,
        patch: &Path,
        source_sha256: &str,
    ) -> Result<RaPreparation> {
        self.start_cartridge_preparation(
            copy_id,
            ListingSelection::current(system_id, page_game_id),
            output,
            Some(PatchInput::LocalIps {
                path: patch.to_owned(),
                source_sha256: source_sha256.to_ascii_lowercase(),
            }),
            PreparationSource::Current,
        )
        .await
    }

    /// Download and apply a catalog BPS archive with a selected or uniquely listed target hash.
    #[cfg(feature = "ra-web-api")]
    pub async fn prepare_ra_copy_with_catalog_patch(
        &self,
        copy_id: &str,
        system_id: u32,
        page_game_id: u32,
        output: &Path,
        target_ra_hash: Option<&str>,
    ) -> Result<RaPreparation> {
        self.prepare_catalog_patch_with(
            copy_id,
            system_id,
            page_game_id,
            output,
            target_ra_hash,
            |url| self.fetch_patch_archive(url),
        )
        .await
    }

    #[cfg(feature = "ra-web-api")]
    async fn prepare_catalog_patch_with<F>(
        &self,
        copy_id: &str,
        system_id: u32,
        page_game_id: u32,
        output: &Path,
        target_ra_hash: Option<&str>,
        fetch: impl FnOnce(String) -> F,
    ) -> Result<RaPreparation>
    where
        F: Future<Output = std::result::Result<Zeroizing<Vec<u8>>, RaPatchTransferFailure>>,
    {
        let Some(cartridge) = CartridgeSystem::for_system(system_id) else {
            return Ok(rejected(RaHashStatus::UnsupportedSystem));
        };
        if let Some(refusal) = invalid_requested_output(output, cartridge) {
            return Ok(refusal);
        }
        require_serializable_path(output)?;
        let reference = match target_ra_hash {
            Some(hash) => match self
                .preparation_patch_reference(system_id, page_game_id, hash)
                .await?
            {
                Some(reference) => reference,
                None => return Ok(RaPreparation::PatchNotListed),
            },
            None => match self.discover_catalog_patch(system_id, page_game_id).await? {
                CatalogPatchSelection::None => return Ok(RaPreparation::PatchNotListed),
                CatalogPatchSelection::Single(reference) => reference,
                CatalogPatchSelection::Multiple(target_ra_hashes) => {
                    return Ok(RaPreparation::PatchSelectionRequired { target_ra_hashes });
                }
                CatalogPatchSelection::Unverified(target_ra_hashes) => {
                    return Ok(match target_ra_hashes.as_slice() {
                        [ra_hash] => RaPreparation::ListingUnverified {
                            ra_hash: ra_hash.clone(),
                        },
                        _ => RaPreparation::PatchListingsUnverified { target_ra_hashes },
                    });
                }
            },
        };
        self.prepare_resolved_catalog_patch(
            CatalogPreparation {
                copy_id,
                source_sha256: None,
                cartridge,
                listing: ListingSelection::current(system_id, page_game_id),
                recovery: None,
            },
            reference,
            output,
            fetch,
        )
        .await
    }

    #[cfg(feature = "ra-web-api")]
    async fn prepare_resolved_catalog_patch<F>(
        &self,
        selection: CatalogPreparation<'_>,
        reference: CatalogPatchReference,
        output: &Path,
        fetch: impl FnOnce(String) -> F,
    ) -> Result<RaPreparation>
    where
        F: Future<Output = std::result::Result<Zeroizing<Vec<u8>>, RaPatchTransferFailure>>,
    {
        let CatalogPreparation {
            copy_id,
            source_sha256,
            cartridge,
            listing,
            recovery,
        } = selection;
        if let Some(recovery) = &recovery
            && !recovery.catalog_route_matches(&reference)?
        {
            return Ok(RaPreparation::PatchReferenceChanged);
        }
        let mut read = self.pool.acquire().await?;
        let Some(source) = probe_source(&mut read, copy_id)
            .await?
            .filter(|source| source.availability == "present")
        else {
            return Ok(rejected(RaHashStatus::CopyUnavailable));
        };
        let expected_source = source_sha256.or(recovery.as_ref().map(|item| item.source_sha256()));
        if expected_source.is_some_and(|expected| expected != source.sha256) {
            return Ok(rejected(RaHashStatus::CopyChanged));
        }
        if selected_listing(
            &mut read,
            listing.system_id,
            listing.page_game_id,
            &reference.target_ra_hash,
        )
        .await?
        .is_none_or(|matched| !listing.accepts(&matched))
        {
            return Ok(RaPreparation::ListingUnverified {
                ra_hash: reference.target_ra_hash,
            });
        }
        if let Some(recovery) = &recovery {
            recovery
                .check_workspace(&mut read, copy_id, &source)
                .await?;
        }
        drop(read);
        let requested = output.to_owned();
        let output =
            match tokio::task::spawn_blocking(move || available_destination(&requested)).await? {
                Ok(output) => {
                    require_serializable_path(&output)?;
                    output
                }
                Err(Error::BackupDestinationInUse(output)) => {
                    require_serializable_path(&output)?;
                    return Ok(RaPreparation::OutputExists { output });
                }
                Err(error) => return Err(error),
            };
        let limits = self.ra_read_limits.resolve(ArchiveReadLimits::default());
        let (source, verified) = tokio::task::spawn_blocking(move || {
            let verified =
                verified_image(&source, cartridge, limits, PreparationSourceFormat::Auto)?;
            Ok::<_, Error>((source, verified))
        })
        .await??;
        let verified = match verified {
            Ok(verified) => verified,
            Err(refusal) => return Ok(refusal),
        };
        let bytes = match fetch(reference.download_url.clone()).await {
            Ok(bytes) => bytes,
            Err(reason) => return Ok(RaPreparation::PatchDownloadFailed { reason }),
        };
        if bytes.len() > super::MAX_BPS_PATCH_BYTES
            || !archive::matches_archive_format(&bytes, reference.extension)
        {
            return Ok(RaPreparation::PatchRejected {
                reason: "The downloaded archive does not match the listed format or exceeds the size limit".into(),
            });
        }
        let library = self.clone();
        let copy_id = copy_id.to_owned();
        tokio::spawn(async move {
            let patched = tokio::task::spawn_blocking(move || {
                apply_patch(
                    verified,
                    cartridge,
                    PatchInput::Catalog { reference, bytes },
                    limits,
                )
            })
            .await??;
            let patched = match patched {
                Ok(patched) => patched,
                Err(refusal) => return Ok(refusal),
            };
            library
                .publish_prepared_image(
                    copy_id,
                    listing,
                    output,
                    source,
                    patched.map_bytes(PreparedBytes::Buffered),
                    recovery,
                )
                .await
        })
        .await?
    }

    async fn start_cartridge_preparation(
        &self,
        copy_id: &str,
        listing: ListingSelection,
        output: &Path,
        patch: Option<PatchInput>,
        selection: PreparationSource,
    ) -> Result<RaPreparation> {
        if matches!(patch, Some(PatchInput::LocalIps { .. })) && listing.system_id != NES_SYSTEM_ID
        {
            return Ok(rejected(RaHashStatus::UnsupportedSystem));
        }
        let library = self.clone();
        let copy_id = copy_id.to_owned();
        let output = output.to_owned();
        // Keep the publication guard with the operation if the caller stops waiting.
        tokio::spawn(async move {
            library
                .prepare_listed_cartridge(copy_id, listing, output, patch, selection)
                .await
        })
        .await?
    }

    async fn prepare_listed_cartridge(
        &self,
        copy_id: String,
        listing: ListingSelection,
        output: PathBuf,
        patch: Option<PatchInput>,
        selection: PreparationSource,
    ) -> Result<RaPreparation> {
        let mut read = self.pool.acquire().await?;
        let Some(source) = probe_source(&mut read, &copy_id).await? else {
            return Ok(rejected(RaHashStatus::CopyUnavailable));
        };
        if source.availability != "present" {
            return Ok(rejected(RaHashStatus::CopyUnavailable));
        }
        let system_id = listing.system_id;
        let path = Path::new(&source.relative_path);
        let (format, reviewed) = match &selection {
            PreparationSource::Current => (Some(PreparationSourceFormat::Auto), false),
            PreparationSource::Recovery(recovery) => {
                if recovery.source_sha256() != source.sha256 {
                    return Ok(rejected(RaHashStatus::CopyChanged));
                }
                recovery.require_workspace_folder(&source)?;
                if recovery.is_workspace_rebuild() && patch.is_none() {
                    (
                        PreparationSourceFormat::for_reviewed_copy(system_id, path),
                        true,
                    )
                } else {
                    (Some(PreparationSourceFormat::Auto), false)
                }
            }
            PreparationSource::Reviewed(expected_sha256) => {
                if *expected_sha256 != source.sha256 {
                    return Ok(rejected(RaHashStatus::CopyChanged));
                }
                (
                    PreparationSourceFormat::for_reviewed_copy(system_id, path),
                    true,
                )
            }
            #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
            PreparationSource::RawRetroArch => {
                if !raw_retroarch_extension(system_id, path) {
                    return Ok(rejected(RaHashStatus::UnsupportedFormat));
                }
                (Some(PreparationSourceFormat::Raw), false)
            }
        };
        let Some(format) = format else {
            return Ok(rejected(RaHashStatus::UnsupportedFormat));
        };
        let Some(cartridge) = CartridgeSystem::for_system(system_id) else {
            return Ok(rejected(RaHashStatus::UnsupportedSystem));
        };
        let desktop_ds_extension = if reviewed {
            desktop_nintendo_ds_extension(cartridge)
        } else {
            None
        };
        let fixed_extension = if format == PreparationSourceFormat::ArduboyPackage {
            Some("arduboy")
        } else {
            desktop_ds_extension
        };
        if let Some(expected) = fixed_extension
            && !matches_extension(&output, expected)
        {
            return Ok(RaPreparation::InvalidOutputExtension { expected });
        }
        let uses_verified_output_extension = reviewed
            && matches!(
                system_id,
                APPLE_II_SYSTEM_ID
                    | MSX_SYSTEM_ID
                    | NEO_GEO_POCKET_SYSTEM_ID
                    | WONDERSWAN_SYSTEM_ID
            );
        if fixed_extension.is_none()
            && !uses_verified_output_extension
            && let Some(refusal) = invalid_requested_output(&output, cartridge)
        {
            return Ok(refusal);
        }
        require_serializable_path(&output)?;
        drop(read);

        let seekable_mode = if patch.is_none() {
            cartridge.nintendo_ds_mode()
        } else {
            None
        };
        let defaults = if seekable_mode.is_some() {
            ArchiveReadLimits::for_seekable_desktop(system_id)
        } else {
            ArchiveReadLimits::default()
        };
        let limits = self.ra_read_limits.resolve(defaults);
        let (source, verified) = tokio::task::spawn_blocking(move || {
            let verified = if let Some(dsi) = seekable_mode {
                let input = if matches!(format, PreparationSourceFormat::Raw) {
                    super::CartridgeRead::RawOnly
                } else {
                    super::CartridgeRead::RawOrArchive
                };
                verified_seekable_cartridge(&source, cartridge, dsi, limits, input)?
                    .map(|(file, ra_hash)| VerifiedImage {
                        bytes: PreparedBytes::Seekable(file),
                        ra_hash,
                        extension: desktop_ds_extension.unwrap_or_else(|| cartridge.extension()),
                        patch: None,
                    })
                    .map_err(rejected)
            } else {
                let verified = match (verified_image(&source, cartridge, limits, format)?, patch) {
                    (Ok(verified), Some(patch)) => apply_patch(verified, cartridge, patch, limits)?,
                    (verified, _) => verified,
                };
                verified.map(|image| image.map_bytes(PreparedBytes::Buffered))
            };
            Ok::<_, Error>((source, verified))
        })
        .await??;
        let verified = match verified {
            Ok(verified) => verified,
            Err(refusal) => return Ok(refusal),
        };
        if reviewed
            && match cartridge {
                CartridgeSystem::Apple2 => {
                    apple2_desktop_extension(Path::new(&source.relative_path))
                        != Some(verified.extension)
                }
                CartridgeSystem::Msx => verified.extension != "cas",
                _ => false,
            }
        {
            return Ok(rejected(RaHashStatus::UnsupportedFormat));
        }
        let recovery = match selection {
            PreparationSource::Recovery(recovery) => Some(*recovery),
            _ => None,
        };
        self.publish_prepared_image(copy_id, listing, output, source, verified, recovery)
            .await
    }

    async fn publish_prepared_image(
        &self,
        copy_id: String,
        selection: ListingSelection,
        output: PathBuf,
        source: ProbeSource,
        verified: VerifiedImage<PreparedBytes>,
        recovery: Option<PreparationRecovery>,
    ) -> Result<RaPreparation> {
        let VerifiedImage {
            bytes,
            ra_hash,
            extension,
            patch,
        } = verified;
        if !matches_extension(&output, extension) {
            return Ok(RaPreparation::InvalidOutputExtension {
                expected: extension,
            });
        }

        if let Some(recovery) = &recovery {
            if !recovery.check_patch(patch.as_ref())? {
                return Ok(RaPreparation::PatchRejected {
                    reason: "The patch differs from the saved preparation receipt".into(),
                });
            }
            if recovery.ra_hash() != ra_hash {
                return Err(Error::InvalidStoredValue(
                    "The rebuilt RetroAchievements hash differs from the preparation receipt"
                        .into(),
                ));
            }
        }

        let ListingSelection {
            system_id,
            page_game_id,
            ..
        } = selection;
        let mut read = self.pool.acquire().await?;
        if selected_listing(&mut read, system_id, page_game_id, &ra_hash)
            .await?
            .is_none_or(|listing| !selection.accepts(&listing))
        {
            return Ok(RaPreparation::ListingUnverified { ra_hash });
        }
        drop(read);

        // Keep staged files and receipt reservations consistent with scans and relinks.
        let _inventory = if selection.receipt != ReceiptRetention::None
            || recovery
                .as_ref()
                .is_some_and(PreparationRecovery::is_workspace_rebuild)
        {
            let database = self.database_path.clone();
            Some(
                tokio::task::spawn_blocking(move || try_claim_scan(&database))
                    .await??
                    .ok_or(Error::ScanInProgress)?,
            )
        } else {
            None
        };

        let selected = source.clone();
        let requires_receipt = selection.receipt == ReceiptRetention::RequireInsideSourceRoot;
        let (staged, recovery) = tokio::task::spawn_blocking(move || {
            let staged = open_preparation_root(&selected).and_then(|_root| {
                stage_image(
                    &output,
                    bytes,
                    requires_receipt.then_some(Path::new(&selected.locator)),
                    recovery.as_ref().filter(|item| item.is_workspace_rebuild()),
                )
            });
            (staged, recovery)
        })
        .await?;
        let StagedCartridge {
            file: staged,
            output,
            sha256: output_sha256,
            bytes: output_bytes,
            destination,
        } = match staged {
            Ok(staged) => staged,
            Err(Error::BackupDestinationInUse(output)) => {
                require_serializable_path(&output)?;
                return Ok(RaPreparation::OutputExists { output });
            }
            Err(error) => return Err(error),
        };
        if recovery
            .as_ref()
            .is_some_and(|item| !item.matches_output(&output, &output_sha256, output_bytes))
        {
            return Err(Error::InvalidStoredValue(
                "The rebuilt cartridge or destination differs from the preparation receipt".into(),
            ));
        }
        if selection.receipt != ReceiptRetention::None {
            let candidate = output.clone();
            let location = tokio::task::spawn_blocking(move || {
                let parent = candidate
                    .parent()
                    .ok_or_else(|| Error::UnsupportedPath(candidate.clone()))?;
                FileLocation::capture_destination(&candidate, parent).map(std::sync::Arc::new)
            })
            .await??;
            let mut read = self.pool.acquire().await?;
            if prepared_destination_alias(&mut read, &location, None).await? {
                return Ok(RaPreparation::DestinationRecorded { output });
            }
        }
        let mut guard = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        if probe_source(&mut guard, &copy_id).await?.as_ref() != Some(&source) {
            return Ok(rejected(RaHashStatus::CopyChanged));
        }
        if let Some(recovery) = &recovery {
            recovery
                .check_workspace(&mut guard, &copy_id, &source)
                .await?;
        }
        let Some(listing) = selected_listing(&mut guard, system_id, page_game_id, &ra_hash)
            .await?
            .filter(|listing| selection.accepts(listing))
        else {
            return Ok(RaPreparation::ListingUnverified { ra_hash });
        };
        #[cfg(feature = "ra-web-api")]
        if let Some(catalog) = patch.as_ref().and_then(|patch| patch.catalog.as_ref())
            && !catalog_patch_reference_is_current(
                &mut guard,
                system_id,
                page_game_id,
                &catalog.target_ra_hash,
                &catalog.source.capture_sha256,
                &catalog.download_url,
            )
            .await?
        {
            return Ok(RaPreparation::PatchReferenceChanged);
        }
        // A fresh desktop preparation must leave an earlier receipt's destination available.
        if selection.receipt != ReceiptRetention::None
            && prepared_destination_recorded(&mut guard, &output, None).await?
        {
            return Ok(RaPreparation::DestinationRecorded { output });
        }
        let record_receipt =
            selection.receipt != ReceiptRetention::None && output.starts_with(&source.locator);
        let selected = source.clone();
        let mut prepared = RaPreparedCopy {
            copy_id,
            system_id,
            source_sha256: source.sha256,
            output: output.clone(),
            output_sha256,
            output_bytes,
            directory_sync_error: None,
            ra_hash,
            engine_version: VERSION,
            reader_version: CartridgeSystem::reader_version_for_system(system_id),
            validator_version: VALIDATOR_REVISION,
            listing,
            patch,
        };
        if record_receipt {
            record_prepared_receipt(&mut guard, &prepared).await?;
            inventory::advance_revision(&mut guard).await?;
        }
        let publication = tokio::task::spawn_blocking(move || {
            staged.publish_with_check(&output, || {
                // A same-size edit can preserve the saved modification time.
                let size = u64::try_from(selected.size_bytes)
                    .map_err(|_| Error::InvalidStoredValue("Negative cartridge size".into()))?;
                let source = observe_verified_copy(
                    Path::new(&selected.locator),
                    Path::new(&selected.relative_path),
                    size,
                    &selected.sha256,
                    selected.windows_ntfs_identity.as_deref(),
                )?
                .ok_or(Error::LibraryChanged)?;
                if let Some(location) = &destination {
                    recheck_saved_destination(location)?;
                }
                if let Some(recovery) = &recovery {
                    recovery.recheck_destination()?;
                }
                Ok(source)
            })
        })
        .await?;
        match publication {
            Ok(directory_error) => {
                if record_receipt && directory_error.is_none() {
                    guard.commit().await.map_err(Error::PreparedReceiptCommit)?;
                }
                match directory_error {
                    Some(source) if requires_receipt => {
                        return Err(Error::PreparedReceiptSync {
                            path: prepared.output,
                            source,
                        });
                    }
                    error => prepared.directory_sync_error = error.map(|error| error.to_string()),
                }
                Ok(RaPreparation::Prepared {
                    copy: Box::new(prepared),
                })
            }
            Err(Error::BackupDestinationInUse(output)) => {
                Ok(RaPreparation::OutputExists { output })
            }
            Err(Error::LibraryChanged) => Ok(rejected(RaHashStatus::CopyChanged)),
            Err(error) => Err(error),
        }
    }
}

fn desktop_nintendo_ds_extension(cartridge: CartridgeSystem) -> Option<&'static str> {
    match cartridge {
        CartridgeSystem::NintendoDs => Some("nds"),
        CartridgeSystem::NintendoDsi => Some("dsi"),
        _ => None,
    }
}

fn invalid_requested_output(output: &Path, cartridge: CartridgeSystem) -> Option<RaPreparation> {
    let allowed = cartridge.output_extensions();
    if allowed
        .iter()
        .any(|extension| matches_extension(output, extension))
    {
        return None;
    }
    Some(match allowed {
        [expected] => RaPreparation::InvalidOutputExtension { expected },
        _ => RaPreparation::InvalidOutputExtensions { allowed },
    })
}

fn matches_extension(path: &Path, expected: &str) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case(expected))
}

fn rejected(reason: RaHashStatus) -> RaPreparation {
    RaPreparation::CopyRejected { reason }
}

fn verified_image(
    source: &ProbeSource,
    cartridge: CartridgeSystem,
    limits: ArchiveReadLimits,
    format: PreparationSourceFormat,
) -> Result<std::result::Result<VerifiedImage, RaPreparation>> {
    if format == PreparationSourceFormat::ArduboyPackage {
        return Ok(verified_arduboy_package(source, limits)?
            .map(|(bytes, ra_hash)| VerifiedImage {
                extension: "arduboy",
                bytes,
                ra_hash,
                patch: None,
            })
            .map_err(rejected));
    }
    let bytes = match read_cartridge_source(source, limits)? {
        Ok(bytes) => bytes,
        Err(reason) => return Ok(Err(rejected(reason))),
    };
    if !format.accepts(&bytes) {
        return Ok(Err(rejected(RaHashStatus::UnsupportedFormat)));
    }
    let (bytes, ra_hash) = match decode_verified_cartridge(
        cartridge,
        bytes,
        limits,
        cartridge.requires_arduboy_package(&source.relative_path),
    ) {
        Ok(image) => image,
        Err(reason) => return Ok(Err(rejected(reason))),
    };
    Ok(Ok(VerifiedImage {
        extension: cartridge.prepared_extension(&bytes),
        bytes,
        ra_hash,
        patch: None,
    }))
}

fn apply_patch(
    input: VerifiedImage,
    cartridge: CartridgeSystem,
    patch: PatchInput,
    limits: ArchiveReadLimits,
) -> Result<std::result::Result<VerifiedImage, RaPreparation>> {
    if input.extension == "arduboy" {
        return Ok(Err(RaPreparation::PatchRejected {
            reason: "BPS preparation requires a raw cartridge image".into(),
        }));
    }
    let VerifiedImage {
        bytes: image,
        ra_hash: input_ra_hash,
        ..
    } = input;
    let (format, input_sha256, applied) = match &patch {
        PatchInput::LocalBps(path) => ("bps", None, bps::apply(path, &image, limits)?),
        PatchInput::LocalIps {
            path,
            source_sha256,
        } => (
            "ips",
            Some(source_sha256.clone()),
            ips::apply(path, &image, source_sha256, limits)?,
        ),
        #[cfg(feature = "ra-web-api")]
        PatchInput::Catalog { bytes, .. } => {
            ("bps", None, bps::apply_bytes(bytes, &image, limits)?)
        }
    };
    let patch::AppliedPatch {
        bytes,
        sha256,
        archive_sha256,
    } = match applied {
        Ok(applied) => applied,
        Err(reason) => return Ok(Err(RaPreparation::PatchRejected { reason })),
    };
    let ra_hash = match cartridge.hash(&bytes) {
        Ok(hash) => hash,
        Err(_) => {
            return Ok(Err(RaPreparation::PatchRejected {
                reason: "The patch output is not a supported raw cartridge for the selected system"
                    .into(),
            }));
        }
    };
    #[cfg(feature = "ra-web-api")]
    let catalog = if let PatchInput::Catalog { reference, .. } = patch {
        if ra_hash != reference.target_ra_hash {
            return Ok(Err(RaPreparation::PatchTargetMismatch {
                expected: reference.target_ra_hash,
                actual: ra_hash,
            }));
        }
        Some(RaPreparedPatchCatalog {
            source: reference.source,
            target_ra_hash: reference.target_ra_hash,
            download_url: reference.download_url,
        })
    } else {
        None
    };
    Ok(Ok(VerifiedImage {
        extension: cartridge.prepared_extension(&bytes),
        bytes,
        ra_hash,
        patch: Some(RaPreparedPatch {
            format,
            patch_sha256: sha256,
            archive_sha256,
            input_ra_hash,
            input_sha256,
            #[cfg(feature = "ra-web-api")]
            catalog,
        }),
    }))
}

fn open_preparation_root(source: &ProbeSource) -> Result<Option<ScanRoot>> {
    let root = Path::new(&source.locator);
    source
        .windows_ntfs_identity
        .as_deref()
        .map(|key| open_current_copy_root(root, Some(key), root))
        .transpose()
}

struct StagedCartridge {
    file: StagedOutput,
    output: PathBuf,
    sha256: String,
    bytes: usize,
    destination: Option<FileLocation>,
}

fn stage_image(
    output: &Path,
    image: PreparedBytes,
    required_root: Option<&Path>,
    rebuild: Option<&PreparationRecovery>,
) -> Result<StagedCartridge> {
    let output = available_destination(output)?;
    if required_root.is_some_and(|root| !output.starts_with(root)) {
        return Err(Error::InvalidStoredValue(
            "Choose an output inside the original copy’s registered Library folder to save its preparation".into(),
        ));
    }
    require_serializable_path(&output)?;
    if let Some(rebuild) = rebuild {
        rebuild.recheck_resolved_destination(&output)?;
    }
    let parent = output.parent().ok_or_else(|| {
        file_error(
            &output,
            io::Error::other("The output needs a parent folder"),
        )
    })?;
    let destination = required_root
        .map(|root| FileLocation::capture_destination(&output, root))
        .transpose()?;
    let staged = StagedOutput::new(parent)?;
    if let Some(location) = &destination {
        recheck_saved_destination(location)?;
    }
    if let Some(rebuild) = rebuild {
        rebuild.recheck_resolved_destination(&output)?;
    }
    let mut file = staged.file();
    let input = match image {
        PreparedBytes::Buffered(bytes) => {
            fingerprint_copy(bytes.as_slice(), &mut file, bytes.len() as u64, || Ok(()))
        }
        PreparedBytes::Seekable(mut image) => {
            let length = image
                .metadata()
                .map_err(|error| file_error(&output, error))?
                .len();
            image.rewind().map_err(|error| file_error(&output, error))?;
            fingerprint_copy(image, &mut file, length, || Ok(()))
        }
    }
    .map_err(|error| file_error(&output, io::Error::other(error)))?;
    file.rewind().map_err(|error| file_error(&output, error))?;
    let checked = fingerprint_reader(file, Some(input.size_bytes), || Ok(()))
        .map_err(|error| file_error(&output, io::Error::other(error)))?;
    if checked.sha256 != input.sha256 {
        return Err(file_error(
            &output,
            io::Error::other("The staged cartridge differs from the verified image"),
        ));
    }
    let output_bytes = usize::try_from(checked.size_bytes)
        .map_err(|error| file_error(&output, io::Error::other(error)))?;
    Ok(StagedCartridge {
        file: staged,
        output,
        sha256: checked.sha256,
        bytes: output_bytes,
        destination,
    })
}

fn recheck_saved_destination(location: &FileLocation) -> Result<()> {
    if resolve_destination_path(location.path())? != location.path() {
        return Err(Error::RootBindingChanged);
    }
    location.recheck_parent()
}

fn require_serializable_path(path: &Path) -> Result<()> {
    if path.to_str().is_none() {
        return Err(file_error(
            path,
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "The prepared copy path must be representable in its JSON receipt",
            ),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::GzEncoder};
    use sha2::{Digest, Sha256};
    use std::{fs, io::Write as _};

    #[tokio::test]
    async fn saves_a_checked_colecovision_cv_as_a_canonical_col_copy() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        fs::create_dir(&games).unwrap();
        let mut image = vec![0; 107];
        image[..2].copy_from_slice(&[0xaa, 0x55]);
        image[10..12].copy_from_slice(&0x8024_u16.to_le_bytes());
        image[0x24] = 0xc9;
        image[106] = 0x37;
        fs::write(games.join("Garden.CV"), &image).unwrap();
        let library = Library::open(temp.path().join("library.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let source = library.snapshot().await.unwrap().entries.remove(0);
        let ra_hash = CartridgeSystem::ColecoVision.hash(&image).unwrap();
        let capture = temp.path().join("capture.json");
        fs::write(
            &capture,
            serde_json::json!({
                "formatVersion": 2, "systemId": COLECOVISION_SYSTEM_ID, "pageGameId": 99,
                "sourceUrl": "https://retroachievements.org/game/99/hashes",
                "title": "Synthetic ColecoVision cartridge", "capturedAt": "2026-01-01T00:00:00Z",
                "listedHashCount": 1, "hashes": [{"md5": ra_hash, "labels": []}],
            })
            .to_string(),
        )
        .unwrap();
        let capture = library.import_ra_capture(&capture).await.unwrap();
        let wrong = games.join("Wrong.cv");
        assert!(matches!(
            library
                .prepare_reviewed_dedicated_desktop_copy(
                    "col",
                    &source.id,
                    source.sha256.clone(),
                    99,
                    capture.capture_sha256.clone(),
                    &wrong
                )
                .await
                .unwrap(),
            RaPreparation::InvalidOutputExtension { expected: "col" }
        ));
        assert!(!wrong.exists());

        let output = games.join("Verified.col");
        let RaPreparation::Prepared { copy } = library
            .prepare_reviewed_dedicated_desktop_copy(
                "col",
                &source.id,
                source.sha256.clone(),
                99,
                capture.capture_sha256,
                &output,
            )
            .await
            .unwrap()
        else {
            panic!("Expected a verified copy from the dedicated .CV source");
        };
        let RaPreparedCopyOpen::Opened { entry } = library
            .open_desktop_prepared_ra_copy(RaPreparedCopyOpenRequest {
                source_copy_id: source.id.clone(),
                source_sha256: source.sha256.clone(),
                output: copy.output,
                output_sha256: copy.output_sha256,
                output_bytes: u32::try_from(copy.output_bytes).unwrap(),
                ra_hash,
                system_id: copy.system_id,
                page_game_id: copy.listing.page_game_id,
                listing_capture_sha256: copy.listing.capture_sha256,
            })
            .await
            .unwrap()
        else {
            panic!("Expected to open the independent .COL output for the same listing");
        };
        assert_ne!(entry.id, source.id);
        assert_eq!(entry.sha256, source.sha256);
        assert_eq!(fs::read(output).unwrap(), image);
    }

    #[tokio::test]
    async fn prepares_and_reopens_both_disks_in_a_checked_d88_image() {
        let mut disk = vec![0; 0x2b0 + 16 + 128];
        disk[..4].copy_from_slice(b"Test");
        let disk_size = disk.len() as u32;
        disk[0x1c..0x20].copy_from_slice(&disk_size.to_le_bytes());
        disk[0x20..0x24].copy_from_slice(&0x2b0_u32.to_le_bytes());
        disk[0x2b2] = 1;
        disk[0x2b4] = 1;
        disk[0x2be] = 128;
        *disk.last_mut().unwrap() = 0xa5;
        let mut original = disk.clone();
        disk[0] = b'N';
        original.extend_from_slice(&disk);
        verify_dedicated_media_copy(
            "d88",
            PC8800_SYSTEM_ID,
            "91c7032e1b5582f90cefb0ac9ded4215",
            &original,
        )
        .await;
    }

    #[tokio::test]
    async fn prepares_and_reopens_a_checked_cpc_disk_image() {
        let mut image = vec![0; 768];
        let header = b"MV - CPCEMU Disk-File\r\nDisk-Info\r\n";
        image[..header.len()].copy_from_slice(header);
        image[0x30..0x34].copy_from_slice(&[1, 1, 0, 2]);
        image[256..268].copy_from_slice(b"Track-Info\r\n");
        image[256 + 0x14..256 + 0x16].copy_from_slice(&[1, 1]);
        image[256 + 0x18..256 + 0x20].copy_from_slice(&[0, 0, 0xc1, 1, 0, 0, 0, 1]);
        for (byte, value) in image[512..].iter_mut().zip(0..=u8::MAX) {
            *byte = value;
        }
        verify_dedicated_media_copy(
            "dsk",
            AMSTRAD_CPC_SYSTEM_ID,
            "a5c8ba3ab048409f6809ccb64194ff4b",
            &image,
        )
        .await;
    }

    #[tokio::test]
    async fn prepares_and_reopens_a_verified_msx_cassette() {
        let mut cassette = b"\x1f\xa6\xde\xba\xcc\x13\x7d\x74".to_vec();
        cassette.extend_from_slice(&[0xd0; 10]);
        cassette.extend_from_slice(
            b"GAME  \x1f\xa6\xde\xba\xcc\x13\x7d\x74\x00\xc0\x02\xc0\x00\xc0cas",
        );
        verify_dedicated_media_copy(
            "cas",
            MSX_SYSTEM_ID,
            "8b1841adc8ec4935c28a80e773884cf5",
            &cassette,
        )
        .await;
    }

    #[tokio::test]
    async fn desktop_msx_cassette_preparation_refuses_a_cartridge_named_cas() {
        let temp = tempfile::tempdir().unwrap();
        let media = temp.path().join("media");
        fs::create_dir(&media).unwrap();
        let mut cartridge = b"AB\x10\x40".to_vec();
        cartridge.resize(16, 0);
        cartridge.push(0xc9);
        fs::write(media.join("Cartridge.CAS"), cartridge).unwrap();
        let library = Library::open(temp.path().join("library.sqlite3"))
            .await
            .unwrap();
        library.scan(&media).await.unwrap();
        let source = library.snapshot().await.unwrap().entries.remove(0);
        let output = media.join("Separate.cas");
        let result = library
            .prepare_reviewed_dedicated_desktop_copy(
                "cas",
                &source.id,
                source.sha256,
                78110,
                "a".repeat(64),
                &output,
            )
            .await
            .unwrap();
        assert!(matches!(
            result,
            RaPreparation::CopyRejected {
                reason: RaHashStatus::UnsupportedFormat
            }
        ));
        assert!(!output.exists());
    }

    async fn verify_dedicated_media_copy(
        extension: &str,
        system_id: u32,
        hash: &str,
        original: &[u8],
    ) {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("media");
        fs::create_dir(&games).unwrap();
        let games = fs::canonicalize(games).unwrap();
        let source_path = games.join(format!("Source.{}", extension.to_ascii_uppercase()));
        fs::write(&source_path, original).unwrap();
        let library = Library::open(temp.path().join("library.sqlite3"))
            .await
            .unwrap();
        let listing = temp.path().join("listing.json");
        let page_game_id = 794747;
        fs::write(
            &listing,
            serde_json::json!({
                "formatVersion": 2, "systemId": system_id, "pageGameId": page_game_id,
                "sourceUrl": format!("https://retroachievements.org/game/{page_game_id}/hashes"),
                "title": "Synthetic media", "capturedAt": "2026-01-01T00:00:00Z",
                "listedHashCount": 1, "hashes": [{"md5": hash, "labels": []}],
            })
            .to_string(),
        )
        .unwrap();
        let capture = library.import_ra_capture(&listing).await.unwrap();
        library.scan(&games).await.unwrap();
        let source = library.snapshot().await.unwrap().entries.remove(0);
        let unrelated_suffix = games.join("Verified.bin");
        let refused = library
            .prepare_reviewed_dedicated_desktop_copy(
                extension,
                &source.id,
                source.sha256.clone(),
                page_game_id,
                capture.capture_sha256.clone(),
                &unrelated_suffix,
            )
            .await
            .unwrap();
        assert!(matches!(
            refused,
            RaPreparation::InvalidOutputExtension { expected } if expected == extension
        ));
        assert!(!unrelated_suffix.exists());
        let destination = games.join(format!("Verified.{extension}"));
        let RaPreparation::Prepared { copy } = library
            .prepare_reviewed_dedicated_desktop_copy(
                extension,
                &source.id,
                source.sha256.clone(),
                page_game_id,
                capture.capture_sha256,
                &destination,
            )
            .await
            .unwrap()
        else {
            panic!("Expected verified output for the complete original image");
        };
        assert_eq!(copy.ra_hash, hash);
        assert_eq!(copy.output_sha256, source.sha256);
        assert_eq!(fs::read(&destination).unwrap(), original);
        let request = || RaPreparedCopyOpenRequest {
            source_copy_id: copy.copy_id.clone(),
            source_sha256: copy.source_sha256.clone(),
            output: copy.output.clone(),
            output_sha256: copy.output_sha256.clone(),
            output_bytes: u32::try_from(copy.output_bytes).unwrap(),
            ra_hash: copy.ra_hash.clone(),
            system_id: copy.system_id,
            page_game_id,
            listing_capture_sha256: copy.listing.capture_sha256.clone(),
        };
        assert!(matches!(
            library.open_prepared_ra_copy(request()).await.unwrap(),
            RaPreparedCopyOpen::OutputChanged
        ));
        let mut changed_output = original.to_vec();
        *changed_output.last_mut().unwrap() ^= 1;
        fs::write(&destination, changed_output).unwrap();
        assert!(matches!(
            library
                .open_desktop_prepared_ra_copy(request())
                .await
                .unwrap(),
            RaPreparedCopyOpen::OutputChanged
        ));
        assert_eq!(library.snapshot().await.unwrap().entries.len(), 1);
        fs::write(&destination, original).unwrap();
        let RaPreparedCopyOpen::Opened { entry } = library
            .open_desktop_prepared_ra_copy(request())
            .await
            .unwrap()
        else {
            panic!("Expected a distinct Library copy after verifying the complete image");
        };
        assert_ne!(entry.id, source.id);
        assert_eq!(entry.sha256, source.sha256);
        assert_eq!(fs::read(&source_path).unwrap(), original);
    }

    #[tokio::test]
    async fn saves_and_opens_handheld_copies_with_the_suffix_verified_from_the_bytes() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("cartridges");
        fs::create_dir(&games).unwrap();
        let library = Library::open(temp.path().join("workspace/library.sqlite3"))
            .await
            .unwrap();
        let mut pocket = vec![0; 128];
        pocket[..28].copy_from_slice(b" LICENSED BY SNK CORPORATION");
        pocket[0x1c..0x20].copy_from_slice(&0x20_0040_u32.to_le_bytes());
        pocket[0x23] = 0x10;
        pocket[127] = 0x37;
        let mut wonderswan = vec![0; 2 * 65_536];
        wonderswan[0] = 0x50;
        let footer = wonderswan.last_chunk_mut::<16>().unwrap();
        footer[..5].copy_from_slice(&[0xea, 0, 0, 0, 0xfc]);
        footer[7] = 1;
        footer[15] = 0x37;

        for (system, input, expected, bytes, page, hash) in [
            (
                NEO_GEO_POCKET_SYSTEM_ID,
                "ngp",
                "ngc",
                pocket,
                7782,
                "4ffbb83e982490c518c16b849abd906a",
            ),
            (
                WONDERSWAN_SYSTEM_ID,
                "ws",
                "wsc",
                wonderswan,
                7784,
                "3af6f40e02941216cef3e5f220df4e92",
            ),
        ] {
            let source_name = format!("Source.{}", input.to_ascii_uppercase());
            let source_path = games.join(&source_name);
            fs::write(&source_path, &bytes).unwrap();
            let archive_name = format!("Disguised.{input}");
            let mut zip = zip::ZipWriter::new(fs::File::create(games.join(&archive_name)).unwrap());
            zip.start_file(&source_name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(&bytes).unwrap();
            zip.finish().unwrap();

            let listing = temp.path().join("listing.json");
            fs::write(
                &listing,
                serde_json::json!({
                    "formatVersion": 2, "systemId": system, "pageGameId": page,
                    "sourceUrl": format!("https://retroachievements.org/game/{page}/hashes"),
                    "title": "Synthetic cartridge", "capturedAt": "2026-01-01T00:00:00Z",
                    "listedHashCount": 1, "hashes": [{"md5": hash, "labels": []}],
                })
                .to_string(),
            )
            .unwrap();
            let capture = library.import_ra_capture(&listing).await.unwrap();
            library.scan(&games).await.unwrap();
            let entries = library.snapshot().await.unwrap().entries;
            let source = entries
                .iter()
                .find(|entry| entry.file_name == source_name)
                .unwrap();
            let archive = entries
                .iter()
                .find(|entry| entry.file_name == archive_name)
                .unwrap();
            let prepare = |entry: &crate::LibraryEntry, destination: &Path| {
                let id = entry.id.clone();
                let sha256 = entry.sha256.clone();
                let capture = capture.capture_sha256.clone();
                let destination = destination.to_owned();
                let library = &library;
                async move {
                    library
                        .prepare_reviewed_pocket_or_wonderswan_copy(
                            input,
                            &id,
                            sha256,
                            page,
                            capture,
                            &destination,
                        )
                        .await
                        .unwrap()
                }
            };
            for wrong_suffix in [input, if input == "ngp" { "ngpc" } else { "bin" }] {
                let wrong = games.join(format!("Wrong.{wrong_suffix}"));
                assert!(matches!(
                    prepare(source, &wrong).await,
                    RaPreparation::InvalidOutputExtension { expected: suffix } if suffix == expected
                ));
                assert!(!wrong.exists());
            }
            let output = games.join(format!("Verified.{expected}"));
            assert!(matches!(
                prepare(archive, &output).await,
                RaPreparation::CopyRejected {
                    reason: RaHashStatus::UnsupportedFormat
                }
            ));
            assert!(!output.exists());
            let RaPreparation::Prepared { copy } = prepare(source, &output).await else {
                panic!("The correct suffix should produce a separate verified copy");
            };
            assert_eq!(fs::read(&output).unwrap(), bytes);
            assert_eq!(fs::read(&source_path).unwrap(), bytes);
            let RaPreparedCopyOpen::Opened { entry } = library
                .open_prepared_ra_copy(RaPreparedCopyOpenRequest {
                    source_copy_id: copy.copy_id,
                    source_sha256: copy.source_sha256,
                    output: copy.output,
                    output_sha256: copy.output_sha256,
                    output_bytes: u32::try_from(copy.output_bytes).unwrap(),
                    ra_hash: copy.ra_hash,
                    system_id: copy.system_id,
                    page_game_id: copy.listing.page_game_id,
                    listing_capture_sha256: copy.listing.capture_sha256,
                })
                .await
                .unwrap()
            else {
                panic!("The byte-identical output should reopen");
            };
            assert_ne!(entry.id, source.id);
            assert_eq!(entry.sha256, source.sha256);
        }
    }

    #[tokio::test]
    async fn reopens_only_a_byte_identical_verified_famicom_disk_copy() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("disks");
        fs::create_dir(&games).unwrap();
        // Match the scanner's canonical root, a verbatim path on Windows.
        let games = fs::canonicalize(games).unwrap();
        let source_path = games.join("Source.FDS");
        let output = games.join("Verified.fds");
        let different_layout = games.join("Headerless.fds");
        let mut side = vec![0; 65_500];
        side[..15].copy_from_slice(b"\x01*NINTENDO-HVC*");
        side[65_499] = 0x81;
        let mut body = side.clone();
        side[65_499] = 0x42;
        body.extend_from_slice(&side);
        let mut original = b"FDS\x1a\x02\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00".to_vec();
        original.extend_from_slice(&body);
        fs::write(&source_path, &original).unwrap();
        let library = Library::open(temp.path().join("workspace/library.sqlite3"))
            .await
            .unwrap();
        let listing = temp.path().join("disk-listing.json");
        let hash = "883ab3c7dfcc02d19d0e428dd43f098e";
        fs::write(
            &listing,
            serde_json::json!({
                "formatVersion": 2, "systemId": FAMICOM_DISK_SYSTEM_ID, "pageGameId": 77305,
                "sourceUrl": "https://retroachievements.org/game/77305/hashes",
                "title": "Synthetic disk", "capturedAt": "2026-01-01T00:00:00Z",
                "listedHashCount": 1, "hashes": [{"md5": hash, "labels": []}],
            })
            .to_string(),
        )
        .unwrap();
        let capture = library.import_ra_capture(&listing).await.unwrap();
        library.scan(&games).await.unwrap();
        let current = library.snapshot().await.unwrap();
        let source = &current.entries[0];
        let RaPreparation::Prepared { copy } = library
            .prepare_reviewed_famicom_disk_copy(
                &source.id,
                source.sha256.clone(),
                77305,
                capture.capture_sha256,
                &output,
            )
            .await
            .unwrap()
        else {
            panic!("A checked raw disk should produce a separate verified image");
        };
        assert_eq!(copy.ra_hash, hash);
        assert_eq!(fs::read(&output).unwrap(), original);
        assert_eq!(fs::read(&source_path).unwrap(), original);
        fs::write(&different_layout, &body).unwrap();
        let request = |path, sha256, bytes| RaPreparedCopyOpenRequest {
            source_copy_id: copy.copy_id.clone(),
            source_sha256: copy.source_sha256.clone(),
            output: path,
            output_sha256: sha256,
            output_bytes: u32::try_from(bytes).unwrap(),
            ra_hash: copy.ra_hash.clone(),
            system_id: copy.system_id,
            page_game_id: copy.listing.page_game_id,
            listing_capture_sha256: copy.listing.capture_sha256.clone(),
        };
        assert!(matches!(
            library
                .open_prepared_ra_copy(request(
                    different_layout,
                    hex::encode(Sha256::digest(&body)),
                    body.len()
                ))
                .await
                .unwrap(),
            RaPreparedCopyOpen::OutputChanged
        ));
        let original_request = || {
            request(
                copy.output.clone(),
                copy.output_sha256.clone(),
                original.len(),
            )
        };
        let read_inventory = || {
            library.library_page(crate::LibraryPageRequest {
                root_id: None,
                availability: None,
                query: None,
                page_size: 20,
                cursor: None,
            })
        };
        let before = read_inventory().await.unwrap();
        let mut edited_header = original.clone();
        edited_header[5] ^= 1;
        assert_eq!(
            CartridgeSystem::FamicomDisk.hash(&edited_header).as_deref(),
            Ok(hash)
        );
        fs::write(&source_path, edited_header).unwrap();
        assert!(matches!(
            library
                .open_prepared_ra_copy(original_request())
                .await
                .unwrap(),
            RaPreparedCopyOpen::SourceChanged
        ));
        assert_eq!(read_inventory().await.unwrap().revision, before.revision);
        assert_eq!(fs::read(&output).unwrap(), original);
        fs::write(&source_path, &original).unwrap();

        fs::remove_file(&output).unwrap();
        fs::hard_link(&source_path, &output).unwrap();
        assert!(matches!(
            library
                .open_prepared_ra_copy(original_request())
                .await
                .unwrap(),
            RaPreparedCopyOpen::OutputChanged
        ));
        let after = read_inventory().await.unwrap();
        assert_eq!(after.revision, before.revision);
        assert_eq!(after.entries.len(), before.entries.len());
        assert!(
            after
                .entries
                .iter()
                .all(|entry| Path::new(&entry.path) != output)
        );
        assert_eq!(fs::read(&source_path).unwrap(), original);
        fs::remove_file(&output).unwrap();
        fs::write(&output, &original).unwrap();

        let RaPreparedCopyOpen::Opened { entry } = library
            .open_prepared_ra_copy(original_request())
            .await
            .unwrap()
        else {
            panic!("The byte-identical output should reopen");
        };
        assert_ne!(entry.id, source.id);
        assert_eq!(entry.sha256, source.sha256);
    }

    #[tokio::test]
    async fn prepares_and_reopens_verified_raw_cartridges() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("cartridges");
        fs::create_dir(&games).unwrap();
        // Match the scanner's canonical root, a verbatim path on Windows.
        let games = fs::canonicalize(games).unwrap();
        let library = Library::open(temp.path().join("workspace/library.sqlite3"))
            .await
            .unwrap();
        let mut master_system = vec![0; 0x8000];
        master_system[0] = 0x37;
        master_system[0x7ff0..0x7ff8].copy_from_slice(b"TMR SEGA");
        master_system[0x7fff] = 0x4c;
        let mut game_gear = master_system.clone();
        game_gear[0x7fff] = 0x6c;
        let mut sega_32x = vec![0; 8192];
        sega_32x[0x100..0x109].copy_from_slice(b"SEGA 32X ");
        sega_32x[0x3d4..0x3d8].copy_from_slice(&0x800_u32.to_be_bytes());
        sega_32x[0x3dc..0x3e0].copy_from_slice(&512_u32.to_be_bytes());
        sega_32x[8191] = 0x37;
        let mut sg_1000 = vec![0; 48 * 1024];
        sg_1000[0] = 0x53;
        sg_1000[48 * 1024 - 1] = 0x37;
        let mut atari_2600 = vec![0; 2048];
        atari_2600[2047] = 0x37;
        let mut atari_7800 = vec![0; 128 + 16_384];
        atari_7800[0] = 4;
        atari_7800[1..10].copy_from_slice(b"ATARI7800");
        atari_7800[49..53].copy_from_slice(&16_384_u32.to_be_bytes());
        *atari_7800.last_mut().unwrap() = 0x37;
        let mut lynx = vec![0; 64 + 8192];
        lynx[..4].copy_from_slice(b"LYNX");
        lynx[4..6].copy_from_slice(&0x100_u16.to_le_bytes());
        lynx[8..10].copy_from_slice(&1_u16.to_le_bytes());
        *lynx.last_mut().unwrap() = 0x37;
        let mut jaguar = vec![0; 0x2002];
        jaguar[0x400..0x408].copy_from_slice(&[4, 4, 4, 4, 0, 0x80, 0x20, 0]);
        jaguar[0x2000..].copy_from_slice(&[0x60, 0xfe]);
        let mut virtual_boy = vec![0; 256];
        virtual_boy[0] = 0x53;
        virtual_boy[255] = 0x37;
        let mut pokemon_mini = vec![0; 0x21d0 + 17];
        pokemon_mini[0x2100..0x2102].copy_from_slice(b"MN");
        pokemon_mini[0x21a4..0x21ac].copy_from_slice(b"NINTENDO");
        *pokemon_mini.last_mut().unwrap() = 0x37;
        for (system, extension, image, page, hash) in [
            (
                MASTER_SYSTEM_ID,
                "sms",
                master_system,
                7777,
                "db5403050c176b2fdd42bd3e866a5d3f",
            ),
            (
                GAME_GEAR_SYSTEM_ID,
                "gg",
                game_gear,
                7778,
                "b41129fe747ad9fbec7e4d3434cf9ba5",
            ),
            (
                SEGA32X_SYSTEM_ID,
                "32x",
                sega_32x,
                7779,
                "d5818f4a56dca8adf5db6c7e0f0c892e",
            ),
            (
                SG1000_SYSTEM_ID,
                "sg",
                sg_1000,
                7780,
                "90b763c7bbf9589bd38591e632aca039",
            ),
            (
                ATARI2600_SYSTEM_ID,
                "a26",
                atari_2600,
                7781,
                "2beb5fe27ab9d9a46c780205cd9e0ed5",
            ),
            (
                ATARI7800_SYSTEM_ID,
                "a78",
                atari_7800,
                7782,
                "2d1097ba543b867831ec3f5d27e77082",
            ),
            (
                ATARI_LYNX_SYSTEM_ID,
                "lnx",
                lynx,
                7783,
                "fe3e7bed36541ddb0458a75a8e923063",
            ),
            (
                ATARI_JAGUAR_SYSTEM_ID,
                "jag",
                jaguar,
                7784,
                "6c40ea77621e4d8910adcc8befd754a0",
            ),
            (
                VIRTUAL_BOY_SYSTEM_ID,
                "vb",
                virtual_boy,
                7928,
                "1b99837ba8caf204a887a40b44523c0c",
            ),
            (
                POKEMON_MINI_SYSTEM_ID,
                "min",
                pokemon_mini,
                7924,
                "dd199f2ef9317cf96dead84dcd5ccb15",
            ),
        ] {
            let source_suffix = match system {
                ATARI_JAGUAR_SYSTEM_ID => "J64".into(),
                VIRTUAL_BOY_SYSTEM_ID => "VBOY".into(),
                _ => extension.to_ascii_uppercase(),
            };
            let name = format!("Source.{source_suffix}");
            let atari = matches!(
                system,
                ATARI2600_SYSTEM_ID
                    | ATARI7800_SYSTEM_ID
                    | ATARI_LYNX_SYSTEM_ID
                    | ATARI_JAGUAR_SYSTEM_ID
            );
            fs::write(games.join(&name), &image).unwrap();
            if system == ATARI_JAGUAR_SYSTEM_ID {
                fs::write(games.join("Generic.rom"), &image).unwrap();
            }
            let disguised = format!("Archive.{extension}");
            let mut zip = zip::ZipWriter::new(fs::File::create(games.join(&disguised)).unwrap());
            zip.start_file(&name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(&image).unwrap();
            zip.finish().unwrap();
            let listing = temp.path().join(format!("capture-{page}.json"));
            fs::write(
                &listing,
                serde_json::json!({
                    "formatVersion": 2, "systemId": system, "pageGameId": page,
                    "sourceUrl": format!("https://retroachievements.org/game/{page}/hashes"),
                    "title": "Synthetic cartridge", "capturedAt": "2026-01-01T00:00:00Z",
                    "listedHashCount": 1, "hashes": [{"md5": hash, "labels": []}],
                })
                .to_string(),
            )
            .unwrap();
            let capture = library.import_ra_capture(&listing).await.unwrap();
            library.scan(&games).await.unwrap();
            let current = library.snapshot().await.unwrap();
            let archive = current
                .entries
                .iter()
                .find(|entry| entry.file_name == disguised)
                .unwrap();
            let source = current
                .entries
                .iter()
                .find(|entry| entry.file_name == name)
                .unwrap();
            let output = games.join(format!("Verified.{extension}"));
            let prepare = async |extension, use_archive| {
                let entry = if use_archive { archive } else { source };
                let source_sha256 = entry.sha256.clone();
                let capture_sha256 = capture.capture_sha256.clone();
                if atari {
                    library
                        .prepare_reviewed_atari_copy(
                            extension,
                            &entry.id,
                            source_sha256,
                            page,
                            capture_sha256,
                            &output,
                        )
                        .await
                } else if matches!(system, SEGA32X_SYSTEM_ID | SG1000_SYSTEM_ID) {
                    library
                        .prepare_reviewed_sega_32x_or_sg1000_copy(
                            extension,
                            &entry.id,
                            source_sha256,
                            page,
                            capture_sha256,
                            &output,
                        )
                        .await
                } else if matches!(system, VIRTUAL_BOY_SYSTEM_ID | POKEMON_MINI_SYSTEM_ID) {
                    library
                        .prepare_reviewed_virtual_boy_or_pokemon_mini_copy(
                            extension,
                            &entry.id,
                            source_sha256,
                            page,
                            capture_sha256,
                            &output,
                        )
                        .await
                } else {
                    library
                        .prepare_reviewed_master_system_or_game_gear_copy(
                            extension,
                            &entry.id,
                            source_sha256,
                            page,
                            capture_sha256,
                            &output,
                        )
                        .await
                }
            };
            assert!(matches!(
                prepare("nes", false).await.unwrap(),
                RaPreparation::CopyRejected {
                    reason: RaHashStatus::UnsupportedSystem
                }
            ));
            assert!(matches!(
                prepare(extension, true).await.unwrap(),
                RaPreparation::CopyRejected {
                    reason: RaHashStatus::UnsupportedFormat
                }
            ));
            assert!(!output.exists());
            let RaPreparation::Prepared { copy } = prepare(extension, false).await.unwrap() else {
                panic!("The supported raw cartridge should prepare a verified copy");
            };
            assert_eq!(copy.ra_hash, hash);
            assert_eq!(fs::read(&output).unwrap(), image);
            assert!(matches!(
                prepare(extension, false).await.unwrap(),
                RaPreparation::OutputExists { .. }
            ));
            let open_request = || RaPreparedCopyOpenRequest {
                source_copy_id: copy.copy_id.clone(),
                source_sha256: copy.source_sha256.clone(),
                output: copy.output.clone(),
                output_sha256: copy.output_sha256.clone(),
                output_bytes: u32::try_from(copy.output_bytes).unwrap(),
                ra_hash: copy.ra_hash.clone(),
                system_id: copy.system_id,
                page_game_id: copy.listing.page_game_id,
                listing_capture_sha256: copy.listing.capture_sha256.clone(),
            };
            let read_inventory = || {
                library.library_page(crate::LibraryPageRequest {
                    root_id: None,
                    availability: None,
                    query: None,
                    page_size: 50,
                    cursor: None,
                })
            };
            let before = read_inventory().await.unwrap();
            if matches!(system, VIRTUAL_BOY_SYSTEM_ID | POKEMON_MINI_SYSTEM_ID) {
                assert!(matches!(
                    library.open_prepared_ra_copy(open_request()).await.unwrap(),
                    RaPreparedCopyOpen::OutputChanged
                ));
                assert_eq!(before.revision, read_inventory().await.unwrap().revision);
            }
            let source_path = games.join(&name);
            let mut changed = image.clone();
            let header_offset = match system {
                ATARI7800_SYSTEM_ID => Some(17),
                ATARI_LYNX_SYSTEM_ID => Some(10),
                _ => None,
            };
            changed[header_offset.unwrap_or(1)] ^= 1;
            if header_offset.is_some() {
                let cartridge = CartridgeSystem::for_system(system).unwrap();
                assert_eq!(cartridge.hash(&changed).as_deref(), Ok(hash));
            }
            fs::write(&source_path, changed).unwrap();
            assert!(matches!(
                library
                    .open_desktop_prepared_ra_copy(open_request())
                    .await
                    .unwrap(),
                RaPreparedCopyOpen::SourceChanged
            ));
            assert_eq!(before.revision, read_inventory().await.unwrap().revision);
            assert_eq!(fs::read(&output).unwrap(), image);
            fs::write(&source_path, &image).unwrap();

            if system == ATARI_JAGUAR_SYSTEM_ID {
                let generic = before
                    .entries
                    .iter()
                    .find(|entry| entry.file_name == "Generic.rom")
                    .unwrap();
                assert_eq!(generic.sha256, source.sha256);
                assert!(matches!(
                    library
                        .open_desktop_prepared_ra_copy(RaPreparedCopyOpenRequest {
                            source_copy_id: generic.id.clone(),
                            ..open_request()
                        })
                        .await
                        .unwrap(),
                    RaPreparedCopyOpen::SourceChanged
                ));
                assert_eq!(before.revision, read_inventory().await.unwrap().revision);
            }
            fs::remove_file(&output).unwrap();
            fs::hard_link(&source_path, &output).unwrap();
            assert!(matches!(
                library
                    .open_desktop_prepared_ra_copy(open_request())
                    .await
                    .unwrap(),
                RaPreparedCopyOpen::OutputChanged
            ));
            let after = read_inventory().await.unwrap();
            assert_eq!(before.revision, after.revision);
            assert_eq!(before.entries.len(), after.entries.len());
            assert!(
                after
                    .entries
                    .iter()
                    .all(|entry| Path::new(&entry.path) != output)
            );
            assert_eq!(fs::read(&output).unwrap(), image);
            assert_eq!(fs::read(&source_path).unwrap(), image);
            fs::remove_file(&output).unwrap();
            fs::write(&output, &image).unwrap();
            let RaPreparedCopyOpen::Opened { entry } = library
                .open_desktop_prepared_ra_copy(open_request())
                .await
                .unwrap()
            else {
                panic!("The verified output should open as a separate copy");
            };
            assert_ne!(entry.id, source.id);
            assert_eq!(entry.sha256, source.sha256);
            assert_eq!(fs::read(games.join(name)).unwrap(), image);
        }
    }

    #[cfg(feature = "ra-web-api")]
    #[tokio::test]
    async fn recorded_catalog_copy_preserves_inventory_during_scans_and_route_changes() {
        use crate::{RaLocalNesPatchFormat, RaPreparedCopyRecovery, RaPreparedCopyRecoveryInput};

        let work = tempfile::tempdir().unwrap();
        let games = work.path().join("games");
        fs::create_dir(&games).unwrap();
        let mut input = vec![0_u8; 16 + 16_384];
        input[..5].copy_from_slice(b"NES\x1a\x01");
        let source = games.join("original.nes");
        fs::write(&source, &input).unwrap();
        let adjacent_save = games.join("original.srm");
        fs::write(&adjacent_save, b"original save").unwrap();

        let mut target = input.clone();
        target[16] = 42;
        let target_hash = rabbitden_rcheevos::hash_ines(&target).unwrap();
        let mut archive = zip::ZipWriter::new_stream(Vec::new());
        archive
            .start_file("checked.bps", zip::write::SimpleFileOptions::default())
            .unwrap();
        archive.write_all(&literal_bps(&input, &target)).unwrap();
        let archive = archive.finish().unwrap().into_inner();

        let library = Library::open(work.path().join("workspace/library.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let entry = library
            .snapshot()
            .await
            .unwrap()
            .entries
            .into_iter()
            .find(|entry| entry.file_name == "original.nes")
            .unwrap();
        let listing = work.path().join("listing.json");
        let mut capture = serde_json::json!({
            "formatVersion": 2, "systemId": 7, "pageGameId": 99,
            "sourceUrl": "https://retroachievements.org/game/99/hashes",
            "title": "Synthetic cartridge", "capturedAt": "2026-01-01T00:00:00Z",
            "listedHashCount": 1,
            "hashes": [{"md5": target_hash, "labels": [], "patchUrl":
                "https://raw.githubusercontent.com/RetroAchievements/RAPatches/main/NES/recorded.zip"}]
        });
        fs::write(&listing, serde_json::to_vec(&capture).unwrap()).unwrap();
        let saved = library.import_ra_capture(&listing).await.unwrap();
        let reference = library
            .preparation_patch_reference(7, 99, &target_hash)
            .await
            .unwrap()
            .unwrap();
        let output = games.join("prepared.nes");
        let result = library
            .prepare_resolved_catalog_patch(
                CatalogPreparation {
                    copy_id: &entry.id,
                    source_sha256: Some(&entry.sha256),
                    cartridge: CartridgeSystem::Nes,
                    listing: ListingSelection {
                        capture_sha256: Some(saved.capture_sha256.clone()),
                        receipt: ReceiptRetention::InsideSourceRoot,
                        ..ListingSelection::current(7, 99)
                    },
                    recovery: None,
                },
                reference,
                &output,
                |_| async { Ok(Zeroizing::new(archive.clone())) },
            )
            .await
            .unwrap();
        let RaPreparation::Prepared { copy } = &result else {
            panic!("Expected a recorded catalog preparation");
        };
        assert_eq!(fs::read(&copy.output).unwrap(), target);
        let history = library
            .prepared_copy_history(&entry.id, None)
            .await
            .unwrap();
        assert_eq!(
            history.copies[0].recovery,
            Some(RaPreparedCopyRecovery::CatalogBps)
        );

        let exported = work.path().join("prepared.json");
        fs::write(&exported, serde_json::to_vec(&result).unwrap()).unwrap();
        fs::remove_file(&copy.output).unwrap();
        let output = copy.output.to_str().unwrap();
        assert!(matches!(
            library
                .open_saved_prepared_copy(&entry.id, &entry.sha256, output)
                .await
                .unwrap(),
            RaPreparedCopyOpen::OutputMissing
        ));
        assert!(matches!(
            library
                .rebuild_prepared_copy(
                    &exported,
                    RaPreparedCopyRecoveryInput::LocalNes {
                        format: RaLocalNesPatchFormat::Bps,
                        patch: work.path().join("not-the-catalog.bps"),
                    }
                )
                .await,
            Err(Error::InvalidStoredValue(_))
        ));

        let fingerprint: String = sqlx::query_scalar(
            "SELECT receipt_sha256 FROM prepared_copy_receipts WHERE source_copy_id = ?",
        )
        .bind(&entry.id)
        .fetch_one(&library.pool)
        .await
        .unwrap();
        let recover = async |workspace_rebuild: bool| {
            let placement = if workspace_rebuild {
                let mut read = library.pool.acquire().await.unwrap();
                Some(
                    crate::store::ra_identity::receipt::RecordedPlacement::find(
                        &mut read,
                        &entry.id,
                        &copy.output,
                        &fingerprint,
                    )
                    .await
                    .unwrap()
                    .unwrap(),
                )
            } else {
                None
            };
            let recovery = PreparationRecovery::from_receipt(
                &serde_json::to_value(&result).unwrap(),
                &copy.output,
                placement,
            )
            .unwrap();
            let reference = library
                .preparation_patch_reference(7, 99, &target_hash)
                .await
                .unwrap()
                .unwrap();
            library
                .prepare_resolved_catalog_patch(
                    CatalogPreparation {
                        copy_id: &entry.id,
                        source_sha256: None,
                        cartridge: CartridgeSystem::Nes,
                        listing: ListingSelection::current(7, 99),
                        recovery: Some(recovery),
                    },
                    reference,
                    &copy.output,
                    |_| async {
                        assert!(
                            workspace_rebuild,
                            "A changed batch capture must stop before download"
                        );
                        Ok(Zeroizing::new(archive.clone()))
                    },
                )
                .await
        };

        capture["capturedAt"] = "2026-01-02T00:00:00Z".into();
        fs::write(&listing, serde_json::to_vec(&capture).unwrap()).unwrap();
        let recaptured = library.import_ra_capture(&listing).await.unwrap();
        assert_ne!(recaptured.capture_sha256, saved.capture_sha256);
        let revision = library.library_overview().await.unwrap().revision;

        assert!(matches!(
            recover(false).await.unwrap(),
            RaPreparation::PatchReferenceChanged
        ));

        let scan = try_claim_scan(&library.database_path).unwrap().unwrap();
        let rebuild = recover(true).await;
        drop(scan);
        assert!(matches!(rebuild, Err(Error::ScanInProgress)), "{rebuild:?}");
        assert!(!copy.output.exists());
        assert_eq!(fs::read_dir(&games).unwrap().count(), 2);
        assert_eq!(library.library_overview().await.unwrap().revision, revision);

        assert!(matches!(
            recover(true).await.unwrap(),
            RaPreparation::Prepared { .. }
        ));
        assert_eq!(fs::read(&copy.output).unwrap(), target);
        assert_eq!(library.library_overview().await.unwrap().revision, revision);
        fs::remove_file(&copy.output).unwrap();

        capture["capturedAt"] = "2026-01-03T00:00:00Z".into();
        capture["hashes"][0]["patchUrl"] =
            "https://raw.githubusercontent.com/RetroAchievements/RAPatches/main/NES/replacement.zip".into();
        fs::write(&listing, serde_json::to_vec(&capture).unwrap()).unwrap();
        library.import_ra_capture(&listing).await.unwrap();
        let revision = library.library_overview().await.unwrap().revision;
        assert!(matches!(
            library
                .rebuild_saved_prepared_copy(
                    &entry.id,
                    &entry.sha256,
                    output,
                    RaPreparedCopyRecoveryInput::CatalogBps,
                )
                .await
                .unwrap(),
            RaPreparation::PatchReferenceChanged
        ));
        assert!(matches!(
            library
                .rebuild_prepared_copy(&exported, RaPreparedCopyRecoveryInput::CatalogBps)
                .await
                .unwrap(),
            RaPreparation::PatchReferenceChanged
        ));
        assert!(!copy.output.exists());
        assert_eq!(library.library_overview().await.unwrap().revision, revision);
        assert_eq!(fs::read(source).unwrap(), input);
        assert_eq!(fs::read(adjacent_save).unwrap(), b"original save");
    }

    #[cfg(feature = "ra-web-api")]
    #[tokio::test]
    async fn catalog_patch_requires_the_selected_hash_even_when_another_hash_matches_the_game() {
        use crate::ra_web_api::{RaPublicClient, loopback_archive_exchange};

        let work = tempfile::tempdir().unwrap();
        let games = work.path().join("games");
        fs::create_dir(&games).unwrap();
        let mut input = vec![0_u8; 16 + 16_384];
        input[..4].copy_from_slice(b"NES\x1a");
        input[4] = 1;
        let mut target = input.clone();
        target[16] = 42;
        let mut another = input.clone();
        another[16] = 12;
        let target_hash = rabbitden_rcheevos::hash_ines(&target).unwrap();
        let another_hash = rabbitden_rcheevos::hash_ines(&another).unwrap();
        let mut gzip = GzEncoder::new(Vec::new(), Compression::fast());
        gzip.write_all(&input).unwrap();
        let source_bytes = gzip.finish().unwrap();
        let source = games.join("game.gz");
        fs::write(&source, &source_bytes).unwrap();
        let library = Library::open(work.path().join("workspace/library.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let copy_id = library.snapshot().await.unwrap().entries[0].id.clone();
        let listing_path = work.path().join("listing.json");
        let public_url =
            "https://raw.githubusercontent.com/RetroAchievements/RAPatches/main/NES/public.zip";
        let mut listing = serde_json::json!({
            "formatVersion": 2, "systemId": 7, "pageGameId": 99,
            "sourceUrl": "https://retroachievements.org/game/99/hashes",
            "title": "Synthetic cartridge", "capturedAt": "2026-01-01T00:00:00Z",
            "listedHashCount": 2,
            "hashes": [
                {"md5": target_hash, "labels": ["selected"], "patchUrl": public_url},
                {"md5": another_hash, "labels": ["another"]}
            ]
        });
        fs::write(&listing_path, serde_json::to_vec(&listing).unwrap()).unwrap();
        let public_capture = library.import_ra_capture(&listing_path).await.unwrap();
        let source_sha256 = library.snapshot().await.unwrap().entries[0].sha256.clone();
        let RaCatalogPatchReviewResult::Ready {
            review,
            patch_listing: crate::RaPatchListing::SupportedGameHashes,
            ..
        } = library
            .review_catalog_patch(&copy_id, &source_sha256, 7, 99, None)
            .await
            .unwrap()
        else {
            panic!("Expected a review from the public listing");
        };
        assert_eq!(review.target_ra_hash, target_hash);
        assert_eq!(review.patch_capture_sha256, public_capture.capture_sha256);

        let archive_for_name = |target: &[u8], name| {
            let mut writer = zip::ZipWriter::new_stream(Vec::new());
            writer
                .start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(&literal_bps(&input, target)).unwrap();
            writer.finish().unwrap().into_inner()
        };
        let archive_for = |target: &[u8]| archive_for_name(target, "nested/fixture.bps");
        let mut invalid_listing = listing.clone();
        invalid_listing["hashes"][0]["patchUrl"] = "https://example.invalid/patch.zip".into();
        invalid_listing["capturedAt"] = "2026-01-02T00:00:00Z".into();
        fs::write(&listing_path, serde_json::to_vec(&invalid_listing).unwrap()).unwrap();
        assert!(library.import_ra_capture(&listing_path).await.is_err());

        let public_parent = work.path().join("public-output");
        fs::create_dir(&public_parent).unwrap();
        let public_output = public_parent.join("public.nes");
        let public_archive = archive_for(&target);
        let prepared = library
            .prepare_catalog_patch_with(&copy_id, 7, 99, &public_output, None, |selected_url| {
                assert_eq!(selected_url, public_url);
                async { Ok(Zeroizing::new(public_archive.clone())) }
            })
            .await
            .unwrap();
        let mut recovery_receipt = serde_json::to_value(&prepared).unwrap();
        recovery_receipt["copy"]["patch"]["catalog"]["source"]["capturedAt"] =
            "2025-12-31T00:00:00Z".into();
        let RaPreparation::Prepared { copy } = prepared else {
            panic!("Expected a cartridge from the public listing");
        };
        let public_route = copy.patch.unwrap().catalog.unwrap();
        assert_eq!(public_route.target_ra_hash, target_hash);
        assert_eq!(public_route.source.source_url, public_capture.source_url);
        assert_eq!(
            public_route.source.capture_sha256,
            public_capture.capture_sha256
        );
        assert_eq!(fs::read(&public_output).unwrap(), target);
        assert_eq!(fs::read(&source).unwrap(), source_bytes);
        fs::remove_file(&public_output).unwrap();
        let recovery = || {
            PreparationRecovery::from_receipt(
                &recovery_receipt,
                Path::new(recovery_receipt["copy"]["output"].as_str().unwrap()),
                None,
            )
            .unwrap()
        };
        let recover = |archive, recovery| async {
            let reference = library
                .preparation_patch_reference(7, 99, &target_hash)
                .await
                .unwrap()
                .unwrap();
            library
                .prepare_resolved_catalog_patch(
                    CatalogPreparation {
                        copy_id: &copy_id,
                        source_sha256: None,
                        cartridge: CartridgeSystem::Nes,
                        listing: ListingSelection::current(7, 99),
                        recovery: Some(recovery),
                    },
                    reference,
                    &public_output,
                    |_| async { Ok(Zeroizing::new(archive)) },
                )
                .await
        };
        let repacked_archive = archive_for_name(&target, "repacked/fixture.bps");
        assert!(matches!(
            recover(repacked_archive, recovery()).await.unwrap(),
            RaPreparation::PatchRejected { .. }
        ));
        assert!(!public_output.exists());
        #[cfg(unix)]
        {
            let bound_destination = recovery();
            let moved = work.path().join("previous-parent");
            fs::rename(&public_parent, &moved).unwrap();
            fs::create_dir(&public_parent).unwrap();
            assert!(matches!(
                recover(public_archive.clone(), bound_destination).await,
                Err(Error::RootBindingChanged)
            ));
            assert!(fs::read_dir(&public_parent).unwrap().next().is_none());
            assert!(fs::read_dir(&moved).unwrap().next().is_none());
            fs::remove_dir(&public_parent).unwrap();
            fs::rename(&moved, &public_parent).unwrap();
        }
        assert!(matches!(
            recover(public_archive.clone(), recovery()).await.unwrap(),
            RaPreparation::Prepared { .. }
        ));
        assert_eq!(fs::read(&public_output).unwrap(), target);
        assert_eq!(fs::read(&source).unwrap(), source_bytes);

        listing["capturedAt"] = "2026-01-02T00:00:00Z".into();
        listing["hashes"][0]["patchUrl"] =
            "https://raw.githubusercontent.com/RetroAchievements/RAPatches/main/NES/new.zip".into();
        fs::write(&listing_path, serde_json::to_vec(&listing).unwrap()).unwrap();
        let stale_output = work.path().join("stale.nes");
        assert!(matches!(
            library
                .prepare_catalog_patch_with(
                    &copy_id,
                    7,
                    99,
                    &stale_output,
                    Some(&target_hash),
                    |selected_url| {
                        assert_eq!(selected_url, public_url);
                        async {
                            library.import_ra_capture(&listing_path).await.unwrap();
                            Ok(Zeroizing::new(public_archive.clone()))
                        }
                    }
                )
                .await
                .unwrap(),
            RaPreparation::PatchReferenceChanged
        ));
        assert!(!stale_output.exists());
        assert!(matches!(
            library
                .prepare_reviewed_catalog_patch(*review, &stale_output)
                .await
                .unwrap(),
            RaPreparation::PatchReferenceChanged
        ));
        assert!(!stale_output.exists());

        let capture_path = work.path().join("files.json");
        let download_path = "/RetroAchievements/RAPatches/main/NES/fixture.zip";
        let url = format!("https://raw.githubusercontent.com{download_path}");
        let capture = serde_json::json!({
            "formatVersion": 1, "gameId": 99,
            "sourceUrl": "https://retroachievements.org/API/API_GetGameHashes.php?i=99",
            "statusCode": 200, "receivedCount": 1, "capturedAt": "2026-01-01T00:00:00Z",
            "response": { "Results": [{
                "MD5": target_hash, "Name": "Selected", "Labels": [], "PatchUrl": url
            }] }
        });
        fs::write(&capture_path, serde_json::to_vec(&capture).unwrap()).unwrap();
        let imported = library
            .import_ra_supported_files(&capture_path)
            .await
            .unwrap();
        assert!(matches!(
            library.review_catalog_patch(&copy_id, &source_sha256, 7, 99, None).await.unwrap(),
            RaCatalogPatchReviewResult::Ready {
                patch_listing: crate::RaPatchListing::SupportedGameFiles,
                patch_source,
                ..
            } if patch_source.source_kind == crate::RaCatalogSourceKind::OfflineCapture
        ));
        let output = work.path().join("patched.nes");
        assert!(matches!(
            library
                .prepare_catalog_patch_with(
                    &copy_id,
                    7,
                    99,
                    &output,
                    Some(&another_hash),
                    |_| async { panic!("A hash without a qualified link started a request") }
                )
                .await
                .unwrap(),
            RaPreparation::PatchNotListed
        ));
        assert!(matches!(
            library
                .prepare_catalog_patch_with(
                    &copy_id,
                    7,
                    99,
                    &output,
                    Some(&target_hash),
                    |_| async { Err(RaPatchTransferFailure::NotFound) }
                )
                .await
                .unwrap(),
            RaPreparation::PatchDownloadFailed {
                reason: RaPatchTransferFailure::NotFound
            }
        ));
        assert!(matches!(
            library.prepare_catalog_patch_with(&copy_id, 7, 99, &output, None, |_| async {
                Ok(Zeroizing::new(archive_for(&another)))
            }).await.unwrap(),
            RaPreparation::PatchTargetMismatch { expected, actual }
                if expected == target_hash && actual == another_hash
        ));
        assert!(!output.exists());

        let archive = archive_for(&target);
        let headers = format!("Content-Length: {}\r\n", archive.len());
        let client = RaPublicClient::loopback_fixture_client().unwrap();
        let prepared = library
            .prepare_catalog_patch_with(&copy_id, 7, 99, &output, None, |selected_url| {
                assert_eq!(selected_url, url);
                loopback_archive_exchange(download_path, "200 OK", &headers, &archive, |base| {
                    let client = &client;
                    async move {
                        client
                            .get(
                                &format!("{base}{download_path}"),
                                super::super::MAX_BPS_PATCH_BYTES,
                            )
                            .await
                    }
                })
            })
            .await
            .unwrap();
        let RaPreparation::Prepared { copy } = prepared else {
            panic!("Expected a prepared cartridge");
        };
        let patch = copy.patch.unwrap();
        let catalog = patch.catalog.unwrap();
        assert_eq!(catalog.target_ra_hash, target_hash);
        assert_eq!(catalog.download_url, url);
        assert_eq!(
            catalog.source.capture_sha256,
            imported.source.capture_sha256
        );
        assert_eq!(
            patch.archive_sha256,
            Some(hex::encode(Sha256::digest(&archive)))
        );
        assert_eq!(fs::read(&output).unwrap(), target);
        assert_eq!(fs::read(&source).unwrap(), source_bytes);
        assert!(matches!(
            library
                .prepare_catalog_patch_with(
                    &copy_id,
                    7,
                    99,
                    &output,
                    Some(&target_hash),
                    |_| async { panic!("An occupied destination started a request") }
                )
                .await
                .unwrap(),
            RaPreparation::OutputExists { .. }
        ));
        let changed_output = work.path().join("changed.nes");
        fs::remove_file(&source).unwrap();
        assert!(matches!(
            library.prepare_catalog_patch_with(
                &copy_id, 7, 99, &changed_output, Some(&target_hash), |_| async {
                    panic!("A source deleted after scanning started a request")
                }
            ).await,
            Err(Error::ScanSource { source, .. }) if source.kind() == io::ErrorKind::NotFound
        ));
        assert!(!changed_output.exists());
        fs::write(&source, &source_bytes).unwrap();
        assert!(matches!(
            library
                .prepare_catalog_patch_with(
                    &copy_id,
                    7,
                    99,
                    &changed_output,
                    Some(&target_hash),
                    |_| async {
                        fs::write(&source, [source_bytes.as_slice(), b"changed"].concat()).unwrap();
                        library.scan(&games).await.unwrap();
                        Ok(Zeroizing::new(archive.clone()))
                    }
                )
                .await
                .unwrap(),
            RaPreparation::CopyRejected {
                reason: RaHashStatus::CopyChanged
            }
        ));
        assert!(!changed_output.exists());
        fs::write(&source, &source_bytes).unwrap();
        library.scan(&games).await.unwrap();
        let mut changed_capture = capture;
        changed_capture["capturedAt"] = "2026-01-02T00:00:00Z".into();
        changed_capture["response"]["Results"][0]["PatchUrl"] = serde_json::Value::Null;
        fs::write(&capture_path, serde_json::to_vec(&changed_capture).unwrap()).unwrap();
        assert!(matches!(
            library
                .prepare_catalog_patch_with(
                    &copy_id,
                    7,
                    99,
                    &changed_output,
                    Some(&target_hash),
                    |_| async {
                        library
                            .import_ra_supported_files(&capture_path)
                            .await
                            .unwrap();
                        Ok(Zeroizing::new(archive))
                    }
                )
                .await
                .unwrap(),
            RaPreparation::PatchReferenceChanged
        ));
        assert!(!changed_output.exists());
        assert!(matches!(
            library
                .prepare_catalog_patch_with(&copy_id, 7, 99, &changed_output, None, |_| async {
                    panic!("An unlisted game patch started a request")
                })
                .await
                .unwrap(),
            RaPreparation::PatchNotListed
        ));
        changed_capture["capturedAt"] = "2026-01-03T00:00:00Z".into();
        changed_capture["receivedCount"] = 2.into();
        changed_capture["response"]["Results"] = serde_json::json!([
            {"MD5": target_hash, "Name": "First", "Labels": [], "PatchUrl": url},
            {"MD5": another_hash, "Name": "Second", "Labels": [], "PatchUrl": "https://raw.githubusercontent.com/RetroAchievements/RAPatches/main/NES/other.7z"}
        ]);
        fs::write(&capture_path, serde_json::to_vec(&changed_capture).unwrap()).unwrap();
        library
            .import_ra_supported_files(&capture_path)
            .await
            .unwrap();
        let mut expected_targets = vec![target_hash.clone(), another_hash];
        expected_targets.sort();
        assert!(matches!(
            library
                .review_catalog_patch(&copy_id, &source_sha256, 7, 99, None)
                .await
                .unwrap(),
            RaCatalogPatchReviewResult::PatchSelectionRequired { target_ra_hashes }
                if target_ra_hashes == expected_targets
        ));
        let RaCatalogPatchReviewResult::Ready { review, .. } = library
            .review_catalog_patch(
                &copy_id,
                &source_sha256,
                7,
                99,
                Some(&target_hash.to_ascii_uppercase()),
            )
            .await
            .unwrap()
        else {
            panic!("Expected the selected current target to review without downloading");
        };
        assert_eq!(review.target_ra_hash, target_hash);
        assert_eq!(review.download_url, url);
        assert!(matches!(
            library
                .review_catalog_patch(&copy_id, &source_sha256, 7, 99, Some(&"0".repeat(32)))
                .await
                .unwrap(),
            RaCatalogPatchReviewResult::PatchTargetUnavailable
        ));
        assert!(matches!(
            library
                .review_catalog_patch(&copy_id, &"0".repeat(64), 7, 99, Some(&target_hash))
                .await
                .unwrap(),
            RaCatalogPatchReviewResult::CopyRejected {
                reason: RaHashStatus::CopyChanged
            }
        ));
        assert!(!changed_output.exists());
        assert!(matches!(
            library.prepare_catalog_patch_with(&copy_id, 7, 99, &changed_output, None, |_| async {
                panic!("An ambiguous patch started a request")
            }).await.unwrap(),
            RaPreparation::PatchSelectionRequired { target_ra_hashes } if target_ra_hashes == expected_targets
        ));
        assert!(matches!(
            library
                .prepare_catalog_patch_with(
                    &copy_id,
                    7,
                    99,
                    &changed_output,
                    Some(&target_hash),
                    |selected_url| {
                        assert_eq!(selected_url, url);
                        async { Err(RaPatchTransferFailure::NotFound) }
                    },
                )
                .await
                .unwrap(),
            RaPreparation::PatchDownloadFailed {
                reason: RaPatchTransferFailure::NotFound
            }
        ));
        assert!(!changed_output.exists());

        let mut refreshed = listing;
        refreshed["capturedAt"] = "2026-01-04T00:00:00Z".into();
        refreshed["listedHashCount"] = 1.into();
        refreshed["hashes"] = serde_json::json!([{"md5": target_hash, "labels": []}]);
        fs::write(&listing_path, serde_json::to_vec(&refreshed).unwrap()).unwrap();
        library.import_ra_capture(&listing_path).await.unwrap();
        let prepared = library
            .prepare_catalog_patch_with(&copy_id, 7, 99, &changed_output, None, |selected_url| {
                assert_eq!(selected_url, url);
                async { Ok(Zeroizing::new(archive_for(&target))) }
            })
            .await
            .unwrap();
        let RaPreparation::Prepared { copy } = prepared else {
            panic!("Expected the only matching patch to be prepared");
        };
        assert_eq!(copy.ra_hash, target_hash);
        assert_eq!(
            copy.patch.unwrap().catalog.unwrap().target_ra_hash,
            target_hash
        );
        assert_eq!(fs::read(&changed_output).unwrap(), target);
        assert_eq!(fs::read(&source).unwrap(), source_bytes);

        refreshed["capturedAt"] = "2026-01-05T00:00:00Z".into();
        refreshed["hashes"] =
            serde_json::json!([{"md5": "00000000000000000000000000000000", "labels": []}]);
        fs::write(&listing_path, serde_json::to_vec(&refreshed).unwrap()).unwrap();
        library.import_ra_capture(&listing_path).await.unwrap();
        let unresolved = work.path().join("unresolved.nes");
        assert!(matches!(
            library.prepare_catalog_patch_with(&copy_id, 7, 99, &unresolved, None, |_| async {
                panic!("A patch without a unique listing triggered a download")
            }).await.unwrap(),
            RaPreparation::PatchListingsUnverified { target_ra_hashes } if target_ra_hashes == expected_targets
        ));
        assert!(!unresolved.exists());
    }

    #[tokio::test]
    async fn local_nes_patches_verify_the_unpacked_input_and_listed_result() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        fs::create_dir(&games).unwrap();
        // Match the scanner's canonical root, a verbatim path on Windows.
        let games = fs::canonicalize(games).unwrap();
        let mut input = vec![0_u8; 16 + 16_384];
        input[..4].copy_from_slice(b"NES\x1a");
        input[4] = 1;
        let mut target = input.clone();
        target[16] = 42;
        let mut gzip = GzEncoder::new(Vec::new(), Compression::fast());
        gzip.write_all(&input).unwrap();
        let archive = gzip.finish().unwrap();
        let source = games.join("game.gz");
        fs::write(&source, &archive).unwrap();
        let library = Library::open(temp.path().join("workspace/library.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let copy_id = library.snapshot().await.unwrap().entries[0].id.clone();
        let output = temp.path().join("patched.nes");
        let patch_path = temp.path().join("local.bps");
        let patch = literal_bps(&input, &target);
        fs::write(&patch_path, &patch).unwrap();

        let input_hash = rabbitden_rcheevos::hash_ines(&input).unwrap();
        let target_hash = rabbitden_rcheevos::hash_ines(&target).unwrap();
        let capture = temp.path().join("listing.json");
        let mut listing = serde_json::json!({
            "formatVersion": 1,
            "systemId": 7,
            "pageGameId": 99,
            "sourceUrl": "https://retroachievements.org/game/99/hashes",
            "title": "Synthetic cartridge",
            "capturedAt": "2026-01-01T00:00:00Z",
            "listedHashCount": 1,
            "hashes": [{ "md5": input_hash, "labels": ["synthetic"] }]
        });
        fs::write(&capture, serde_json::to_vec(&listing).unwrap()).unwrap();
        library.import_ra_capture(&capture).await.unwrap();
        assert!(matches!(
            library.prepare_ra_copy_with_bps(&copy_id, 7, 99, &output, &patch_path).await.unwrap(),
            RaPreparation::ListingUnverified { ra_hash } if ra_hash == target_hash
        ));
        assert!(!output.exists());

        listing["capturedAt"] = "2026-01-02T00:00:00Z".into();
        listing["hashes"][0]["md5"] = target_hash.clone().into();
        fs::write(&capture, serde_json::to_vec(&listing).unwrap()).unwrap();
        library.import_ra_capture(&capture).await.unwrap();
        let mut wrong_input = input.clone();
        wrong_input[16] = 43;
        fs::write(&patch_path, literal_bps(&wrong_input, &target)).unwrap();
        assert!(matches!(
            library
                .prepare_ra_copy_with_bps(&copy_id, 7, 99, &output, &patch_path)
                .await
                .unwrap(),
            RaPreparation::PatchRejected { .. }
        ));
        assert!(!output.exists());

        fs::write(&patch_path, &patch).unwrap();
        let RaPreparation::Prepared { copy } = library
            .prepare_ra_copy_with_bps(&copy_id, 7, 99, &output, &patch_path)
            .await
            .unwrap()
        else {
            panic!("Expected a prepared file");
        };
        let receipt = copy.patch.unwrap();
        assert_eq!(receipt.input_ra_hash, input_hash);
        assert_eq!(receipt.patch_sha256, hex::encode(Sha256::digest(&patch)));
        assert!(receipt.archive_sha256.is_none());
        assert_eq!(copy.ra_hash, target_hash);
        assert_eq!(fs::read(output).unwrap(), target);

        let descriptor_zip = |names: &[&str]| {
            let mut zip = zip::ZipWriter::new_stream(Vec::new());
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            for name in names {
                zip.start_file(*name, options).unwrap();
                zip.write_all(&patch).unwrap();
            }
            zip.finish().unwrap().into_inner()
        };
        let patch_archive = descriptor_zip(&["nested/game.BPS"]);
        let patch_archive_path = temp.path().join("patch.zip");
        fs::write(&patch_archive_path, &patch_archive).unwrap();
        let output = temp.path().join("archived-patch.nes");
        let RaPreparation::Prepared { copy } = library
            .prepare_ra_copy_with_bps(&copy_id, 7, 99, &output, &patch_archive_path)
            .await
            .unwrap()
        else {
            panic!("Expected a prepared file from an archived patch");
        };
        let archived_receipt = copy.patch.unwrap();
        assert_eq!(archived_receipt.patch_sha256, receipt.patch_sha256);
        assert_eq!(
            archived_receipt.archive_sha256,
            Some(hex::encode(Sha256::digest(&patch_archive)))
        );
        assert_eq!(fs::read(output).unwrap(), target);
        assert_eq!(fs::read(&patch_archive_path).unwrap(), patch_archive);

        fs::write(
            &patch_archive_path,
            descriptor_zip(&["first.bps", "second.bps"]),
        )
        .unwrap();
        let refused_output = temp.path().join("ambiguous.nes");
        assert!(matches!(
            library
                .prepare_ra_copy_with_bps(&copy_id, 7, 99, &refused_output, &patch_archive_path)
                .await
                .unwrap(),
            RaPreparation::PatchRejected { .. }
        ));
        assert!(!refused_output.exists());

        let reviewed_output = games.join("reviewed.nes");
        let source_sha256 = hex::encode(Sha256::digest(&archive));
        let review_patch =
            || library.review_nes_patch(&copy_id, &source_sha256, 99, &patch_path, None);
        let RaNesPatchResult::Ready { review } = review_patch().await.unwrap() else {
            panic!("Expected a matching review before publishing");
        };
        assert_eq!(review.ra_hash, target_hash);
        assert_eq!(review.output_sha256, hex::encode(Sha256::digest(&target)));
        assert!(!reviewed_output.exists());

        listing["capturedAt"] = "2026-01-03T00:00:00Z".into();
        fs::write(&capture, serde_json::to_vec(&listing).unwrap()).unwrap();
        library.import_ra_capture(&capture).await.unwrap();
        assert!(matches!(
            library
                .save_reviewed_nes_patch(review, &patch_path, &reviewed_output)
                .await
                .unwrap(),
            RaNesPatchResult::ReviewChanged
        ));
        assert!(!reviewed_output.exists());

        let RaNesPatchResult::Ready { review } = review_patch().await.unwrap() else {
            panic!("Expected a matching review for the refreshed listing");
        };
        let RaNesPatchResult::Saved {
            copy,
            open_request: Some(open_request),
            ..
        } = library
            .save_reviewed_nes_patch(review, &patch_path, &reviewed_output)
            .await
            .unwrap()
        else {
            panic!("Expected a verified opening request for the saved file");
        };
        assert_eq!(copy.source_sha256, source_sha256);
        assert_eq!(copy.output, reviewed_output);
        assert_eq!(copy.output_sha256, open_request.output_sha256);
        assert_eq!(
            copy.listing.capture_sha256,
            open_request.listing_capture_sha256
        );
        let patch_evidence = copy.patch.as_ref().expect("saved BPS receipt");
        assert_eq!(patch_evidence.format, "bps");
        assert_eq!(
            patch_evidence.patch_sha256,
            hex::encode(Sha256::digest(&patch))
        );
        assert_eq!(library.snapshot().await.unwrap().entries.len(), 1);
        let RaPreparedCopyOpen::Opened { entry } =
            library.open_prepared_ra_copy(*open_request).await.unwrap()
        else {
            panic!("Expected the verified prepared copy to open without a rescan");
        };
        assert_ne!(entry.id, copy_id);
        assert_eq!(entry.path, reviewed_output.to_str().unwrap());
        assert_eq!(entry.sha256, hex::encode(Sha256::digest(&target)));
        assert_eq!(fs::read(reviewed_output).unwrap(), target);
        assert_eq!(fs::read(&source).unwrap(), archive);
        assert_eq!(fs::read(&patch_path).unwrap(), patch);

        let ips_path = temp.path().join("local.ips");
        let ips = b"PATCH\x00\x00\x10\x00\x01\x2aEOF";
        fs::write(&ips_path, ips).unwrap();
        let decoded_sha256 = hex::encode(Sha256::digest(&input));
        let review_ips = |expected| {
            library.review_nes_patch(&copy_id, &source_sha256, 99, &ips_path, Some(expected))
        };
        assert!(matches!(
            review_ips(&source_sha256).await.unwrap(),
            RaNesPatchResult::PatchRejected { reason }
                if reason.contains("decoded NES source does not match")
        ));
        let upper_sha256 = decoded_sha256.to_ascii_uppercase();
        let RaNesPatchResult::Ready { review } = review_ips(&upper_sha256).await.unwrap() else {
            panic!("Expected the IPS to match the decoded source and listed output");
        };
        assert_eq!(
            review.ips_source_sha256.as_deref(),
            Some(decoded_sha256.as_str())
        );
        let ips_output = games.join("reviewed-ips.nes");
        // A one-byte RLE record makes the same output but changes the reviewed patch.
        fs::write(&ips_path, b"PATCH\x00\x00\x10\x00\x00\x00\x01\x2aEOF").unwrap();
        assert!(matches!(
            library
                .save_reviewed_nes_patch(review, &ips_path, &ips_output)
                .await
                .unwrap(),
            RaNesPatchResult::ReviewChanged
        ));
        assert!(!ips_output.exists());

        fs::write(&ips_path, ips).unwrap();
        let RaNesPatchResult::Ready { review } = review_ips(&decoded_sha256).await.unwrap() else {
            panic!("Expected an IPS review");
        };
        let writer = library.pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
        let queued_save = {
            let library = library.clone();
            let ips_path = ips_path.clone();
            let ips_output = ips_output.clone();
            tokio::spawn(async move {
                library
                    .save_reviewed_nes_patch(review, &ips_path, &ips_output)
                    .await
            })
        };
        wait_for_staged_output(&games).await;
        let mut changed_archive = archive.clone();
        changed_archive[4] ^= 1;
        fs::write(&source, changed_archive).unwrap();
        writer.commit().await.unwrap();
        assert!(matches!(
            queued_save.await.unwrap().unwrap(),
            RaNesPatchResult::CopyRejected {
                reason: RaHashStatus::CopyChanged
            }
        ));
        assert!(!ips_output.exists());

        fs::write(&source, &archive).unwrap();
        let RaNesPatchResult::Ready { review } = review_ips(&decoded_sha256).await.unwrap() else {
            panic!("Expected an IPS review after restoring the source");
        };
        let RaNesPatchResult::Saved { copy, .. } = library
            .save_reviewed_nes_patch(review, &ips_path, &ips_output)
            .await
            .unwrap()
        else {
            panic!("Expected the reviewed IPS output");
        };
        let evidence = copy.patch.unwrap();
        assert_eq!(evidence.format, "ips");
        assert_eq!(
            evidence.input_sha256.as_deref(),
            Some(decoded_sha256.as_str())
        );
        assert_eq!(evidence.patch_sha256, hex::encode(Sha256::digest(ips)));
        assert_eq!(fs::read(ips_output).unwrap(), target);
        assert_eq!(fs::read(source).unwrap(), archive);
    }

    async fn wait_for_staged_output(directory: &Path) {
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            loop {
                if fs::read_dir(directory).unwrap().flatten().any(|entry| {
                    entry
                        .file_name()
                        .to_string_lossy()
                        .starts_with(".rabbitden-recovery-")
                }) {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("the output was staged while the writer was held");
    }

    fn literal_bps(source: &[u8], target: &[u8]) -> Vec<u8> {
        fn number(out: &mut Vec<u8>, mut value: usize) {
            loop {
                if value < 128 {
                    out.push(value as u8 | 0x80);
                    break;
                }
                out.push((value & 0x7f) as u8);
                value = (value >> 7) - 1;
            }
        }
        fn crc(bytes: &[u8]) -> [u8; 4] {
            let mut crc = flate2::Crc::new();
            crc.update(bytes);
            crc.sum().to_le_bytes()
        }
        let mut patch = b"BPS1".to_vec();
        number(&mut patch, source.len());
        number(&mut patch, target.len());
        number(&mut patch, 0);
        number(&mut patch, ((target.len() - 1) << 2) | 1);
        patch.extend_from_slice(target);
        patch.extend_from_slice(&crc(source));
        patch.extend_from_slice(&crc(target));
        patch.extend_from_slice(&crc(&patch));
        patch
    }

    #[tokio::test]
    async fn prepares_only_a_verified_listed_image_without_replacing_output() {
        const RA_HASH: &str = "ce338fe6899778aacfc28414f2d9498b";
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        fs::create_dir(&games).unwrap();
        let mut image = vec![0_u8; 16 + 16_384];
        image[..4].copy_from_slice(b"NES\x1a");
        image[4] = 1;
        let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(&image).unwrap();
        let archive = encoder.finish().unwrap();
        let source = games.join("game.gz");
        fs::write(&source, &archive).unwrap();
        let library = Library::open(temp.path().join("workspace/library.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let copy_id = library.snapshot().await.unwrap().entries[0].id.clone();
        let output = temp.path().join("prepared.nes");
        assert!(matches!(
            library
                .prepare_ra_copy(&copy_id, 7, 99, &output)
                .await
                .unwrap(),
            RaPreparation::ListingUnverified { .. }
        ));
        assert!(!output.exists());

        let capture = temp.path().join("listing.json");
        let mut listing = serde_json::json!({
            "formatVersion": 1,
            "systemId": 7,
            "pageGameId": 99,
            "sourceUrl": "https://retroachievements.org/game/99/hashes",
            "title": "Synthetic cartridge",
            "capturedAt": "2026-01-01T00:00:00Z",
            "listedHashCount": 1,
            "hashes": [{ "md5": RA_HASH, "labels": ["synthetic"] }]
        });
        fs::write(&capture, serde_json::to_vec(&listing).unwrap()).unwrap();
        library.import_ra_capture(&capture).await.unwrap();

        let limited = library.clone().with_ra_read_limit_overrides(
            ArchiveReadLimits {
                decoded_bytes: image.len() as u64 - 1,
                ..ArchiveReadLimits::default()
            }
            .into(),
        );
        assert!(matches!(
            limited
                .prepare_ra_copy(&copy_id, 7, 99, &output)
                .await
                .unwrap(),
            RaPreparation::CopyRejected {
                reason: RaHashStatus::ArchiveRejected {
                    reason: super::super::ArchiveReadError::ResourceLimit {
                        resource: super::super::ArchiveResource::DecodedBytes,
                        ..
                    }
                }
            }
        ));
        assert!(!output.exists());

        let (first, second) = tokio::join!(
            library.prepare_ra_copy(&copy_id, 7, 99, &output),
            library.prepare_ra_copy(&copy_id, 7, 99, &output)
        );
        let copied = match (first.unwrap(), second.unwrap()) {
            (RaPreparation::Prepared { copy }, RaPreparation::OutputExists { .. })
            | (RaPreparation::OutputExists { .. }, RaPreparation::Prepared { copy }) => copy,
            other => panic!("Expected one publication and one refusal: {other:?}"),
        };
        assert_eq!(copied.copy_id, copy_id);
        assert_eq!(copied.listing.page_game_id, 99);
        assert_eq!(copied.source_sha256, hex::encode(Sha256::digest(&archive)));
        assert_eq!(copied.output_sha256, hex::encode(Sha256::digest(&image)));
        assert_eq!(copied.ra_hash, RA_HASH);
        assert_eq!(copied.reader_version, CartridgeSystem::Nes.reader_version());
        assert_eq!(copied.validator_version, VALIDATOR_REVISION);
        assert_eq!(fs::read(&output).unwrap(), image);
        assert_eq!(fs::read(&source).unwrap(), archive);

        let reviewed_output = temp.path().join("reviewed.nes");
        let prepare_reviewed = |source: String, capture: String| {
            library.prepare_reviewed_nes_copy(&copy_id, source, 99, capture, &reviewed_output)
        };
        assert!(matches!(
            prepare_reviewed("0".repeat(64), copied.listing.capture_sha256.clone())
                .await
                .unwrap(),
            RaPreparation::CopyRejected {
                reason: RaHashStatus::CopyChanged
            }
        ));
        listing["capturedAt"] = "2026-01-02T00:00:00Z".into();
        fs::write(&capture, serde_json::to_vec(&listing).unwrap()).unwrap();
        library.import_ra_capture(&capture).await.unwrap();
        assert!(matches!(
            prepare_reviewed(
                copied.source_sha256.clone(),
                copied.listing.capture_sha256.clone()
            )
            .await
            .unwrap(),
            RaPreparation::ListingUnverified { .. }
        ));
        assert!(!reviewed_output.exists());
        let current_capture = hex::encode(Sha256::digest(fs::read(&capture).unwrap()));
        let RaPreparation::Prepared { copy } =
            prepare_reviewed(copied.source_sha256.clone(), current_capture.clone())
                .await
                .unwrap()
        else {
            panic!("Expected a verified copy for the current source and listing");
        };
        assert_eq!(copy.listing.capture_sha256, current_capture);
        assert!(copy.patch.is_none());
        assert_eq!(fs::read(&reviewed_output).unwrap(), image);

        let raced_output = temp.path().join("changed-after-staging.nes");
        let save = games.join("game.srm");
        fs::write(&save, b"existing save").unwrap();
        let revision = library.library_overview().await.unwrap().revision;
        let mut changed_archive = archive.clone();
        changed_archive[4] ^= 1;
        for reviewed in [true, false] {
            let writer = library.pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
            let publish = {
                let library = library.clone();
                let copy_id = copy_id.clone();
                let source_sha = copied.source_sha256.clone();
                let capture = current_capture.clone();
                let output = raced_output.clone();
                tokio::spawn(async move {
                    if reviewed {
                        library
                            .prepare_reviewed_nes_copy(&copy_id, source_sha, 99, capture, &output)
                            .await
                    } else {
                        library.prepare_ra_copy(&copy_id, 7, 99, &output).await
                    }
                })
            };
            wait_for_staged_output(temp.path()).await;
            let modified = fs::metadata(&source).unwrap().modified().unwrap();
            fs::write(&source, &changed_archive).unwrap();
            fs::OpenOptions::new()
                .write(true)
                .open(&source)
                .unwrap()
                .set_times(fs::FileTimes::new().set_modified(modified))
                .unwrap();
            assert_eq!(fs::metadata(&source).unwrap().modified().unwrap(), modified);
            writer.commit().await.unwrap();
            let result = publish.await.unwrap().unwrap();
            assert!(
                matches!(
                    result,
                    RaPreparation::CopyRejected {
                        reason: RaHashStatus::CopyChanged
                    }
                ),
                "Preparation with reviewed={reviewed} returned {result:?}"
            );
            assert!(!raced_output.exists());
            assert_eq!(fs::read(&source).unwrap(), changed_archive);
            fs::write(&source, &archive).unwrap();
        }
        assert!(matches!(
            library
                .prepare_ra_copy(&copy_id, 7, 99, &raced_output)
                .await
                .unwrap(),
            RaPreparation::Prepared { .. }
        ));
        assert_eq!(fs::read(&raced_output).unwrap(), image);
        assert_eq!(fs::read(&source).unwrap(), archive);
        assert_eq!(fs::read(&save).unwrap(), b"existing save");
        assert_eq!(library.library_overview().await.unwrap().revision, revision);

        #[cfg(unix)]
        {
            use std::os::unix::{ffi::OsStrExt, fs::symlink};

            let destination_folder = games.join("destination");
            let moved_folder = temp.path().join("outside-library");
            fs::create_dir(&destination_folder).unwrap();
            let writer = library.pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
            let save_reviewed = {
                let library = library.clone();
                let copy_id = copy_id.clone();
                let source_sha256 = copied.source_sha256.clone();
                let capture_sha256 = current_capture.clone();
                let output = destination_folder.join("recorded.nes");
                tokio::spawn(async move {
                    library
                        .prepare_saved_cartridge_copy(
                            &copy_id,
                            7,
                            source_sha256,
                            99,
                            capture_sha256,
                            &output,
                        )
                        .await
                })
            };
            wait_for_staged_output(&destination_folder).await;
            fs::rename(&destination_folder, &moved_folder).unwrap();
            symlink(&moved_folder, &destination_folder).unwrap();
            writer.commit().await.unwrap();
            let result = save_reviewed.await.unwrap();
            assert!(
                matches!(&result, Err(Error::RootBindingChanged))
                    || matches!(&result, Err(Error::Io { source, .. }) if source.kind() == io::ErrorKind::NotFound),
                "A moved output folder must prevent publication. Got {result:?}"
            );
            assert!(!moved_folder.join("recorded.nes").exists());
            assert_eq!(library.library_overview().await.unwrap().revision, revision);
            assert!(
                library
                    .prepared_copy_history(&copy_id, None)
                    .await
                    .unwrap()
                    .copies
                    .is_empty()
            );
            assert_eq!(fs::read(&source).unwrap(), archive);
            assert_eq!(fs::read(&save).unwrap(), b"existing save");

            let undecodable = std::ffi::OsStr::from_bytes(b"\xff.nes");
            let output = temp.path().join(undecodable);
            assert!(matches!(
                library.prepare_ra_copy(&copy_id, 7, 99, &output).await,
                Err(Error::Io { source, .. }) if source.kind() == io::ErrorKind::InvalidInput
            ));
            assert!(!output.exists());

            let directory = temp.path().join(undecodable);
            let alias = temp.path().join("output");
            fs::create_dir(&directory).unwrap();
            symlink(&directory, &alias).unwrap();
            assert!(matches!(
                library.prepare_ra_copy(&copy_id, 7, 99, &alias.join("raw.nes")).await,
                Err(Error::Io { source, .. }) if source.kind() == io::ErrorKind::InvalidInput
            ));
            assert!(!directory.join("raw.nes").exists());
        }

        let other_output = temp.path().join("other.nes");
        listing["pageGameId"] = 100.into();
        listing["sourceUrl"] = "https://retroachievements.org/game/100/hashes".into();
        fs::write(&capture, serde_json::to_vec(&listing).unwrap()).unwrap();
        library.import_ra_capture(&capture).await.unwrap();
        assert!(matches!(
            library
                .prepare_ra_copy(&copy_id, 7, 99, &other_output)
                .await
                .unwrap(),
            RaPreparation::ListingUnverified { .. }
        ));

        fs::write(&source, [archive.as_slice(), b"changed"].concat()).unwrap();
        assert!(matches!(
            library
                .prepare_ra_copy(&copy_id, 7, 99, &other_output)
                .await
                .unwrap(),
            RaPreparation::CopyRejected {
                reason: RaHashStatus::CopyChanged
            }
        ));
        assert!(!other_output.exists());
        assert_eq!(fs::read(&output).unwrap(), image);
    }
}

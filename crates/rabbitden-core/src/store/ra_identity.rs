mod archive;
mod batch;
mod preparation;
#[cfg(test)]
mod provenance_tests;
mod receipt;
pub(super) use receipt::{
    prepared_destination_alias, prepared_destination_recorded, prepared_source_recorded,
};

pub(super) use archive::READER_REVISION as READER_VERSION;
pub(super) use archive::read_zip_member;
pub use archive::{
    ArchiveReadError, ArchiveReadLimitOverrides, ArchiveReadLimits, ArchiveResource,
};

#[cfg(feature = "ra-web-api")]
pub(super) use archive::patch_archive_format;
#[cfg(feature = "ra-web-api")]
pub use batch::RaBatchCatalogPatch;
pub use batch::RaBatchIpsPatch;
pub use batch::{
    RaPreparationBatch, RaPreparationBatchItem, RaPreparationBatchItemVerification,
    RaPreparationBatchOutcome, RaPreparationBatchRequest, RaPreparationBatchResume,
    RaPreparationBatchVerification, RaPreparationBatchVerificationOutcome,
    verify_ra_preparation_batch, verify_ra_preparation_batch_from,
};
#[cfg(feature = "ra-web-api")]
pub use preparation::RaPreparedPatchCatalog;
pub use preparation::{
    RaCatalogPatchReview, RaCatalogPatchReviewResult, RaNesPatchResult, RaNesPatchReview,
    RaPreparation, RaPreparedCopy, RaPreparedCopyOpen, RaPreparedCopyOpenRequest, RaPreparedPatch,
};
pub(super) use receipt::check_prepared_relink;
pub use receipt::{
    RaLocalNesPatchFormat, RaPreparedCopyHistoryCursor, RaPreparedCopyHistoryItem,
    RaPreparedCopyHistoryPage, RaPreparedCopyRecovery, RaPreparedCopyRecoveryInput,
    RaPreparedReceiptExport, RaPreparedVerification, RaPreparedVerificationState,
    RaSavedPreparedCopyRegistration, RaSavedPreparedCopyStatus, RaSavedPreparedRelink,
    verify_prepared_copy_with_limit_overrides,
};
pub(super) const MAX_BPS_PATCH_BYTES: usize = 16 * 1024 * 1024;

use super::ra_catalog::{self, RaListingMatch};
use crate::{
    Availability, Error, Library, LibraryPageRequest, Result, inventory, jobs, scan,
    scanner::{
        VerifiedCopyInput, capture_verified_copy, read_verified_copy, snapshot_verified_copy,
    },
};
use rabbitden_rcheevos::{
    CartridgeHashError, NintendoDsHashError, VALIDATOR_REVISION, VERSION, apple2_disk_extension,
    hash_apple2_disk, hash_arcadia_2001, hash_arduboy_hex, hash_atari_jaguar, hash_atari2600,
    hash_atari7800, hash_channel_f, hash_colecovision, hash_cpc_disk, hash_elektor_tvc,
    hash_famicom_disk, hash_game_boy, hash_game_boy_advance, hash_game_boy_color, hash_game_gear,
    hash_ines, hash_intellivision, hash_interton_vc4000, hash_lynx, hash_master_system,
    hash_mega_drive, hash_mega_duck, hash_msx_cartridge, hash_msx_cassette, hash_neo_geo_cartridge,
    hash_neo_geo_pocket, hash_nintendo_ds, hash_nintendo64, hash_odyssey2, hash_pc_engine,
    hash_pc88_disk, hash_pokemon_mini, hash_sega32x, hash_sg1000, hash_snes, hash_supervision,
    hash_uzebox, hash_vectrex, hash_virtual_boy, hash_wasm4, hash_wonderswan,
    msx_cassette_signature, neo_geo_pocket_cartridge_extension, nintendo64_cartridge_extension,
    wonderswan_cartridge_extension,
};
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use std::{
    fs::File,
    io::{Cursor, Seek},
    path::Path,
};

const MEGA_DRIVE_SYSTEM_ID: u32 = 1;
const NINTENDO64_SYSTEM_ID: u32 = 2;
pub(crate) const SNES_SYSTEM_ID: u32 = 3;
const GAME_BOY_SYSTEM_ID: u32 = 4;
pub(crate) const GAME_BOY_ADVANCE_SYSTEM_ID: u32 = 5;
pub(crate) const GAME_BOY_COLOR_SYSTEM_ID: u32 = 6;
const NES_SYSTEM_ID: u32 = 7;
const PC_ENGINE_SYSTEM_ID: u32 = 8;
const SEGA32X_SYSTEM_ID: u32 = 10;
const MASTER_SYSTEM_ID: u32 = 11;
const ATARI_LYNX_SYSTEM_ID: u32 = 13;
const NEO_GEO_POCKET_SYSTEM_ID: u32 = 14;
const GAME_GEAR_SYSTEM_ID: u32 = 15;
const ATARI_JAGUAR_SYSTEM_ID: u32 = 17;
const NINTENDO_DS_SYSTEM_ID: u32 = 18;
const ODYSSEY2_SYSTEM_ID: u32 = 23;
const POKEMON_MINI_SYSTEM_ID: u32 = 24;
const ATARI2600_SYSTEM_ID: u32 = 25;
const ARCADE_SYSTEM_ID: u32 = 27;
const VIRTUAL_BOY_SYSTEM_ID: u32 = 28;
const MSX_SYSTEM_ID: u32 = 29;
const SG1000_SYSTEM_ID: u32 = 33;
const AMSTRAD_CPC_SYSTEM_ID: u32 = 37;
const APPLE_II_SYSTEM_ID: u32 = 38;
const COLECOVISION_SYSTEM_ID: u32 = 44;
const INTELLIVISION_SYSTEM_ID: u32 = 45;
const VECTREX_SYSTEM_ID: u32 = 46;
const PC8800_SYSTEM_ID: u32 = 47;
const ATARI7800_SYSTEM_ID: u32 = 51;
const WONDERSWAN_SYSTEM_ID: u32 = 53;
const CHANNEL_F_SYSTEM_ID: u32 = 57;
const SUPERVISION_SYSTEM_ID: u32 = 63;
const MEGA_DUCK_SYSTEM_ID: u32 = 69;
const ARDUBOY_SYSTEM_ID: u32 = 71;
const WASM4_SYSTEM_ID: u32 = 72;
const ARCADIA_2001_SYSTEM_ID: u32 = 73;
const INTERTON_VC4000_SYSTEM_ID: u32 = 74;
const ELEKTOR_TV_GAMES_COMPUTER_SYSTEM_ID: u32 = 75;
const NINTENDO_DSI_SYSTEM_ID: u32 = 78;
const UZEBOX_SYSTEM_ID: u32 = 80;
const FAMICOM_DISK_SYSTEM_ID: u32 = 81;

#[derive(Clone, Copy)]
pub(super) enum CartridgeSystem {
    AmstradCpc,
    Apple2,
    Arcadia2001,
    Arduboy,
    Atari2600,
    Atari7800,
    AtariJaguar,
    AtariLynx,
    ChannelF,
    ColecoVision,
    ElektorTvc,
    FamicomDisk,
    GameBoy,
    GameBoyAdvance,
    GameBoyColor,
    GameGear,
    Intellivision,
    IntertonVc4000,
    MasterSystem,
    MegaDrive,
    MegaDuck,
    Msx,
    NeoGeoCartridge,
    NeoGeoPocket,
    Nes,
    Nintendo64,
    NintendoDs,
    NintendoDsi,
    Odyssey2,
    Pc8800,
    PcEngine,
    PokemonMini,
    Sega32x,
    Sg1000,
    Snes,
    Supervision,
    Uzebox,
    Vectrex,
    VirtualBoy,
    Wasm4,
    WonderSwan,
}

impl CartridgeSystem {
    pub(super) fn for_system(id: u32) -> Option<Self> {
        match id {
            ATARI2600_SYSTEM_ID => Some(Self::Atari2600),
            ATARI7800_SYSTEM_ID => Some(Self::Atari7800),
            ATARI_JAGUAR_SYSTEM_ID => Some(Self::AtariJaguar),
            ATARI_LYNX_SYSTEM_ID => Some(Self::AtariLynx),
            ARCADE_SYSTEM_ID => Some(Self::NeoGeoCartridge),
            NEO_GEO_POCKET_SYSTEM_ID => Some(Self::NeoGeoPocket),
            MEGA_DRIVE_SYSTEM_ID => Some(Self::MegaDrive),
            NINTENDO64_SYSTEM_ID => Some(Self::Nintendo64),
            NINTENDO_DS_SYSTEM_ID => Some(Self::NintendoDs),
            NINTENDO_DSI_SYSTEM_ID => Some(Self::NintendoDsi),
            SNES_SYSTEM_ID => Some(Self::Snes),
            GAME_BOY_SYSTEM_ID => Some(Self::GameBoy),
            GAME_BOY_ADVANCE_SYSTEM_ID => Some(Self::GameBoyAdvance),
            GAME_BOY_COLOR_SYSTEM_ID => Some(Self::GameBoyColor),
            NES_SYSTEM_ID => Some(Self::Nes),
            PC_ENGINE_SYSTEM_ID => Some(Self::PcEngine),
            SEGA32X_SYSTEM_ID => Some(Self::Sega32x),
            MASTER_SYSTEM_ID => Some(Self::MasterSystem),
            GAME_GEAR_SYSTEM_ID => Some(Self::GameGear),
            ODYSSEY2_SYSTEM_ID => Some(Self::Odyssey2),
            POKEMON_MINI_SYSTEM_ID => Some(Self::PokemonMini),
            VIRTUAL_BOY_SYSTEM_ID => Some(Self::VirtualBoy),
            MSX_SYSTEM_ID => Some(Self::Msx),
            SG1000_SYSTEM_ID => Some(Self::Sg1000),
            AMSTRAD_CPC_SYSTEM_ID => Some(Self::AmstradCpc),
            APPLE_II_SYSTEM_ID => Some(Self::Apple2),
            COLECOVISION_SYSTEM_ID => Some(Self::ColecoVision),
            INTELLIVISION_SYSTEM_ID => Some(Self::Intellivision),
            VECTREX_SYSTEM_ID => Some(Self::Vectrex),
            PC8800_SYSTEM_ID => Some(Self::Pc8800),
            WONDERSWAN_SYSTEM_ID => Some(Self::WonderSwan),
            CHANNEL_F_SYSTEM_ID => Some(Self::ChannelF),
            SUPERVISION_SYSTEM_ID => Some(Self::Supervision),
            MEGA_DUCK_SYSTEM_ID => Some(Self::MegaDuck),
            ARDUBOY_SYSTEM_ID => Some(Self::Arduboy),
            WASM4_SYSTEM_ID => Some(Self::Wasm4),
            ARCADIA_2001_SYSTEM_ID => Some(Self::Arcadia2001),
            INTERTON_VC4000_SYSTEM_ID => Some(Self::IntertonVc4000),
            ELEKTOR_TV_GAMES_COMPUTER_SYSTEM_ID => Some(Self::ElektorTvc),
            UZEBOX_SYSTEM_ID => Some(Self::Uzebox),
            FAMICOM_DISK_SYSTEM_ID => Some(Self::FamicomDisk),
            _ => None,
        }
    }

    pub(super) fn extension(self) -> &'static str {
        self.extensions()[0]
    }

    pub(super) fn output_extensions(self) -> &'static [&'static str] {
        match self {
            Self::Apple2 => &["dsk", "po", "2mg", "nib", "nb2"],
            Self::Msx | Self::NeoGeoPocket => &self.extensions()[..2],
            Self::Arduboy | Self::Nintendo64 | Self::WonderSwan => self.extensions(),
            _ => &self.extensions()[..1],
        }
    }

    fn is_dedicated_desktop_image(self) -> bool {
        matches!(
            self,
            Self::PcEngine
                | Self::AmstradCpc
                | Self::Apple2
                | Self::Pc8800
                | Self::MegaDuck
                | Self::NeoGeoCartridge
                | Self::ColecoVision
                | Self::Vectrex
                | Self::ChannelF
                | Self::Supervision
                | Self::ElektorTvc
                | Self::Uzebox
        )
    }

    fn matches_dedicated_desktop_path(self, path: &Path) -> bool {
        path.extension().is_some_and(|extension| {
            if matches!(self, Self::Msx) {
                return ["mx1", "mx2", "cas"]
                    .iter()
                    .any(|supported| extension.eq_ignore_ascii_case(supported));
            }
            extension.eq_ignore_ascii_case(self.extension())
                || (matches!(self, Self::ColecoVision) && extension.eq_ignore_ascii_case("cv"))
                || (matches!(self, Self::Apple2) && apple2_desktop_extension(path).is_some())
        })
    }

    pub(super) fn prepared_extension(self, verified_bytes: &[u8]) -> &'static str {
        match self {
            Self::Apple2 => apple2_disk_extension(verified_bytes).unwrap_or(self.extension()),
            Self::Arduboy if archive::zip_signature(verified_bytes) => "arduboy",
            Self::Msx if msx_cassette_signature(verified_bytes) => "cas",
            Self::NeoGeoPocket => {
                neo_geo_pocket_cartridge_extension(verified_bytes).unwrap_or(self.extension())
            }
            Self::Nintendo64 => {
                nintendo64_cartridge_extension(verified_bytes).unwrap_or(self.extension())
            }
            Self::WonderSwan => {
                wonderswan_cartridge_extension(verified_bytes).unwrap_or(self.extension())
            }
            _ => self.extension(),
        }
    }

    pub(super) fn reader_version(self) -> &'static str {
        match self {
            Self::Apple2 => archive::APPLE2_READER_REVISION,
            Self::Msx => archive::MSX_READER_REVISION,
            Self::Nintendo64 => archive::NINTENDO64_READER_REVISION,
            _ => READER_VERSION,
        }
    }

    pub(super) fn reader_version_for_system(system_id: u32) -> &'static str {
        Self::for_system(system_id).map_or(READER_VERSION, Self::reader_version)
    }

    fn nintendo_ds_mode(self) -> Option<bool> {
        match self {
            Self::NintendoDs => Some(false),
            Self::NintendoDsi => Some(true),
            _ => None,
        }
    }

    fn requires_arduboy_package(self, name: &str) -> bool {
        matches!(self, Self::Arduboy)
            && Path::new(name)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("arduboy"))
    }

    fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::AmstradCpc => &["dsk"],
            Self::Apple2 => &[
                "dsk", "do", "po", "nib", "nb2", "iie", "woz", "2mg", "2img", "hdv", "d13", "ddd",
                "sdk", "shk", "bxy", "sea", "bse", "app", "co", "img", "raw", "dart", "dc", "dc42",
                "dc6", "image",
            ],
            Self::Arcadia2001 => &["bin"],
            Self::Arduboy => &["hex", "arduboy"],
            Self::Atari2600 => &["a26", "bin"],
            Self::Atari7800 => &["a78"],
            Self::AtariJaguar => &["jag", "j64", "rom"],
            Self::AtariLynx => &["lnx"],
            Self::ChannelF => &["chf", "bin"],
            Self::ColecoVision => &["col", "cv", "bin", "rom"],
            Self::ElektorTvc => &["tvc"],
            Self::FamicomDisk => &["fds"],
            Self::GameBoy => &["gb", "gbc"],
            Self::GameBoyAdvance => &["gba"],
            Self::GameBoyColor => &["gbc", "gb"],
            Self::GameGear => &["gg"],
            Self::Intellivision => &["rom"],
            Self::IntertonVc4000 => &["bin"],
            Self::MasterSystem => &["sms"],
            Self::MegaDrive => &["md", "gen", "bin"],
            Self::MegaDuck => &["duck", "bin"],
            Self::Msx => &["rom", "cas", "ri", "mx1", "mx2"],
            Self::NeoGeoCartridge => &["neo"],
            Self::NeoGeoPocket => &["ngp", "ngc", "ngpc", "npc"],
            Self::Nes => &["nes"],
            Self::Nintendo64 => &["z64", "v64", "n64"],
            Self::NintendoDs => &["nds"],
            Self::NintendoDsi => &["nds", "dsi", "ids"],
            Self::Odyssey2 => &["bin"],
            Self::Pc8800 => &["d88"],
            Self::PcEngine => &["pce"],
            Self::PokemonMini => &["min"],
            Self::Sega32x => &["32x", "bin"],
            Self::Sg1000 => &["sg"],
            Self::Snes => &["sfc", "smc"],
            Self::Supervision => &["sv"],
            Self::Uzebox => &["uze"],
            Self::Vectrex => &["vec", "bin"],
            Self::VirtualBoy => &["vb", "vboy"],
            Self::Wasm4 => &["wasm"],
            Self::WonderSwan => &["ws", "wsc"],
        }
    }

    fn hash(self, bytes: &[u8]) -> std::result::Result<String, CartridgeHashError> {
        match self {
            Self::AmstradCpc => hash_cpc_disk(bytes),
            Self::Apple2 => hash_apple2_disk(bytes),
            Self::Arcadia2001 => hash_arcadia_2001(bytes),
            Self::Arduboy => hash_arduboy_hex(bytes),
            Self::Atari2600 => hash_atari2600(bytes),
            Self::Atari7800 => hash_atari7800(bytes),
            Self::AtariJaguar => hash_atari_jaguar(bytes),
            Self::AtariLynx => hash_lynx(bytes),
            Self::ChannelF => hash_channel_f(bytes),
            Self::ColecoVision => hash_colecovision(bytes),
            Self::ElektorTvc => hash_elektor_tvc(bytes),
            Self::FamicomDisk => hash_famicom_disk(bytes),
            Self::GameBoy => hash_game_boy(bytes),
            Self::GameBoyAdvance => hash_game_boy_advance(bytes),
            Self::GameBoyColor => hash_game_boy_color(bytes),
            Self::GameGear => hash_game_gear(bytes),
            Self::Intellivision => hash_intellivision(bytes),
            Self::IntertonVc4000 => hash_interton_vc4000(bytes),
            Self::MasterSystem => hash_master_system(bytes),
            Self::MegaDrive => hash_mega_drive(bytes),
            Self::MegaDuck => hash_mega_duck(bytes),
            Self::Msx if msx_cassette_signature(bytes) => hash_msx_cassette(bytes),
            Self::Msx => hash_msx_cartridge(bytes),
            Self::NeoGeoCartridge => hash_neo_geo_cartridge(bytes),
            Self::NeoGeoPocket => hash_neo_geo_pocket(bytes),
            Self::Nes => hash_ines(bytes),
            Self::Nintendo64 => hash_nintendo64(bytes),
            Self::NintendoDs | Self::NintendoDsi => {
                hash_nintendo_ds(Cursor::new(bytes), matches!(self, Self::NintendoDsi)).map_err(
                    |error| match error {
                        NintendoDsHashError::Cartridge(error) => error,
                        NintendoDsHashError::Read(_) => CartridgeHashError::EngineRejected,
                    },
                )
            }
            Self::Odyssey2 => hash_odyssey2(bytes),
            Self::Pc8800 => hash_pc88_disk(bytes),
            Self::PcEngine => hash_pc_engine(bytes),
            Self::PokemonMini => hash_pokemon_mini(bytes),
            Self::Sega32x => hash_sega32x(bytes),
            Self::Sg1000 => hash_sg1000(bytes),
            Self::Snes => hash_snes(bytes),
            Self::Supervision => hash_supervision(bytes),
            Self::Uzebox => hash_uzebox(bytes),
            Self::Vectrex => hash_vectrex(bytes),
            Self::VirtualBoy => hash_virtual_boy(bytes),
            Self::Wasm4 => hash_wasm4(bytes),
            Self::WonderSwan => hash_wonderswan(bytes),
        }
    }
}

pub(super) fn supports_cartridge_system(id: u32) -> bool {
    CartridgeSystem::for_system(id).is_some()
}

pub(super) fn decode_verified_cartridge(
    cartridge: CartridgeSystem,
    bytes: Vec<u8>,
    limits: ArchiveReadLimits,
    package_required: bool,
) -> std::result::Result<(Vec<u8>, String), RaHashStatus> {
    let image = archive::image_with_limits(cartridge, &bytes, limits)
        .map_err(|reason| RaHashStatus::ArchiveRejected { reason })?;
    let hash = hash_decoded_cartridge(cartridge, &image, limits, package_required)?;
    let bytes = match image {
        std::borrow::Cow::Borrowed(_) => bytes,
        std::borrow::Cow::Owned(image) => image,
    };
    Ok((bytes, hash))
}

pub(super) async fn selected_listing(
    read: &mut SqliteConnection,
    system_id: u32,
    page_game_id: u32,
    ra_hash: &str,
) -> Result<Option<RaListingMatch>> {
    let mut candidates = ra_catalog::matches(read, i64::from(system_id), ra_hash).await?;
    Ok(candidates
        .pop()
        .filter(|listing| candidates.is_empty() && listing.page_game_id == page_game_id))
}

/// An on-demand identification observation for a selected library copy.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaHashProbe {
    pub copy_id: String,
    pub system_id: u32,
    pub result: RaHashStatus,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RaHashStatus {
    Computed {
        ra_hash: String,
        file_sha256: String,
        engine_version: &'static str,
        reader_version: &'static str,
        validator_version: &'static str,
    },
    ArchiveRejected {
        reason: ArchiveReadError,
    },
    UnsupportedSystem,
    UnsupportedFormat,
    RejectedImage,
    EngineRejected,
    CopyUnavailable,
    CopyChanged,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaIdentity {
    pub copy_id: String,
    pub system_id: u32,
    pub observation: Option<RaObservation>,
    #[serde(flatten)]
    pub state: RaIdentityState,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaIdentityFolderPage {
    pub root_id: String,
    pub system_id: u32,
    pub revision: String,
    pub entries: Vec<RaIdentityFolderEntry>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaIdentityFolderEntry {
    pub relative_path: String,
    pub availability: Availability,
    pub identity: RaIdentity,
}

#[derive(Deserialize, Serialize)]
struct RaIdentityFolderCursor {
    system_id: u32,
    inventory_cursor: String,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RaIdentityState {
    Unobserved,
    CopyUnavailable,
    CopyChanged,
    EngineChanged,
    ReaderChanged,
    UnsupportedSystem,
    Unknown,
    MultipleListings,
    ListedCompatible { listing: RaListingMatch },
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaObservation {
    /// The desktop reader verified a raw input rather than archive contents.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub raw_input: bool,
    pub ra_hash: String,
    pub file_sha256: String,
    pub engine_version: String,
    pub reader_version: String,
    pub validator_version: String,
    pub observed_at: String,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaIdentification {
    pub probe: RaHashProbe,
    /// Current interpretation of the saved observation when this probe verified the input.
    pub identity: Option<RaIdentity>,
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct ProbeSource {
    pub(super) root_id: String,
    pub(super) locator: String,
    pub(super) windows_ntfs_identity: Option<Vec<u8>>,
    pub(super) relative_path: String,
    pub(super) size_bytes: i64,
    pub(super) sha256: String,
    pub(super) availability: String,
}

#[derive(Clone, Copy)]
enum CartridgeRead {
    RawOnly,
    DedicatedRaw,
    ArduboyPackage,
    RawOrArchive,
}

impl CartridgeRead {
    fn supports_archive(self) -> bool {
        matches!(self, Self::RawOrArchive)
    }
}

struct CartridgeProbe {
    result: RaHashStatus,
    raw_input: bool,
}

impl From<RaHashStatus> for CartridgeProbe {
    fn from(result: RaHashStatus) -> Self {
        Self {
            result,
            raw_input: false,
        }
    }
}

impl Library {
    /// Override selected execution budgets while keeping the operation's other defaults.
    pub fn with_ra_read_limit_overrides(mut self, overrides: ArchiveReadLimitOverrides) -> Self {
        self.ra_read_limits = overrides;
        self
    }

    /// Probe a present desktop copy by logical ID and an explicitly selected RA system.
    pub async fn probe_ra_hash(&self, copy_id: &str, system_id: u32) -> Result<RaHashProbe> {
        let (source, CartridgeProbe { result, .. }) = self
            .read_ra_probe(copy_id, system_id, CartridgeRead::RawOrArchive)
            .await?;
        let result = if let Some(source) = source {
            self.confirm_probe_source(copy_id, &source, result).await?
        } else {
            result
        };
        Ok(probe(copy_id, system_id, result))
    }

    /// Verify a selected copy, save its hash, and match the current imported catalog.
    pub async fn identify_ra_copy(
        &self,
        copy_id: &str,
        system_id: u32,
    ) -> Result<RaIdentification> {
        self.identify_ra_copy_with(copy_id, system_id, CartridgeRead::RawOrArchive)
            .await
    }

    /// Apply the input format required for the selected desktop file check.
    pub async fn identify_desktop_ra_copy(
        &self,
        copy_id: &str,
        system_id: u32,
    ) -> Result<RaIdentification> {
        let read = match system_id {
            _ if CartridgeSystem::for_system(system_id)
                .is_some_and(CartridgeSystem::is_dedicated_desktop_image) =>
            {
                CartridgeRead::DedicatedRaw
            }
            MSX_SYSTEM_ID => CartridgeRead::DedicatedRaw,
            ARDUBOY_SYSTEM_ID => CartridgeRead::ArduboyPackage,
            MASTER_SYSTEM_ID
            | GAME_GEAR_SYSTEM_ID
            | SEGA32X_SYSTEM_ID
            | SG1000_SYSTEM_ID
            | ATARI2600_SYSTEM_ID
            | ATARI7800_SYSTEM_ID
            | ATARI_LYNX_SYSTEM_ID
            | ATARI_JAGUAR_SYSTEM_ID
            | NEO_GEO_POCKET_SYSTEM_ID
            | WONDERSWAN_SYSTEM_ID
            | VIRTUAL_BOY_SYSTEM_ID
            | POKEMON_MINI_SYSTEM_ID
            | NINTENDO_DS_SYSTEM_ID
            | NINTENDO_DSI_SYSTEM_ID
            | FAMICOM_DISK_SYSTEM_ID => CartridgeRead::RawOnly,
            _ => CartridgeRead::RawOrArchive,
        };
        self.identify_ra_copy_with(copy_id, system_id, read).await
    }

    async fn identify_ra_copy_with(
        &self,
        copy_id: &str,
        system_id: u32,
        read: CartridgeRead,
    ) -> Result<RaIdentification> {
        let (source, observation) = self.read_ra_probe(copy_id, system_id, read).await?;
        let Some(source) = source else {
            return Ok(unmatched(copy_id, system_id, observation.result));
        };
        self.publish_ra_probe(copy_id, system_id, &source, observation)
            .await
    }

    async fn publish_ra_probe(
        &self,
        copy_id: &str,
        system_id: u32,
        source: &ProbeSource,
        observation: CartridgeProbe,
    ) -> Result<RaIdentification> {
        if !matches!(observation.result, RaHashStatus::Computed { .. }) {
            let result = self
                .confirm_probe_source(copy_id, source, observation.result)
                .await?;
            return Ok(unmatched(copy_id, system_id, result));
        }

        // The final source check and observation commit share the same write transaction.
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        if probe_source(&mut write, copy_id).await?.as_ref() != Some(source) {
            return Ok(unmatched(copy_id, system_id, RaHashStatus::CopyChanged));
        }
        write_ra_observation(&mut write, copy_id, system_id, &observation).await?;
        crate::inventory::advance_revision(&mut write).await?;
        let identity = interpret(&mut write, copy_id, system_id).await?;
        write.commit().await?;
        Ok(RaIdentification {
            probe: probe(copy_id, system_id, observation.result),
            identity: Some(identity),
        })
    }

    /// Interpret a saved hash against the latest local catalog using a single database snapshot.
    /// This compares published observations and never rereads the original file.
    pub async fn ra_identity(&self, copy_id: &str, system_id: u32) -> Result<RaIdentity> {
        let mut read = self.pool.begin().await?;
        let result = interpret(&mut read, copy_id, system_id).await?;
        read.commit().await?;
        Ok(result)
    }

    /// Interpret one selected batch against a single workspace snapshot.
    pub async fn ra_identities(
        &self,
        copy_ids: &[String],
        system_id: u32,
    ) -> Result<Vec<RaIdentity>> {
        if !(1..=50).contains(&copy_ids.len()) || system_id == 0 {
            return Err(Error::InvalidLibraryPage(
                "Choose 1 to 50 copies and a positive RetroAchievements system ID",
            ));
        }
        let mut read = self.pool.begin().await?;
        let mut identities = Vec::with_capacity(copy_ids.len());
        for copy_id in copy_ids {
            identities.push(interpret(&mut read, copy_id, system_id).await?);
        }
        read.commit().await?;
        Ok(identities)
    }

    /// Review one unfiltered desktop folder page using only the published inventory and saved catalog.
    pub async fn ra_identity_folder(
        &self,
        root_id: &str,
        system_id: u32,
        page_size: u16,
        cursor: Option<String>,
    ) -> Result<RaIdentityFolderPage> {
        if !(1..=50).contains(&page_size) || system_id == 0 {
            return Err(Error::InvalidLibraryPage(
                "Choose a page size of 1 to 50 and a positive RetroAchievements system ID",
            ));
        }
        let inventory_cursor = cursor
            .map(|cursor| {
                let cursor: RaIdentityFolderCursor =
                    serde_json::from_str(&cursor).map_err(|_| {
                        Error::InvalidLibraryPage("The identity page cursor is invalid")
                    })?;
                if cursor.system_id != system_id {
                    return Err(Error::InvalidLibraryPage(
                        "The identity page cursor belongs to a different RetroAchievements system",
                    ));
                }
                Ok(cursor.inventory_cursor)
            })
            .transpose()?;
        let mut read = self.pool.begin().await?;
        scan::registered_desktop_path(&mut *read, root_id).await?;
        let page = inventory::page_in_snapshot(
            &mut read,
            LibraryPageRequest {
                root_id: Some(root_id.into()),
                availability: None,
                query: None,
                page_size,
                cursor: inventory_cursor,
            },
        )
        .await?;
        let mut entries = Vec::with_capacity(page.entries.len());
        for entry in page.entries {
            entries.push(RaIdentityFolderEntry {
                identity: interpret(&mut read, &entry.id, system_id).await?,
                relative_path: entry.relative_path,
                availability: entry.availability,
            });
        }
        read.commit().await?;
        Ok(RaIdentityFolderPage {
            root_id: root_id.into(),
            system_id,
            revision: page.revision,
            entries,
            next_cursor: page
                .next_cursor
                .map(|inventory_cursor| {
                    serde_json::to_string(&RaIdentityFolderCursor {
                        system_id,
                        inventory_cursor,
                    })
                })
                .transpose()?,
        })
    }

    async fn read_ra_probe(
        &self,
        copy_id: &str,
        system_id: u32,
        input: CartridgeRead,
    ) -> Result<(Option<ProbeSource>, CartridgeProbe)> {
        let mut read = self.pool.acquire().await?;
        let source = probe_source(&mut read, copy_id).await?;
        drop(read);
        let Some(source) = source else {
            return Ok((None, RaHashStatus::CopyUnavailable.into()));
        };
        let Some(cartridge) = CartridgeSystem::for_system(system_id) else {
            return Ok((None, RaHashStatus::UnsupportedSystem.into()));
        };
        if source.availability != "present" {
            return Ok((None, RaHashStatus::CopyUnavailable.into()));
        }
        let supported_path = match input {
            CartridgeRead::DedicatedRaw => {
                cartridge.matches_dedicated_desktop_path(Path::new(&source.relative_path))
            }
            CartridgeRead::ArduboyPackage => {
                cartridge.requires_arduboy_package(&source.relative_path)
            }
            _ => true,
        };
        if !supported_path {
            return Ok((Some(source), RaHashStatus::UnsupportedFormat.into()));
        }
        let limits = self
            .ra_read_limits
            .resolve(ArchiveReadLimits::for_seekable_desktop(system_id));
        tokio::task::spawn_blocking(move || {
            let result = analyze_cartridge(&source, cartridge, limits, input)?;
            Ok((Some(source), result))
        })
        .await?
    }

    async fn confirm_probe_source(
        &self,
        copy_id: &str,
        source: &ProbeSource,
        result: RaHashStatus,
    ) -> Result<RaHashStatus> {
        let mut read = self.pool.acquire().await?;
        if probe_source(&mut read, copy_id).await?.as_ref() == Some(source) {
            Ok(result)
        } else {
            Ok(RaHashStatus::CopyChanged)
        }
    }
}

async fn write_ra_observation(
    connection: &mut SqliteConnection,
    copy_id: &str,
    system_id: u32,
    observation: &CartridgeProbe,
) -> Result<()> {
    let RaHashStatus::Computed {
        ra_hash,
        file_sha256,
        engine_version,
        reader_version,
        validator_version,
    } = &observation.result
    else {
        return Err(crate::Error::InvalidStoredValue(
            "Missing verified cartridge hash".into(),
        ));
    };
    let system = i64::from(system_id);
    let observed_at = jobs::now();
    sqlx::query!(
        "INSERT INTO ra_copy_hash_observations
             (copy_id, system_id, file_sha256, ra_hash, engine_version, reader_version, validator_version, observed_at, raw_input)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (copy_id, system_id) DO UPDATE SET
               file_sha256 = excluded.file_sha256, ra_hash = excluded.ra_hash,
               engine_version = excluded.engine_version,
               reader_version = excluded.reader_version, validator_version = excluded.validator_version,
               observed_at = excluded.observed_at, raw_input = excluded.raw_input",
        copy_id,
        system,
        file_sha256,
        ra_hash,
        engine_version,
        reader_version,
        validator_version,
        observed_at,
        observation.raw_input,
    )
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn probe_source(
    read: &mut SqliteConnection,
    copy_id: &str,
) -> Result<Option<ProbeSource>> {
    Ok(sqlx::query_as!(
        ProbeSource,
        "SELECT root.id AS root_id, root.locator, root.windows_ntfs_identity, entry.relative_path, entry.size_bytes, entry.sha256, entry.availability
         FROM library_entries entry JOIN library_roots root ON root.id = entry.root_id
         WHERE entry.id = ? AND root.storage_kind = 'desktop_directory'",
        copy_id,
    )
    .fetch_optional(read)
    .await?)
}

pub(super) fn probe(copy_id: &str, system_id: u32, result: RaHashStatus) -> RaHashProbe {
    RaHashProbe {
        copy_id: copy_id.into(),
        system_id,
        result,
    }
}

pub(super) fn unmatched(copy_id: &str, system_id: u32, result: RaHashStatus) -> RaIdentification {
    RaIdentification {
        probe: probe(copy_id, system_id, result),
        identity: None,
    }
}

pub(super) async fn interpret(
    read: &mut SqliteConnection,
    copy_id: &str,
    system_id: u32,
) -> Result<RaIdentity> {
    let system = i64::from(system_id);
    let observation = sqlx::query_as!(
        RaObservation,
        r#"SELECT ra_hash, file_sha256, engine_version, reader_version, validator_version,
                  observed_at, raw_input AS "raw_input!: bool"
           FROM ra_copy_hash_observations WHERE copy_id = ? AND system_id = ?"#,
        copy_id,
        system,
    )
    .fetch_optional(&mut *read)
    .await?;
    let source = probe_source(read, copy_id).await?;
    let state = match source {
        None => RaIdentityState::CopyUnavailable,
        Some(_) if !supports_cartridge_system(system_id) => RaIdentityState::UnsupportedSystem,
        Some(source) if source.availability != "present" => RaIdentityState::CopyUnavailable,
        Some(source) => {
            match_ra_observation(read, system_id, &source.sha256, observation.as_ref()).await?
        }
    };
    Ok(RaIdentity {
        copy_id: copy_id.into(),
        system_id,
        observation,
        state,
    })
}

pub(super) async fn match_ra_observation(
    read: &mut SqliteConnection,
    system_id: u32,
    current_sha256: &str,
    observation: Option<&RaObservation>,
) -> Result<RaIdentityState> {
    let Some(saved) = observation else {
        return Ok(RaIdentityState::Unobserved);
    };
    if current_sha256 != saved.file_sha256 {
        return Ok(RaIdentityState::CopyChanged);
    }
    if saved.engine_version != VERSION {
        return Ok(RaIdentityState::EngineChanged);
    }
    if saved.reader_version != CartridgeSystem::reader_version_for_system(system_id)
        || saved.validator_version != VALIDATOR_REVISION
    {
        return Ok(RaIdentityState::ReaderChanged);
    }
    let mut candidates = ra_catalog::matches(read, i64::from(system_id), &saved.ra_hash).await?;
    if candidates.len() > 1 {
        return Ok(RaIdentityState::MultipleListings);
    }
    Ok(match candidates.pop() {
        Some(listing) => RaIdentityState::ListedCompatible { listing },
        None => RaIdentityState::Unknown,
    })
}

fn apple2_desktop_extension(path: &Path) -> Option<&'static str> {
    let extension = path.extension()?;
    if extension.eq_ignore_ascii_case("po") {
        Some("po")
    } else if extension.eq_ignore_ascii_case("2mg") || extension.eq_ignore_ascii_case("2img") {
        Some("2mg")
    } else {
        None
    }
}

fn matches_desktop_representation(cartridge: CartridgeSystem, path: &Path, bytes: &[u8]) -> bool {
    match cartridge {
        CartridgeSystem::Apple2 => apple2_desktop_extension(path).is_none_or(|expected| {
            !apple2_disk_extension(bytes).is_ok_and(|actual| actual != expected)
        }),
        CartridgeSystem::Msx => {
            let cassette = path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("cas"));
            cassette == msx_cassette_signature(bytes)
        }
        _ => true,
    }
}

fn analyze_cartridge(
    source: &ProbeSource,
    cartridge: CartridgeSystem,
    limits: ArchiveReadLimits,
    input: CartridgeRead,
) -> Result<CartridgeProbe> {
    if let Some(dsi) = cartridge.nintendo_ds_mode() {
        let result = match verified_seekable_cartridge(source, cartridge, dsi, limits, input)? {
            Ok((_, hash)) => computed_cartridge_hash(cartridge, hash, &source.sha256),
            Err(status) => status,
        };
        return Ok(result.into());
    }
    if matches!(input, CartridgeRead::ArduboyPackage) {
        let result = match verified_arduboy_package(source, limits)? {
            Ok((_, hash)) => computed_cartridge_hash(cartridge, hash, &source.sha256),
            Err(status) => status,
        };
        return Ok(result.into());
    }
    let size = match cartridge_source_size(source, limits)? {
        Ok(size) => size,
        Err(status) => return Ok(status.into()),
    };
    let Some(snapshot) = capture_verified_copy(
        Path::new(&source.locator),
        Path::new(&source.relative_path),
        size,
        &source.sha256,
        size as usize,
        source.windows_ntfs_identity.as_deref(),
        archive::probe_archive_signature,
    )?
    else {
        return Ok(RaHashStatus::CopyChanged.into());
    };
    let package_required = cartridge.requires_arduboy_package(&source.relative_path);
    let image = match snapshot {
        VerifiedCopyInput::Buffered(bytes) => {
            // Classify the fingerprint-verified bytes. The file can have a raw suffix
            // even when a reader must unpack a container.
            let raw_input = !archive::archive_signature(&bytes);
            if !input.supports_archive() && !raw_input {
                return Ok(RaHashStatus::UnsupportedFormat.into());
            }
            if matches!(input, CartridgeRead::DedicatedRaw)
                && !matches_desktop_representation(
                    cartridge,
                    Path::new(&source.relative_path),
                    &bytes,
                )
            {
                return Ok(RaHashStatus::UnsupportedFormat.into());
            }
            return Ok(CartridgeProbe {
                result: hash_verified_cartridge(
                    cartridge,
                    &bytes,
                    &source.sha256,
                    limits,
                    package_required,
                ),
                raw_input,
            });
        }
        VerifiedCopyInput::Seekable(_) if !input.supports_archive() => {
            return Ok(RaHashStatus::UnsupportedFormat.into());
        }
        VerifiedCopyInput::Seekable(file) => {
            match archive::read_cartridge_image(file, cartridge, limits) {
                Ok(bytes) => bytes,
                Err(reason) => return Ok(RaHashStatus::ArchiveRejected { reason }.into()),
            }
        }
    };
    Ok(CartridgeProbe {
        result: hash_cartridge_image(cartridge, &image, &source.sha256, limits, package_required),
        raw_input: false,
    })
}

fn verified_seekable_cartridge(
    source: &ProbeSource,
    cartridge: CartridgeSystem,
    dsi: bool,
    limits: ArchiveReadLimits,
    input: CartridgeRead,
) -> Result<std::result::Result<(File, String), RaHashStatus>> {
    let size = match cartridge_source_size(source, limits)? {
        Ok(size) => size,
        Err(status) => return Ok(Err(status)),
    };
    let Some(mut snapshot) = snapshot_verified_copy(
        Path::new(&source.locator),
        Path::new(&source.relative_path),
        size,
        &source.sha256,
        source.windows_ntfs_identity.as_deref(),
    )?
    else {
        return Ok(Err(RaHashStatus::CopyChanged));
    };
    if !input.supports_archive()
        && snapshot
            .rewind()
            .and_then(|()| archive::probe_archive_signature(&mut snapshot, size))
            .map_err(|source| Error::Io {
                path: std::env::temp_dir(),
                source,
            })?
    {
        return Ok(Err(RaHashStatus::UnsupportedFormat));
    }
    let mut image = match archive::seekable_cartridge_image(snapshot, cartridge, limits)? {
        Ok(image) => image,
        Err(reason) => return Ok(Err(RaHashStatus::ArchiveRejected { reason })),
    };
    Ok(hash_seekable_cartridge(&mut image, dsi)?.map(|hash| (image, hash)))
}

fn hash_seekable_cartridge(
    image: &mut File,
    dsi: bool,
) -> Result<std::result::Result<String, RaHashStatus>> {
    match hash_nintendo_ds(image, dsi) {
        Ok(hash) => Ok(Ok(hash)),
        Err(NintendoDsHashError::Cartridge(error)) => Ok(Err(rejected_cartridge(error))),
        Err(NintendoDsHashError::Read(source)) => Err(Error::Io {
            path: std::env::temp_dir(),
            source,
        }),
    }
}

fn cartridge_source_size(
    source: &ProbeSource,
    limits: ArchiveReadLimits,
) -> Result<std::result::Result<u64, RaHashStatus>> {
    let size = u64::try_from(source.size_bytes)
        .map_err(|_| Error::InvalidStoredValue("Negative library copy size".into()))?;
    let source_limit = limits.source_bytes.min(isize::MAX as u64 - 1);
    if size > source_limit {
        return Ok(Err(RaHashStatus::ArchiveRejected {
            reason: ArchiveReadError::ResourceLimit {
                resource: ArchiveResource::SourceBytes,
                limit: source_limit,
            },
        }));
    }
    Ok(Ok(size))
}

fn verified_arduboy_package(
    source: &ProbeSource,
    limits: ArchiveReadLimits,
) -> Result<std::result::Result<(Vec<u8>, String), RaHashStatus>> {
    // The manifest ZIP is the selected image. Bound its full size before
    // buffering and send it directly to the reader without unwrapping it.
    let size = match cartridge_source_size(source, limits)? {
        Ok(size) => size,
        Err(status) => return Ok(Err(status)),
    };
    if size > limits.decoded_bytes {
        return Ok(Err(RaHashStatus::ArchiveRejected {
            reason: ArchiveReadError::ResourceLimit {
                resource: ArchiveResource::DecodedBytes,
                limit: limits.decoded_bytes,
            },
        }));
    }
    let Some(bytes) = read_verified_copy(
        Path::new(&source.locator),
        Path::new(&source.relative_path),
        size,
        &source.sha256,
        size as usize,
        source.windows_ntfs_identity.as_deref(),
    )?
    else {
        return Ok(Err(RaHashStatus::CopyChanged));
    };
    Ok(
        hash_decoded_cartridge(CartridgeSystem::Arduboy, &bytes, limits, true)
            .map(|hash| (bytes, hash)),
    )
}

fn read_cartridge_source(
    source: &ProbeSource,
    limits: ArchiveReadLimits,
) -> Result<std::result::Result<Vec<u8>, RaHashStatus>> {
    let size = match cartridge_source_size(source, limits)? {
        Ok(size) => size,
        Err(status) => return Ok(Err(status)),
    };
    let source_limit = limits.source_bytes.min(isize::MAX as u64 - 1);
    let Some(bytes) = read_verified_copy(
        Path::new(&source.locator),
        Path::new(&source.relative_path),
        size,
        &source.sha256,
        source_limit as usize,
        source.windows_ntfs_identity.as_deref(),
    )?
    else {
        return Ok(Err(RaHashStatus::CopyChanged));
    };
    Ok(Ok(bytes))
}

pub(super) fn hash_verified_cartridge(
    cartridge: CartridgeSystem,
    bytes: &[u8],
    file_sha256: &str,
    limits: ArchiveReadLimits,
    package_required: bool,
) -> RaHashStatus {
    let image = match archive::image_with_limits(cartridge, bytes, limits) {
        Ok(image) => image,
        Err(reason) => return RaHashStatus::ArchiveRejected { reason },
    };
    hash_cartridge_image(cartridge, &image, file_sha256, limits, package_required)
}

pub(super) fn hash_cartridge_image(
    cartridge: CartridgeSystem,
    image: &[u8],
    file_sha256: &str,
    limits: ArchiveReadLimits,
    package_required: bool,
) -> RaHashStatus {
    match hash_decoded_cartridge(cartridge, image, limits, package_required) {
        Ok(ra_hash) => computed_cartridge_hash(cartridge, ra_hash, file_sha256),
        Err(status) => status,
    }
}

fn hash_decoded_cartridge(
    cartridge: CartridgeSystem,
    image: &[u8],
    limits: ArchiveReadLimits,
    package_required: bool,
) -> std::result::Result<String, RaHashStatus> {
    if matches!(cartridge, CartridgeSystem::Arduboy) && archive::zip_signature(image) {
        return archive::arduboy::hash_package(image, limits);
    }
    if package_required {
        return Err(RaHashStatus::UnsupportedFormat);
    }
    cartridge.hash(image).map_err(rejected_cartridge)
}

fn computed_cartridge_hash(
    cartridge: CartridgeSystem,
    ra_hash: String,
    file_sha256: &str,
) -> RaHashStatus {
    RaHashStatus::Computed {
        ra_hash,
        file_sha256: file_sha256.into(),
        engine_version: VERSION,
        reader_version: cartridge.reader_version(),
        validator_version: VALIDATOR_REVISION,
    }
}

fn rejected_cartridge(error: CartridgeHashError) -> RaHashStatus {
    match error {
        CartridgeHashError::UnsupportedFormat => RaHashStatus::UnsupportedFormat,
        CartridgeHashError::MalformedImage => RaHashStatus::RejectedImage,
        CartridgeHashError::EngineRejected => RaHashStatus::EngineRejected,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[tokio::test]
    async fn desktop_raw_checks_reject_archives_that_raden_can_identify() {
        use std::io::Write;
        use zip::{ZipWriter, write::SimpleFileOptions};

        let temp = tempfile::tempdir().unwrap();
        let sources = temp.path().join("cartridges");
        fs::create_dir(&sources).unwrap();
        let sega_8bit = |region| {
            let mut bytes = vec![0; 0x8000];
            bytes[0x7ff0..0x7ff8].copy_from_slice(b"TMR SEGA");
            bytes[0x7fff] = region;
            bytes
        };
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
        let mut lynx = vec![0; 64 + 8192];
        lynx[..4].copy_from_slice(b"LYNX");
        lynx[4..6].copy_from_slice(&0x100_u16.to_le_bytes());
        lynx[8..10].copy_from_slice(&1_u16.to_le_bytes());
        let mut jaguar = vec![0; 0x2002];
        jaguar[0x400..0x408].copy_from_slice(&[4, 4, 4, 4, 0, 0x80, 0x20, 0]);
        jaguar[0x2000..].copy_from_slice(&[0x60, 0xfe]);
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
        let mut virtual_boy = vec![0; 256];
        virtual_boy[0] = 0x53;
        virtual_boy[255] = 0x37;
        let mut pokemon_mini = vec![0; 0x21d0 + 17];
        pokemon_mini[0x2100..0x2102].copy_from_slice(b"MN");
        pokemon_mini[0x21a4..0x21ac].copy_from_slice(b"NINTENDO");
        let mut cpc = vec![0; 768];
        let cpc_magic = b"MV - CPCEMU Disk-File\r\nDisk-Info\r\n";
        cpc[..cpc_magic.len()].copy_from_slice(cpc_magic);
        cpc[0x30..0x34].copy_from_slice(&[1, 1, 0, 2]);
        cpc[256..268].copy_from_slice(b"Track-Info\r\n");
        cpc[256 + 0x14..256 + 0x16].copy_from_slice(&[1, 1]);
        cpc[256 + 0x18..256 + 0x20].copy_from_slice(&[0, 0, 0xc1, 1, 0, 0, 0, 1]);
        let mut apple2 = vec![0; 35 * 16 * 256];
        let catalog = 17 * 16 * 256;
        apple2[catalog + 1..catalog + 4].copy_from_slice(&[17, 15, 3]);
        apple2[catalog + 0x27] = 122;
        apple2[catalog + 0x34..catalog + 0x38].copy_from_slice(&[35, 16, 0, 1]);
        for sector in 2_u8..16 {
            let offset = catalog + usize::from(sector) * 256;
            apple2[offset + 1..offset + 3].copy_from_slice(&[17, sector - 1]);
        }
        let cases = [
            ("Game.SMS", MASTER_SYSTEM_ID, sega_8bit(0x4c)),
            ("Game.GG", GAME_GEAR_SYSTEM_ID, sega_8bit(0x6c)),
            ("Game.32X", SEGA32X_SYSTEM_ID, sega_32x),
            ("Game.SG", SG1000_SYSTEM_ID, sg_1000),
            ("Game.A26", ATARI2600_SYSTEM_ID, atari_2600),
            ("Game.A78", ATARI7800_SYSTEM_ID, atari_7800),
            ("Game.LNX", ATARI_LYNX_SYSTEM_ID, lynx),
            ("Game.JAG", ATARI_JAGUAR_SYSTEM_ID, jaguar),
            ("Game.NGPC", NEO_GEO_POCKET_SYSTEM_ID, pocket),
            ("Game.WSC", WONDERSWAN_SYSTEM_ID, wonderswan),
            ("Game.VBOY", VIRTUAL_BOY_SYSTEM_ID, virtual_boy),
            ("Game.MIN", POKEMON_MINI_SYSTEM_ID, pokemon_mini),
            ("CPC.DSK", AMSTRAD_CPC_SYSTEM_ID, cpc),
            ("Apple II.DSK", APPLE_II_SYSTEM_ID, apple2),
        ];
        for (name, _, bytes) in &cases {
            let mut package = ZipWriter::new(fs::File::create(sources.join(name)).unwrap());
            package
                .start_file(*name, SimpleFileOptions::default())
                .unwrap();
            package.write_all(bytes).unwrap();
            package.finish().unwrap();
        }
        let library = Library::open(temp.path().join("workspace/library.sqlite3"))
            .await
            .unwrap();
        library.scan(&sources).await.unwrap();
        let entries = library.snapshot().await.unwrap().entries;
        for (name, system_id, _) in cases {
            let copy = entries
                .iter()
                .find(|entry| entry.file_name == name)
                .unwrap();
            let rejected = library
                .identify_desktop_ra_copy(&copy.id, system_id)
                .await
                .unwrap();
            assert!(matches!(
                rejected.probe.result,
                RaHashStatus::UnsupportedFormat
            ));
            assert!(rejected.identity.is_none());
            assert!(
                library
                    .ra_identity(&copy.id, system_id)
                    .await
                    .unwrap()
                    .observation
                    .is_none()
            );

            let supported = library.identify_ra_copy(&copy.id, system_id).await.unwrap();
            assert!(matches!(
                supported.probe.result,
                RaHashStatus::Computed { .. }
            ));
            let previous = supported.identity.unwrap().observation.unwrap();
            let rejected = library
                .identify_desktop_ra_copy(&copy.id, system_id)
                .await
                .unwrap();
            assert!(matches!(
                rejected.probe.result,
                RaHashStatus::UnsupportedFormat
            ));
            let saved = library
                .ra_identity(&copy.id, system_id)
                .await
                .unwrap()
                .observation
                .unwrap();
            assert_eq!(saved.observed_at, previous.observed_at);
            assert_eq!(saved.ra_hash, previous.ra_hash);
        }
    }

    #[tokio::test]
    async fn desktop_famicom_disk_check_accepts_raw_images_and_refuses_renamed_archives() {
        use std::io::Write;
        use zip::{ZipWriter, write::SimpleFileOptions};

        let temp = tempfile::tempdir().unwrap();
        let disks = temp.path().join("disks");
        fs::create_dir(&disks).unwrap();
        let mut first = vec![0; 65_500];
        first[..15].copy_from_slice(b"\x01*NINTENDO-HVC*");
        *first.last_mut().unwrap() = 0x81;
        let mut second = first.clone();
        *second.last_mut().unwrap() = 0x42;
        let raw = [first, second].concat();
        fs::write(disks.join("Game.FDS"), &raw).unwrap();
        let mut archive = ZipWriter::new(fs::File::create(disks.join("Archive.FDS")).unwrap());
        archive
            .start_file("Game.fds", SimpleFileOptions::default())
            .unwrap();
        archive.write_all(&raw).unwrap();
        archive.finish().unwrap();
        let library = Library::open(temp.path().join("workspace/library.sqlite3"))
            .await
            .unwrap();
        library.scan(&disks).await.unwrap();
        let entries = library.snapshot().await.unwrap().entries;
        let image = entries
            .iter()
            .find(|entry| entry.file_name == "Game.FDS")
            .unwrap();
        let wrapped = entries
            .iter()
            .find(|entry| entry.file_name == "Archive.FDS")
            .unwrap();

        let checked = library
            .identify_desktop_ra_copy(&image.id, FAMICOM_DISK_SYSTEM_ID)
            .await
            .unwrap();
        let state = checked.identity.unwrap().observation.unwrap();
        assert_eq!(state.ra_hash, "883ab3c7dfcc02d19d0e428dd43f098e");
        assert_eq!(state.file_sha256, image.sha256);
        let rejected = library
            .identify_desktop_ra_copy(&wrapped.id, FAMICOM_DISK_SYSTEM_ID)
            .await
            .unwrap();
        assert!(matches!(
            rejected.probe.result,
            RaHashStatus::UnsupportedFormat
        ));
        assert!(rejected.identity.is_none());
        assert!(
            library
                .ra_identity(&wrapped.id, FAMICOM_DISK_SYSTEM_ID)
                .await
                .unwrap()
                .observation
                .is_none()
        );

        let supported = library
            .probe_ra_hash(&wrapped.id, FAMICOM_DISK_SYSTEM_ID)
            .await
            .unwrap();
        assert!(
            matches!(supported.result, RaHashStatus::Computed { ra_hash, .. } if ra_hash == state.ra_hash)
        );
        assert_eq!(fs::read(disks.join("Game.FDS")).unwrap(), raw);
    }

    #[tokio::test]
    async fn rebind_during_a_probe_cannot_publish_the_old_hash_for_the_copy_id() {
        let temp = tempfile::tempdir().unwrap();
        let original = temp.path().join("original");
        let replacement = temp.path().join("replacement");
        fs::create_dir(&original).unwrap();
        fs::create_dir(&replacement).unwrap();
        let mut image = vec![0; 16 + 16_384];
        image[..4].copy_from_slice(b"NES\x1a");
        image[4] = 1;
        let original_file = original.join("copy.nes");
        fs::write(&original_file, &image).unwrap();
        image[16] = 9;
        fs::write(replacement.join("copy.nes"), image).unwrap();

        let library = Library::open(temp.path().join("workspace/library.sqlite3"))
            .await
            .unwrap();
        let scan = library.scan(&original).await.unwrap();
        let copy_id = library.snapshot().await.unwrap().entries.remove(0).id;
        let old_source = probe_source(&mut library.pool.acquire().await.unwrap(), &copy_id)
            .await
            .unwrap()
            .unwrap();
        let old_result = analyze_cartridge(
            &old_source,
            CartridgeSystem::Nes,
            ArchiveReadLimits::default(),
            CartridgeRead::RawOrArchive,
        )
        .unwrap();
        assert!(matches!(old_result.result, RaHashStatus::Computed { .. }));

        library
            .rebind_root(&scan.root_id, &replacement)
            .await
            .unwrap();
        assert_eq!(library.snapshot().await.unwrap().entries[0].id, copy_id);
        assert_eq!(fs::read(&original_file).unwrap()[16], 0);
        let current = library
            .identify_ra_copy(&copy_id, NES_SYSTEM_ID)
            .await
            .unwrap()
            .identity
            .unwrap()
            .observation
            .unwrap();
        assert_ne!(old_source.sha256, current.file_sha256);

        for result in [old_result, RaHashStatus::RejectedImage.into()] {
            let rejected = library
                .publish_ra_probe(&copy_id, NES_SYSTEM_ID, &old_source, result)
                .await
                .unwrap();
            assert!(matches!(rejected.probe.result, RaHashStatus::CopyChanged));
            assert!(rejected.identity.is_none());
        }
        let saved = library
            .ra_identity(&copy_id, NES_SYSTEM_ID)
            .await
            .unwrap()
            .observation
            .unwrap();
        assert_eq!(saved.file_sha256, current.file_sha256);
        assert_eq!(saved.ra_hash, current.ra_hash);
        assert_eq!(saved.observed_at, current.observed_at);
    }
}

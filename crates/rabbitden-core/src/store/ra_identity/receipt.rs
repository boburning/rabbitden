use super::{
    ArchiveReadError, ArchiveReadLimitOverrides, ArchiveReadLimits, ArchiveResource,
    CartridgeSystem, RaHashStatus, hash_decoded_cartridge, hash_seekable_cartridge,
    preparation::{PatchInput, RecordedRebuild, valid_ips_source_sha256},
};
use crate::{
    Error, Library, RaListingMatch, RaPreparation, RaPreparedCopy, RaPreparedCopyOpen,
    RaPreparedCopyOpenRequest, Result,
    backup::{StagedOutput, available_destination, file_error},
    jobs,
    paths::{open_no_follow, workspace_files},
    scanner::{VerifiedCopyInput, read_verified_copy, snapshot_verified_copy},
};
use rabbitden_rcheevos::{VALIDATOR_REVISION, VERSION};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::SqliteConnection;
use std::{
    fs,
    io::{self, Read as _, Write as _},
    marker::PhantomData,
    path::{Path, PathBuf},
};

const MAX_RECEIPT_BYTES: usize = 64 * 1024;

mod history;
mod placement;
pub(in crate::store) use history::check_prepared_relink;
pub use history::{
    RaPreparedCopyHistoryCursor, RaPreparedCopyHistoryItem, RaPreparedCopyHistoryPage,
    RaSavedPreparedCopyRegistration, RaSavedPreparedCopyStatus, RaSavedPreparedRelink,
};
pub(super) use placement::{RecordedPlacement, bind_prepared_output};
pub(in crate::store) use placement::{prepared_destination_alias, prepared_destination_recorded};

#[derive(Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
enum SavedReceipt {
    Prepared {
        #[serde(deserialize_with = "read_receipt_object")]
        copy: RecordedCartridge,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RecordedCartridge {
    copy_id: String,
    system_id: u32,
    output_sha256: String,
    output_bytes: u64,
    ra_hash: String,
    engine_version: String,
    reader_version: String,
    validator_version: String,
}

#[derive(Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
enum ExportableReceipt {
    Prepared {
        #[serde(deserialize_with = "read_receipt_object")]
        copy: ExportableCartridge,
    },
}

impl ExportableReceipt {
    fn parse(bytes: &[u8]) -> Result<Self> {
        check_receipt_size(bytes)?;
        let mut decoder = serde_json::Deserializer::from_slice(bytes);
        let invalid_object = |_| invalid("Expected a successful preparation receipt object");
        let parsed = read_receipt_object(&mut decoder).map_err(invalid_object)?;
        decoder.end().map_err(invalid_object)?;
        Ok(parsed)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExportableCartridge {
    #[serde(flatten)]
    recorded: RecordedCartridge,
    source_sha256: String,
    output: PathBuf,
    #[serde(deserialize_with = "read_receipt_object")]
    listing: RaListingMatch,
}

impl ExportableCartridge {
    fn validate(&self) -> Result<CartridgeSystem> {
        let cartridge = recorded_cartridge_system(&self.recorded)?;
        if !is_hex(&self.source_sha256, 64)
            || self.output.file_name().is_none()
            || self.listing.page_game_id == 0
            || self.listing.title.trim().is_empty()
            || self.listing.source_url.trim().is_empty()
            || self.listing.captured_at.trim().is_empty()
            || !is_hex(&self.listing.capture_sha256, 64)
            || [
                &self.recorded.engine_version,
                &self.recorded.reader_version,
                &self.recorded.validator_version,
            ]
            .iter()
            .any(|revision| revision.trim().is_empty())
        {
            return Err(invalid(
                "The preparation receipt has incomplete source or listing evidence",
            ));
        }
        Ok(cartridge)
    }

    fn into_open_request(self) -> Option<RaPreparedCopyOpenRequest> {
        Some(RaPreparedCopyOpenRequest {
            source_copy_id: self.recorded.copy_id,
            source_sha256: self.source_sha256,
            output: self.output,
            output_sha256: self.recorded.output_sha256,
            output_bytes: u32::try_from(self.recorded.output_bytes).ok()?,
            ra_hash: self.recorded.ra_hash,
            system_id: self.recorded.system_id,
            page_game_id: self.listing.page_game_id,
            listing_capture_sha256: self.listing.capture_sha256,
        })
    }
}

/// A local patch format supported when rebuilding a recorded NES copy.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "lowercase")]
pub enum RaLocalNesPatchFormat {
    Bps,
    Ips,
}

/// The recorded recipe that can rebuild a missing copy.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RaPreparedCopyRecovery {
    FromOriginal,
    LocalNes { format: RaLocalNesPatchFormat },
    CatalogBps,
}

#[derive(Deserialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RaPreparedCopyRecoveryInput {
    FromOriginal,
    LocalNes {
        format: RaLocalNesPatchFormat,
        patch: PathBuf,
    },
    CatalogBps,
}

enum RecordedRecipe<'a> {
    FromOriginal,
    LocalBps,
    LocalIps(&'a str),
    CatalogBps,
}

impl RecordedRecipe<'_> {
    fn route(&self) -> RaPreparedCopyRecovery {
        use RaLocalNesPatchFormat::{Bps, Ips};
        match self {
            Self::FromOriginal => RaPreparedCopyRecovery::FromOriginal,
            Self::LocalBps => RaPreparedCopyRecovery::LocalNes { format: Bps },
            Self::LocalIps(_) => RaPreparedCopyRecovery::LocalNes { format: Ips },
            Self::CatalogBps => RaPreparedCopyRecovery::CatalogBps,
        }
    }

    fn input(self, input: RaPreparedCopyRecoveryInput) -> Option<RecordedRebuild> {
        use RaLocalNesPatchFormat::{Bps, Ips};
        use RaPreparedCopyRecoveryInput::{CatalogBps, FromOriginal, LocalNes};
        match (self, input) {
            (Self::FromOriginal, FromOriginal) => Some(RecordedRebuild::Local(None)),
            (Self::LocalBps, LocalNes { format: Bps, patch }) => {
                Some(RecordedRebuild::Local(Some(PatchInput::LocalBps(patch))))
            }
            (Self::LocalIps(source_sha256), LocalNes { format: Ips, patch }) => {
                Some(RecordedRebuild::Local(Some(PatchInput::LocalIps {
                    path: patch,
                    source_sha256: source_sha256.to_owned(),
                })))
            }
            (Self::CatalogBps, CatalogBps) => Some(RecordedRebuild::CatalogBps),
            _ => None,
        }
    }
}

struct ParsedPreparationReceipt {
    copy: ExportableCartridge,
    cartridge: CartridgeSystem,
    contents: Value,
    fingerprint: String,
}

impl ParsedPreparationReceipt {
    fn parse(bytes: &[u8]) -> Result<Self> {
        let ExportableReceipt::Prepared { copy } = ExportableReceipt::parse(bytes)?;
        let cartridge = copy.validate()?;
        let mut contents: Value = serde_json::from_slice(bytes)?;
        let fingerprint = receipt_fingerprint(&mut contents)?;
        Ok(Self {
            copy,
            cartridge,
            contents,
            fingerprint,
        })
    }

    fn from_workspace_row(
        bytes: &[u8],
        source_copy_id: &str,
        output_path: &str,
        fingerprint: &str,
    ) -> Result<Self> {
        let receipt = Self::parse(bytes)?;
        if receipt.copy.recorded.copy_id != source_copy_id
            || receipt.copy.output.to_str() != Some(output_path)
            || receipt.fingerprint != fingerprint
        {
            return Err(invalid(
                "The saved preparation receipt differs from its workspace record",
            ));
        }
        Ok(receipt)
    }

    fn recorded_recipe(&self) -> Option<RecordedRecipe<'_>> {
        let Some(patch) = self.contents.pointer("/copy/patch") else {
            return Some(RecordedRecipe::FromOriginal);
        };
        let patch = patch.as_object()?;
        let format = patch.get("format")?.as_str()?;
        if let Some(catalog) = patch.get("catalog") {
            return (cfg!(feature = "ra-web-api")
                && format == "bps"
                && catalog["targetRaHash"].as_str() == Some(self.copy.recorded.ra_hash.as_str())
                && catalog["downloadUrl"]
                    .as_str()
                    .is_some_and(|url| !url.is_empty()))
            .then_some(RecordedRecipe::CatalogBps);
        }
        if !matches!(self.cartridge, CartridgeSystem::Nes) {
            return None;
        }
        match format {
            "bps" => Some(RecordedRecipe::LocalBps),
            "ips" => patch
                .get("inputSha256")?
                .as_str()
                .filter(|digest| valid_ips_source_sha256(digest))
                .map(RecordedRecipe::LocalIps),
            _ => None,
        }
    }
}

async fn parse_exported_preparation_receipt(receipt: &Path) -> Result<ParsedPreparationReceipt> {
    let receipt = receipt.to_owned();
    tokio::task::spawn_blocking(move || {
        ParsedPreparationReceipt::parse(&read_receipt_bytes(&receipt)?)
    })
    .await?
}

fn read_receipt_object<'de, D, T>(decoder: D) -> std::result::Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct ReceiptObject<T>(PhantomData<T>);

    impl<'de, T: Deserialize<'de>> serde::de::Visitor<'de> for ReceiptObject<T> {
        type Value = T;

        fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("a preparation receipt object")
        }

        fn visit_map<A: serde::de::MapAccess<'de>>(
            self,
            fields: A,
        ) -> std::result::Result<Self::Value, A::Error> {
            T::deserialize(serde::de::value::MapAccessDeserializer::new(fields))
        }
    }

    decoder.deserialize_map(ReceiptObject(PhantomData))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPreparedVerification {
    pub copy_id: String,
    pub system_id: u32,
    pub expected_sha256: String,
    #[serde(flatten)]
    pub state: RaPreparedVerificationState,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RaPreparedVerificationState {
    Verified { ra_hash: String },
    OutputMissing,
    OutputChanged,
    EngineChanged,
    ReaderChanged,
    IdentityMismatch { expected: String, actual: String },
    UnsupportedCartridge { reason: RaHashStatus },
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaPreparedReceiptExport {
    pub output: PathBuf,
    pub directory_sync_error: Option<String>,
}

impl Library {
    /// Reopen a recorded output without running its preparation again.
    pub async fn open_prepared_copy_receipt(
        &self,
        receipt: &Path,
        source_copy_id: &str,
        source_sha256: &str,
    ) -> Result<RaPreparedCopyOpen> {
        let parsed = parse_exported_preparation_receipt(receipt).await?;
        self.open_parsed_preparation_receipt(parsed, source_copy_id, source_sha256)
            .await
    }

    async fn open_parsed_preparation_receipt(
        &self,
        parsed: ParsedPreparationReceipt,
        source_copy_id: &str,
        source_sha256: &str,
    ) -> Result<RaPreparedCopyOpen> {
        let ParsedPreparationReceipt {
            copy,
            cartridge,
            fingerprint,
            ..
        } = parsed;

        if copy.recorded.copy_id != source_copy_id {
            return Ok(RaPreparedCopyOpen::ReceiptForAnotherSource);
        }
        if copy.source_sha256 != source_sha256 {
            return Ok(RaPreparedCopyOpen::SourceChanged);
        }
        if changed_version(&copy.recorded, cartridge).is_some() {
            return Ok(RaPreparedCopyOpen::ReceiptVersionChanged);
        }
        let Some(mut request) = copy.into_open_request() else {
            return Ok(RaPreparedCopyOpen::ReadLimitExceeded);
        };
        let mut read = self.pool.acquire().await?;
        let Some(placement) = RecordedPlacement::find(
            &mut read,
            &request.source_copy_id,
            &request.output,
            &fingerprint,
        )
        .await?
        else {
            return Ok(RaPreparedCopyOpen::ReceiptNotRecorded);
        };
        drop(read);
        request.output = placement.destination().to_owned();
        self.open_prepared_copy(request, true, Some(&placement))
            .await
    }

    /// Rebuild a missing output from its workspace receipt and recorded recipe.
    pub async fn rebuild_prepared_copy(
        &self,
        receipt: &Path,
        input: RaPreparedCopyRecoveryInput,
    ) -> Result<RaPreparation> {
        let parsed = parse_exported_preparation_receipt(receipt).await?;
        self.rebuild_parsed_prepared_copy(parsed, input).await
    }

    async fn rebuild_parsed_prepared_copy(
        &self,
        parsed: ParsedPreparationReceipt,
        input: RaPreparedCopyRecoveryInput,
    ) -> Result<RaPreparation> {
        let recipe = parsed
            .recorded_recipe()
            .and_then(|recorded| recorded.input(input))
            .ok_or_else(|| invalid("Choose the rebuild method recorded in this receipt"))?;
        let ParsedPreparationReceipt {
            copy,
            cartridge,
            contents,
            fingerprint,
        } = parsed;
        if changed_version(&copy.recorded, cartridge).is_some() {
            return Err(invalid(
                "The receipt uses a different cartridge check version",
            ));
        }
        let mut request = copy
            .into_open_request()
            .ok_or_else(|| invalid("The receipt exceeds the preparation size limit"))?;
        let mut read = self.pool.acquire().await?;
        let placement = RecordedPlacement::find(
            &mut read,
            &request.source_copy_id,
            &request.output,
            &fingerprint,
        )
        .await?
        .ok_or_else(|| invalid("Choose a preparation receipt recorded in this workspace"))?;
        drop(read);
        request.output = placement.destination().to_owned();
        self.prepare_recorded_copy(request, recipe, contents, placement)
            .await
    }

    /// Save the full recorded preparation receipt without replacing another file.
    pub async fn export_prepared_copy_receipt(
        &self,
        receipt_json: String,
        destination: &Path,
    ) -> Result<RaPreparedReceiptExport> {
        let destination = destination.to_owned();
        let database = self.database_path.clone();
        tokio::task::spawn_blocking(move || {
            let ExportableReceipt::Prepared { copy } =
                ExportableReceipt::parse(receipt_json.as_bytes())?;
            copy.validate()?;
            write_prepared_copy_receipt(receipt_json.as_bytes(), &destination, &database)
        })
        .await?
    }
}

fn write_prepared_copy_receipt(
    receipt_json: &[u8],
    destination: &Path,
    database: &Path,
) -> Result<RaPreparedReceiptExport> {
    if !destination
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("json"))
    {
        return Err(invalid("Choose a filename ending in .json"));
    }
    let output = available_destination(destination)?;
    if workspace_files(database).contains(&output) {
        return Err(Error::BackupDestinationInUse(output));
    }
    if output.to_str().is_none() {
        return Err(Error::UnsupportedPath(output));
    }
    let staged = StagedOutput::new(output.parent().unwrap_or(&output))?;
    staged
        .file()
        .write_all(receipt_json)
        .map_err(|error| file_error(staged.path(), error))?;
    let directory_sync_error = staged
        .publish_with_directory_sync(&output)?
        .map(|error| error.to_string());
    Ok(RaPreparedReceiptExport {
        output,
        directory_sync_error,
    })
}

/// Confirm that the exact original bytes were used by a workspace preparation.
pub(in crate::store) async fn prepared_source_recorded(
    read: &mut SqliteConnection,
    source_copy_id: &str,
    source_sha256: &str,
) -> Result<bool> {
    const PAGE_SIZE: usize = 12;

    let max_bytes = MAX_RECEIPT_BYTES as i64;
    let page_size = PAGE_SIZE as i64;
    let mut after = String::new();
    loop {
        let rows = sqlx::query!(
            r#"SELECT output_path, receipt_sha256, receipt_json AS "receipt_json!"
               FROM prepared_copy_receipts
               WHERE source_copy_id = ? AND output_path > ? AND length(receipt_json) <= ?
               ORDER BY output_path LIMIT ?"#,
            source_copy_id,
            after,
            max_bytes,
            page_size,
        )
        .fetch_all(&mut *read)
        .await?;
        for row in &rows {
            if ParsedPreparationReceipt::from_workspace_row(
                &row.receipt_json,
                source_copy_id,
                &row.output_path,
                &row.receipt_sha256,
            )
            .is_ok_and(|receipt| receipt.copy.source_sha256 == source_sha256)
            {
                return Ok(true);
            }
        }
        let Some(last) = rows.into_iter().nth(PAGE_SIZE - 1) else {
            return Ok(false);
        };
        after = last.output_path;
    }
}

pub(super) async fn record_prepared_receipt(
    transaction: &mut SqliteConnection,
    copy: &RaPreparedCopy,
) -> Result<()> {
    let output = copy
        .output
        .to_str()
        .ok_or_else(|| Error::UnsupportedPath(copy.output.clone()))?;
    let mut receipt = serde_json::json!({
        "state": "prepared",
        "copy": serde_json::to_value(copy)?,
    });
    let fingerprint = receipt_fingerprint(&mut receipt)?;
    let receipt_json = serde_json::to_vec(&receipt)?;
    check_receipt_size(&receipt_json)?;
    let recorded_at = jobs::now();
    sqlx::query!(
        "INSERT INTO prepared_copy_receipts (source_copy_id, output_path, receipt_sha256, recorded_at, receipt_json)
         VALUES (?, ?, ?, ?, ?)",
        copy.copy_id,
        output,
        fingerprint,
        recorded_at,
        receipt_json,
    )
    .execute(transaction)
    .await?;
    Ok(())
}

fn receipt_fingerprint(receipt: &mut Value) -> Result<String> {
    // Export may reformat the JSON. Bind its evidence rather than whitespace or key order.
    receipt.sort_all_objects();
    Ok(hex::encode(Sha256::digest(serde_json::to_vec(receipt)?)))
}

/// Verify a receipt using its system's defaults and the supplied budget overrides.
/// Compare the selected file with its saved preparation result without reading a workspace.
pub async fn verify_prepared_copy_with_limit_overrides(
    receipt: &Path,
    candidate: &Path,
    overrides: ArchiveReadLimitOverrides,
) -> Result<RaPreparedVerification> {
    let (receipt, candidate) = (receipt.to_owned(), candidate.to_owned());
    tokio::task::spawn_blocking(move || {
        verify_receipt(read_receipt(&receipt)?, &candidate, overrides)
    })
    .await?
}

pub(super) fn verify_batch_receipt(
    receipt: &serde_json::Value,
    candidate: &Path,
    overrides: ArchiveReadLimitOverrides,
) -> Result<RaPreparedVerification> {
    let receipt = SavedReceipt::deserialize(receipt)
        .map_err(|_| invalid("Expected a successful RADen preparation receipt"))?;
    verify_receipt(receipt, candidate, overrides)
}

fn verify_receipt(
    receipt: SavedReceipt,
    candidate: &Path,
    overrides: ArchiveReadLimitOverrides,
) -> Result<RaPreparedVerification> {
    let SavedReceipt::Prepared { copy } = receipt;
    let cartridge = recorded_cartridge_system(&copy)?;
    let state = match changed_version(&copy, cartridge) {
        Some(changed) => changed,
        None => {
            let limits = overrides.resolve(ArchiveReadLimits::for_seekable_desktop(copy.system_id));
            verify_candidate(candidate, &copy, cartridge, limits)?
        }
    };
    Ok(RaPreparedVerification {
        copy_id: copy.copy_id,
        system_id: copy.system_id,
        expected_sha256: copy.output_sha256,
        state,
    })
}

fn changed_version(
    copy: &RecordedCartridge,
    cartridge: CartridgeSystem,
) -> Option<RaPreparedVerificationState> {
    if copy.engine_version != VERSION {
        Some(RaPreparedVerificationState::EngineChanged)
    } else if copy.reader_version != cartridge.reader_version()
        || copy.validator_version != VALIDATOR_REVISION
    {
        Some(RaPreparedVerificationState::ReaderChanged)
    } else {
        None
    }
}

fn recorded_cartridge_system(copy: &RecordedCartridge) -> Result<CartridgeSystem> {
    let Some(cartridge) = CartridgeSystem::for_system(copy.system_id) else {
        return Err(invalid("Unsupported receipt system"));
    };
    if copy.copy_id.is_empty()
        || copy.output_bytes == 0
        || !is_hex(&copy.output_sha256, 64)
        || !is_hex(&copy.ra_hash, 32)
    {
        return Err(invalid("The receipt has invalid cartridge evidence"));
    }
    Ok(cartridge)
}

fn verify_candidate(
    candidate: &Path,
    copy: &RecordedCartridge,
    cartridge: CartridgeSystem,
    limits: ArchiveReadLimits,
) -> Result<RaPreparedVerificationState> {
    use RaPreparedVerificationState::{
        IdentityMismatch, OutputChanged, OutputMissing, UnsupportedCartridge, Verified,
    };

    // Leave one byte within Vec's capacity range for the excess-data check.
    let decoded_limit = limits.decoded_bytes.min(isize::MAX as u64 - 1);
    if copy.output_bytes > decoded_limit {
        return Ok(UnsupportedCartridge {
            reason: RaHashStatus::ArchiveRejected {
                reason: ArchiveReadError::ResourceLimit {
                    resource: ArchiveResource::DecodedBytes,
                    limit: decoded_limit,
                },
            },
        });
    }

    // Check the original spelling before splitting it. Path components omit trailing
    // directory syntax such as `cartridge.nes/.`.
    match fs::symlink_metadata(candidate) {
        Ok(metadata) if metadata.is_file() => {}
        Ok(_) => return Ok(OutputChanged),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(OutputMissing),
        Err(error) if error.kind() == io::ErrorKind::NotADirectory => return Ok(OutputChanged),
        Err(error) => return Err(file_error(candidate, error)),
    }
    let absolute = std::path::absolute(candidate).map_err(|error| file_error(candidate, error))?;
    let (Some(parent), Some(name)) = (absolute.parent(), absolute.file_name()) else {
        return Err(file_error(
            candidate,
            io::Error::new(io::ErrorKind::InvalidInput, "Choose a cartridge file"),
        ));
    };
    let root = match candidate_root(parent, candidate)? {
        Ok(root) => root,
        Err(state) => return Ok(state),
    };
    let snapshot = if cartridge.nintendo_ds_mode().is_some() {
        snapshot_verified_copy(
            &root,
            Path::new(name),
            copy.output_bytes,
            &copy.output_sha256,
            None,
        )
        .map(|file| file.map(VerifiedCopyInput::Seekable))
    } else {
        read_verified_copy(
            &root,
            Path::new(name),
            copy.output_bytes,
            &copy.output_sha256,
            decoded_limit as usize,
            None,
        )
        .map(|bytes| bytes.map(VerifiedCopyInput::Buffered))
    };
    let snapshot = match snapshot {
        Ok(Some(snapshot)) => snapshot,
        Ok(None) => return Ok(OutputChanged),
        Err(Error::ScanSource { source, .. }) if source.kind() == io::ErrorKind::NotFound => {
            return Ok(OutputMissing);
        }
        Err(error) => return Err(error),
    };
    match candidate_root(parent, candidate)? {
        Ok(current) if current == root => {}
        Ok(_) => return Ok(OutputChanged),
        Err(state) => return Ok(state),
    }
    let hash = match snapshot {
        VerifiedCopyInput::Buffered(bytes) => {
            hash_decoded_cartridge(cartridge, &bytes, limits, false)
        }
        VerifiedCopyInput::Seekable(mut file) => {
            hash_seekable_cartridge(&mut file, matches!(cartridge, CartridgeSystem::NintendoDsi))?
        }
    };
    Ok(match hash {
        Ok(ra_hash) if ra_hash == copy.ra_hash => Verified { ra_hash },
        Ok(actual) => IdentityMismatch {
            expected: copy.ra_hash.clone(),
            actual,
        },
        Err(reason) => UnsupportedCartridge { reason },
    })
}

fn candidate_root(
    parent: &Path,
    candidate: &Path,
) -> Result<std::result::Result<std::path::PathBuf, RaPreparedVerificationState>> {
    use RaPreparedVerificationState::{OutputChanged, OutputMissing};
    match fs::canonicalize(parent) {
        Ok(root) => Ok(Ok(root)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Err(OutputMissing)),
        Err(error) if error.kind() == io::ErrorKind::NotADirectory => Ok(Err(OutputChanged)),
        Err(error) => Err(file_error(candidate, error)),
    }
}

fn read_receipt(path: &Path) -> Result<SavedReceipt> {
    parse_receipt(&read_receipt_bytes(path)?)
}

fn read_receipt_bytes(path: &Path) -> Result<Vec<u8>> {
    let file = open_no_follow(path).map_err(|error| file_error(path, error))?;
    if !file
        .metadata()
        .map_err(|error| file_error(path, error))?
        .is_file()
    {
        return Err(invalid("Choose a regular receipt file"));
    }
    let mut bytes = Vec::new();
    file.take(MAX_RECEIPT_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| file_error(path, error))?;
    Ok(bytes)
}

fn parse_receipt(bytes: &[u8]) -> Result<SavedReceipt> {
    check_receipt_size(bytes)?;
    serde_json::from_slice(bytes)
        .map_err(|_| invalid("Expected a successful RADen preparation receipt"))
}

fn check_receipt_size(bytes: &[u8]) -> Result<()> {
    if bytes.len() > MAX_RECEIPT_BYTES {
        return Err(invalid("The preparation receipt exceeds 64 KiB"));
    }
    Ok(())
}

fn is_hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn invalid(message: &str) -> Error {
    Error::InvalidStoredValue(message.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn removed_parent_alias_reports_missing_even_while_original_output_remains() {
        let temp = tempfile::tempdir().unwrap();
        let parent = temp.path().join("real");
        let alias = temp.path().join("alias");
        let selected = alias.join("prepared.nds");
        fs::create_dir(&parent).unwrap();
        fs::write(parent.join("prepared.nds"), b"output").unwrap();
        std::os::unix::fs::symlink(&parent, &alias).unwrap();
        assert!(candidate_root(&alias, &selected).unwrap().is_ok());

        fs::remove_file(&alias).unwrap();
        assert!(matches!(
            candidate_root(&alias, &selected).unwrap(),
            Err(RaPreparedVerificationState::OutputMissing)
        ));
        assert!(parent.join("prepared.nds").is_file());
    }

    #[tokio::test]
    async fn exported_receipt_preserves_evidence_and_never_replaces_a_file() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path().join("library.sqlite3"))
            .await
            .unwrap();
        let receipt = temp.path().join("cartridge.receipt.json");
        let candidate = temp.path().join("moved.nes");
        let mut image = vec![0_u8; 16 + 16_384];
        image[..5].copy_from_slice(b"NES\x1a\x01");
        fs::write(&candidate, &image).unwrap();
        let hash = rabbitden_rcheevos::hash_ines(&image).unwrap();
        let saved = serde_json::to_string_pretty(&serde_json::json!({
            "state": "prepared",
            "copy": {
                "copyId": "synthetic-copy",
                "systemId": 7,
                "outputSha256": hex::encode(Sha256::digest(&image)),
                "outputBytes": image.len(),
                "raHash": hash,
                "engineVersion": VERSION,
                "readerVersion": CartridgeSystem::Nes.reader_version(),
                "validatorVersion": VALIDATOR_REVISION,
                "sourceSha256": hex::encode(Sha256::digest(&image)),
                "output": "original/filename.nes",
                "listing": {
                    "pageGameId": 99,
                    "title": "Synthetic NES cartridge",
                    "sourceUrl": "https://retroachievements.org/game/99/hashes",
                    "capturedAt": "2026-01-01T00:00:00Z",
                    "captureSha256": "ab".repeat(32),
                    "labels": ["original evidence"]
                }
            }
        }))
        .unwrap();
        let invalid_output = temp.path().join("unwritten.json");
        let mut incomplete: serde_json::Value = serde_json::from_str(&saved).unwrap();
        incomplete["copy"]
            .as_object_mut()
            .unwrap()
            .remove("sourceSha256");
        let complete: serde_json::Value = serde_json::from_str(&saved).unwrap();
        let mut wrong_listing = complete.clone();
        wrong_listing["copy"]["listing"]["captureSha256"] = serde_json::json!("missing");
        let mut array_listing = complete.clone();
        array_listing["copy"]["listing"] = serde_json::json!([
            99,
            "Synthetic NES cartridge",
            "https://retroachievements.org/game/99/hashes",
            "2026-01-01T00:00:00Z",
            "ab".repeat(32),
            ["original evidence"],
        ]);
        let array_envelope = serde_json::json!(["prepared", complete["copy"]]);
        let mut blank_revision = complete.clone();
        blank_revision["copy"]["readerVersion"] = serde_json::json!(" ");
        for invalid_json in [
            "{}".into(),
            " ".repeat(MAX_RECEIPT_BYTES + 1),
            incomplete.to_string(),
            wrong_listing.to_string(),
            array_listing.to_string(),
            array_envelope.to_string(),
            blank_revision.to_string(),
        ] {
            assert!(matches!(
                library
                    .export_prepared_copy_receipt(invalid_json, &invalid_output)
                    .await,
                Err(Error::InvalidStoredValue(_))
            ));
        }
        assert!(!invalid_output.exists());

        let exported = library
            .export_prepared_copy_receipt(saved.clone(), &receipt)
            .await
            .unwrap();
        assert_eq!(fs::read_to_string(&exported.output).unwrap(), saved);
        assert!(matches!(
            library
                .export_prepared_copy_receipt(saved.clone(), &receipt)
                .await,
            Err(Error::BackupDestinationInUse(_))
        ));
        assert_eq!(fs::read_to_string(&receipt).unwrap(), saved);

        let verified = verify_prepared_copy_with_limit_overrides(
            &receipt,
            &candidate,
            ArchiveReadLimitOverrides::default(),
        )
        .await
        .unwrap();
        assert!(matches!(
            verified.state, RaPreparedVerificationState::Verified { ra_hash } if ra_hash == hash
        ));
    }

    #[tokio::test]
    async fn reopening_a_receipt_checks_the_selected_source_and_the_existing_output() {
        let temp = tempfile::tempdir().unwrap();
        let database = temp.path().join("library.sqlite3");
        let games = temp.path().join("games");
        fs::create_dir(&games).unwrap();
        let source = games.join("source.nes");
        let sibling = games.join("sibling.nes");
        let output = games.join("prepared.nes");
        let mut image = vec![0_u8; 16 + 16_384];
        image[..5].copy_from_slice(b"NES\x1a\x01");
        fs::write(&source, &image).unwrap();
        fs::write(&sibling, &image).unwrap();
        let library = Library::open(&database).await.unwrap();
        library.scan(&games).await.unwrap();
        let entries = library.snapshot().await.unwrap().entries;
        let original = entries
            .iter()
            .find(|entry| entry.file_name == "source.nes")
            .unwrap();
        let other = entries
            .iter()
            .find(|entry| entry.file_name == "sibling.nes")
            .unwrap();
        let hash = rabbitden_rcheevos::hash_ines(&image).unwrap();
        let listing = temp.path().join("listing.json");
        fs::write(
            &listing,
            serde_json::json!({
                "formatVersion": 1, "systemId": 7, "pageGameId": 99, "listedHashCount": 1,
                "capturedAt": "2026-01-01T00:00:00Z", "title": "Synthetic NES cartridge",
                "sourceUrl": "https://retroachievements.org/game/99/hashes",
                "hashes": [{"md5": hash, "labels": []}]
            })
            .to_string(),
        )
        .unwrap();
        let listing = library.import_ra_capture(&listing).await.unwrap();
        let prepared = library
            .prepare_reviewed_nes_copy(
                &original.id,
                original.sha256.clone(),
                99,
                listing.capture_sha256.clone(),
                &output,
            )
            .await
            .unwrap();
        let receipt = temp.path().join("prepared.receipt.json");
        let receipt_json = serde_json::to_string(&prepared).unwrap();
        library
            .export_prepared_copy_receipt(receipt_json.clone(), &receipt)
            .await
            .unwrap();
        drop(library);

        let library = Library::open(&database).await.unwrap();
        assert!(matches!(
            library
                .open_prepared_copy_receipt(&receipt, &other.id, &other.sha256)
                .await
                .unwrap(),
            RaPreparedCopyOpen::ReceiptForAnotherSource
        ));
        let reopen =
            || library.open_prepared_copy_receipt(&receipt, &original.id, &original.sha256);
        let copied_output = games.join("different.nes");
        fs::write(&copied_output, &image).unwrap();
        let mut redirected: Value = serde_json::from_str(&receipt_json).unwrap();
        redirected["copy"]["output"] =
            serde_json::to_value(fs::canonicalize(&copied_output).unwrap()).unwrap();
        fs::write(&receipt, redirected.to_string()).unwrap();
        assert!(matches!(
            reopen().await.unwrap(),
            RaPreparedCopyOpen::ReceiptNotRecorded
        ));
        let mut altered: Value = serde_json::from_str(&receipt_json).unwrap();
        altered["copy"]["patch"] = serde_json::json!({"format":"ips"});
        fs::write(&receipt, altered.to_string()).unwrap();
        assert!(matches!(
            reopen().await.unwrap(),
            RaPreparedCopyOpen::ReceiptNotRecorded
        ));
        assert_eq!(library.snapshot().await.unwrap().entries.len(), 2);
        assert_eq!(fs::read(copied_output).unwrap(), image);
        let receipt_json =
            serde_json::to_string_pretty(&serde_json::from_str::<Value>(&receipt_json).unwrap())
                .unwrap();
        fs::write(&receipt, &receipt_json).unwrap();

        let mut changed = image.clone();
        changed[100] = 1;
        fs::write(&output, &changed).unwrap();
        assert!(matches!(
            reopen().await.unwrap(),
            RaPreparedCopyOpen::OutputChanged
        ));
        assert_eq!(fs::read(&output).unwrap(), changed);
        assert_eq!(library.snapshot().await.unwrap().entries.len(), 2);

        fs::write(&output, &image).unwrap();
        let RaPreparedCopyOpen::Opened { entry } = reopen().await.unwrap() else {
            panic!("the original preparation receipt should open the exact output");
        };
        assert_ne!(entry.id, original.id);
        assert_eq!(entry.relative_path, "prepared.nes");
        assert_eq!(entry.sha256, original.sha256);
        assert_eq!(library.snapshot().await.unwrap().entries.len(), 3);

        let save_path = temp.path().join("prepared.srm");
        fs::write(&save_path, b"synthetic local save").unwrap();
        let save = library
            .snapshot_selected_save(&entry.id, &entry.sha256, &save_path)
            .await
            .unwrap();
        fs::remove_file(&output).unwrap();
        library.scan(&games).await.unwrap();
        let missing_revision = library.library_overview().await.unwrap().revision;
        for source in [original, other] {
            assert!(matches!(
                library
                    .prepare_reviewed_nes_copy(
                        &source.id,
                        source.sha256.clone(),
                        99,
                        listing.capture_sha256.clone(),
                        &output,
                    )
                    .await
                    .unwrap(),
                crate::RaPreparation::DestinationRecorded { .. }
            ));
        }
        assert!(!output.exists());
        assert!(matches!(
            reopen().await.unwrap(),
            RaPreparedCopyOpen::OutputMissing
        ));
        fs::write(&output, &changed).unwrap();
        assert!(matches!(
            reopen().await.unwrap(),
            RaPreparedCopyOpen::OutputChanged
        ));
        assert_eq!(
            library.library_overview().await.unwrap().revision,
            missing_revision
        );
        assert_eq!(fs::read(&output).unwrap(), changed);

        fs::write(&output, &image).unwrap();
        let RaPreparedCopyOpen::Opened { entry: restored } = reopen().await.unwrap() else {
            panic!("the receipt should reopen the restored copy");
        };
        assert_eq!(restored.id, entry.id);
        assert_eq!(restored.first_seen_at, entry.first_seen_at);
        assert_eq!(restored.availability, crate::Availability::Present);
        assert_ne!(
            library.library_overview().await.unwrap().revision,
            missing_revision
        );
        let stored = library.snapshot().await.unwrap().entries;
        assert_eq!(stored.len(), 4);
        let stored = stored.iter().find(|item| item.id == entry.id).unwrap();
        assert_eq!(stored.availability, crate::Availability::Present);
        let saves = library
            .manual_save_snapshots(&restored.id, None)
            .await
            .unwrap();
        assert_eq!(saves.snapshots.len(), 1);
        assert_eq!(saves.snapshots[0].id, save.id);
        assert_eq!(saves.snapshots[0].copy_sha256, entry.sha256);
        assert_eq!(fs::read(save_path).unwrap(), b"synthetic local save");
        assert_eq!(fs::read(source).unwrap(), image);
        assert_eq!(fs::read(output).unwrap(), image);
        assert_eq!(fs::read_to_string(receipt).unwrap(), receipt_json);
    }

    #[tokio::test]
    async fn receipt_output_budget_can_be_raised_without_changing_the_recorded_evidence() {
        let temp = tempfile::tempdir().unwrap();
        let candidate = temp.path().join("prepared.nes");
        let receipt = temp.path().join("receipt.json");
        let mut image = vec![0_u8; 16 + 16_384];
        image[..5].copy_from_slice(b"NES\x1a\x01");
        fs::write(&candidate, &image).unwrap();
        let hash = rabbitden_rcheevos::hash_ines(&image).unwrap();
        let saved = serde_json::json!({
            "state": "prepared",
            "copy": {
                "copyId": "synthetic-copy",
                "systemId": 7,
                "outputSha256": hex::encode(Sha256::digest(&image)),
                "outputBytes": image.len(),
                "raHash": hash,
                "engineVersion": VERSION,
                "readerVersion": CartridgeSystem::Nes.reader_version(),
                "validatorVersion": VALIDATOR_REVISION
            }
        });
        fs::write(&receipt, serde_json::to_vec(&saved).unwrap()).unwrap();
        let mut limits = ArchiveReadLimits {
            decoded_bytes: image.len() as u64 - 1,
            ..ArchiveReadLimits::default()
        };
        let limited =
            verify_prepared_copy_with_limit_overrides(&receipt, &candidate, limits.into())
                .await
                .unwrap();
        assert!(
            matches!(limited.state, RaPreparedVerificationState::UnsupportedCartridge {
            reason: RaHashStatus::ArchiveRejected {
                reason: ArchiveReadError::ResourceLimit {
                    resource: ArchiveResource::DecodedBytes, limit
                }
            }
        } if limit == limits.decoded_bytes)
        );

        limits.decoded_bytes = image.len() as u64;
        let verified =
            verify_prepared_copy_with_limit_overrides(&receipt, &candidate, limits.into())
                .await
                .unwrap();
        assert!(
            matches!(verified.state, RaPreparedVerificationState::Verified { ra_hash }
            if ra_hash == hash)
        );
        assert_eq!(fs::read(candidate).unwrap(), image);
    }
}

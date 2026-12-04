use super::{
    ArchiveReadError, ArchiveReadLimitOverrides, ArchiveReadLimits, ArchiveResource,
    CartridgeSystem, RaHashStatus, hash_decoded_cartridge, hash_seekable_cartridge,
};
use crate::{
    Error, Result,
    backup::file_error,
    paths::open_no_follow,
    scanner::{VerifiedCopyInput, read_verified_copy, snapshot_verified_copy},
};
use rabbitden_rcheevos::{VALIDATOR_REVISION, VERSION};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Read as _},
    path::Path,
};

const MAX_RECEIPT_BYTES: usize = 64 * 1024;

#[derive(Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
enum SavedReceipt {
    Prepared {
        #[serde(deserialize_with = "read_recorded_cartridge")]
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
    #[serde(default)]
    reader_version: String,
    #[serde(default)]
    validator_version: String,
}

fn read_recorded_cartridge<'de, D>(decoder: D) -> std::result::Result<RecordedCartridge, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct CopyObject;

    impl<'de> serde::de::Visitor<'de> for CopyObject {
        type Value = RecordedCartridge;

        fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("a cartridge receipt object")
        }

        fn visit_map<A: serde::de::MapAccess<'de>>(
            self,
            fields: A,
        ) -> std::result::Result<Self::Value, A::Error> {
            RecordedCartridge::deserialize(serde::de::value::MapAccessDeserializer::new(fields))
        }
    }

    decoder.deserialize_map(CopyObject)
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

/// Compare a user-selected file with a saved preparation result. This reads no workspace.
pub async fn verify_prepared_copy(
    receipt: &Path,
    candidate: &Path,
) -> Result<RaPreparedVerification> {
    verify_prepared_copy_with_limit_overrides(
        receipt,
        candidate,
        ArchiveReadLimitOverrides::default(),
    )
    .await
}

/// Verify a preparation receipt with an explicit decoded-output read budget.
pub async fn verify_prepared_copy_with_limits(
    receipt: &Path,
    candidate: &Path,
    limits: ArchiveReadLimits,
) -> Result<RaPreparedVerification> {
    verify_prepared_copy_with_limit_overrides(receipt, candidate, limits.into()).await
}

/// Verify a receipt using its system's defaults and the supplied budget overrides.
pub async fn verify_prepared_copy_with_limit_overrides(
    receipt: &Path,
    candidate: &Path,
    overrides: ArchiveReadLimitOverrides,
) -> Result<RaPreparedVerification> {
    let (receipt, candidate) = (receipt.to_owned(), candidate.to_owned());
    tokio::task::spawn_blocking(move || {
        let SavedReceipt::Prepared { copy } = read_receipt(&receipt)?;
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
        let state = if copy.engine_version != VERSION {
            RaPreparedVerificationState::EngineChanged
        } else if copy.reader_version != cartridge.reader_version()
            || copy.validator_version != VALIDATOR_REVISION
        {
            RaPreparedVerificationState::ReaderChanged
        } else {
            let limits = overrides.resolve(ArchiveReadLimits::for_seekable_desktop(copy.system_id));
            verify_candidate(&candidate, &copy, cartridge, limits)?
        };
        Ok(RaPreparedVerification {
            copy_id: copy.copy_id,
            system_id: copy.system_id,
            expected_sha256: copy.output_sha256,
            state,
        })
    })
    .await?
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
        )
        .map(|file| file.map(VerifiedCopyInput::Seekable))
    } else {
        read_verified_copy(
            &root,
            Path::new(name),
            copy.output_bytes,
            &copy.output_sha256,
            decoded_limit as usize,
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
    if bytes.len() > MAX_RECEIPT_BYTES {
        return Err(invalid("The preparation receipt exceeds 64 KiB"));
    }
    serde_json::from_slice(&bytes)
        .map_err(|_| invalid("Expected a successful RADen preparation receipt"))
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
    use sha2::{Digest, Sha256};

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
        let limited = verify_prepared_copy_with_limits(&receipt, &candidate, limits)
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
        let verified = verify_prepared_copy_with_limits(&receipt, &candidate, limits)
            .await
            .unwrap();
        assert!(
            matches!(verified.state, RaPreparedVerificationState::Verified { ra_hash }
            if ra_hash == hash)
        );
        assert_eq!(fs::read(candidate).unwrap(), image);
    }
}

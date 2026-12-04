use super::{CartridgeSystem, RaHashStatus, rejected_cartridge};
use crate::{
    Error, Result, backup::file_error, paths::open_no_follow, scanner::read_verified_copy,
};
use rabbitden_rcheevos::VERSION;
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
    IdentityMismatch { expected: String, actual: String },
    UnsupportedCartridge { reason: RaHashStatus },
}

/// Compare a user-selected file with a saved preparation result. This reads no workspace.
pub async fn verify_prepared_copy(
    receipt: &Path,
    candidate: &Path,
) -> Result<RaPreparedVerification> {
    let (receipt, candidate) = (receipt.to_owned(), candidate.to_owned());
    tokio::task::spawn_blocking(move || {
        let SavedReceipt::Prepared { copy } = read_receipt(&receipt)?;
        let Some(cartridge) = CartridgeSystem::for_system(copy.system_id) else {
            return Err(invalid("Unsupported receipt system"));
        };
        if copy.copy_id.is_empty()
            || copy.output_bytes == 0
            || copy.output_bytes > cartridge.max_bytes() as u64
            || !is_hex(&copy.output_sha256, 64)
            || !is_hex(&copy.ra_hash, 32)
        {
            return Err(invalid("The receipt has invalid cartridge evidence"));
        }
        let state = if copy.engine_version != VERSION {
            RaPreparedVerificationState::EngineChanged
        } else {
            verify_candidate(&candidate, &copy, cartridge)?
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
) -> Result<RaPreparedVerificationState> {
    use RaPreparedVerificationState::{
        IdentityMismatch, OutputChanged, OutputMissing, UnsupportedCartridge, Verified,
    };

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
    let root = match fs::canonicalize(parent) {
        Ok(root) => root,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(OutputMissing),
        Err(error) => return Err(file_error(candidate, error)),
    };
    let bytes = match read_verified_copy(
        &root,
        Path::new(name),
        copy.output_bytes,
        &copy.output_sha256,
        cartridge.max_bytes(),
    ) {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return Ok(OutputChanged),
        Err(Error::ScanSource { source, .. }) if source.kind() == io::ErrorKind::NotFound => {
            return Ok(OutputMissing);
        }
        Err(error) => return Err(error),
    };
    if fs::canonicalize(parent).map_err(|error| file_error(candidate, error))? != root {
        return Ok(OutputChanged);
    }
    Ok(match cartridge.hash(&bytes) {
        Ok(ra_hash) if ra_hash == copy.ra_hash => Verified { ra_hash },
        Ok(actual) => IdentityMismatch {
            expected: copy.ra_hash.clone(),
            actual,
        },
        Err(error) => UnsupportedCartridge {
            reason: rejected_cartridge(error),
        },
    })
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

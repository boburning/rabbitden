use super::reader;
use crate::{
    Error, Result, RetroArchSaveContext,
    backup::{StagedOutput, file_error},
    fingerprint::LocalFingerprint,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    io::{Read as _, Write as _},
    path::{Path, PathBuf},
};

const RECORD_VERSION: u32 = 1;
const MAX_RECORD_BYTES: u64 = 16 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RecordFile<T> {
    payload_name: String,
    checkpoint: T,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CheckpointRecoveryRecord {
    version: u32,
    pub(crate) copy_id: String,
    pub(crate) source_sha256: String,
    pub(crate) file_name: String,
    pub(crate) captured_at: String,
    pub(crate) launch_order: i64,
    pub(crate) context: RetroArchSaveContext,
    saved_sha256: String,
    size_bytes: u64,
}

impl CheckpointRecoveryRecord {
    pub(crate) fn new(
        copy_id: &str,
        source_sha256: &str,
        file_name: &str,
        captured_at: String,
        launch_order: i64,
        context: RetroArchSaveContext,
        saved: &LocalFingerprint,
    ) -> Self {
        Self {
            version: RECORD_VERSION,
            copy_id: copy_id.into(),
            source_sha256: source_sha256.into(),
            file_name: file_name.into(),
            captured_at,
            launch_order,
            context,
            saved_sha256: saved.sha256.clone(),
            size_bytes: saved.size_bytes,
        }
    }

    /// The original capture and a retry after failure publish the same snapshot ID.
    pub(crate) fn snapshot_id(&self) -> String {
        let mut hash = Sha256::new();
        hash.update(b"rabbitden-checkpoint-recovery-v1");
        hash.update(self.copy_id.as_bytes());
        hash.update(self.source_sha256.as_bytes());
        hash.update(self.launch_order.to_le_bytes());
        hash.update(self.saved_sha256.as_bytes());
        hex::encode(&hash.finalize()[..16])
    }

    fn belongs_to(
        &self,
        copy_id: &str,
        source_sha256: &str,
        saved_sha256: &str,
        size_bytes: u64,
    ) -> bool {
        self.version == RECORD_VERSION
            && self.copy_id == copy_id
            && self.source_sha256 == source_sha256
            && self.saved_sha256 == saved_sha256
            && self.size_bytes == size_bytes
            && self.launch_order > 0
            && self.context.format == super::super::retroarch_session::CHECKPOINT_FORMAT
    }
}

pub(super) fn record_path(payload: &Path) -> PathBuf {
    payload.with_extension("auto.recovery.json")
}

pub(super) fn record_error() -> Error {
    Error::InvalidSaveSnapshot("The checkpoint recovery record could not be verified")
}

pub(super) fn read(
    payload: &Path,
    copy_id: &str,
    source_sha256: &str,
    saved_sha256: &str,
    size_bytes: u64,
) -> Result<(CheckpointRecoveryRecord, String)> {
    let path = record_path(payload);
    let mut bytes = Vec::new();
    reader::open_file(&path)
        .map_err(|error| file_error(&path, error))?
        .take(MAX_RECORD_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| file_error(&path, error))?;
    if bytes.len() as u64 > MAX_RECORD_BYTES {
        return Err(record_error());
    }
    let file: RecordFile<CheckpointRecoveryRecord> =
        serde_json::from_slice(&bytes).map_err(|_| record_error())?;
    if payload.file_name().and_then(|name| name.to_str()) != Some(file.payload_name.as_str())
        || !file
            .checkpoint
            .belongs_to(copy_id, source_sha256, saved_sha256, size_bytes)
    {
        return Err(record_error());
    }
    Ok((file.checkpoint, hex::encode(Sha256::digest(&bytes))))
}

pub(super) fn publish<T>(
    payload: &Path,
    record: &CheckpointRecoveryRecord,
    check_binding: impl FnOnce() -> Result<T>,
) -> Result<()> {
    let output = record_path(payload);
    let payload_name = payload
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(record_error)?;
    let bytes = serde_json::to_vec(&RecordFile {
        payload_name: payload_name.into(),
        checkpoint: record,
    })
    .map_err(|_| record_error())?;
    if bytes.len() as u64 > MAX_RECORD_BYTES {
        return Err(record_error());
    }
    let directory = output.parent().ok_or_else(record_error)?;
    let stage = StagedOutput::new(directory)?;
    stage
        .file()
        .write_all(&bytes)
        .map_err(|error| file_error(stage.path(), error))?;
    if let Some(error) = stage.publish_with_check(&output, check_binding)? {
        return Err(file_error(&output, error));
    }
    Ok(())
}

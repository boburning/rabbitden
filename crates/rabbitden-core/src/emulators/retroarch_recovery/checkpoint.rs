use super::reader;
use crate::{
    Channel, Error, Result, RetroArchSaveContext,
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

pub(super) struct EncodedRecord {
    bytes: Vec<u8>,
    pub(super) sha256: String,
}

pub(crate) struct CheckpointWorkspace<'a> {
    pub(crate) binding: &'a str,
    pub(crate) copy_id: &'a str,
    pub(crate) source_sha256: &'a str,
}

pub(crate) fn workspace_binding(database: &Path, channel: Option<Channel>) -> String {
    let mut hash = Sha256::new();
    hash.update(b"rabbitden-checkpoint-workspace-v1");
    hash.update(
        channel
            .map_or("explicit", Channel::application_id)
            .as_bytes(),
    );
    hash.update([0]);
    hash.update(database.as_os_str().as_encoded_bytes());
    hex::encode(hash.finalize())
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CheckpointRecoveryRecord {
    version: u32,
    workspace_binding: String,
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
        workspace: CheckpointWorkspace<'_>,
        file_name: &str,
        captured_at: String,
        launch_order: i64,
        context: RetroArchSaveContext,
        saved: &LocalFingerprint,
    ) -> Self {
        Self {
            version: RECORD_VERSION,
            workspace_binding: workspace.binding.into(),
            copy_id: workspace.copy_id.into(),
            source_sha256: workspace.source_sha256.into(),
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
        hash.update(self.workspace_binding.as_bytes());
        hash.update(self.copy_id.as_bytes());
        hash.update(self.source_sha256.as_bytes());
        hash.update(self.launch_order.to_le_bytes());
        hash.update(self.saved_sha256.as_bytes());
        hex::encode(&hash.finalize()[..16])
    }

    fn belongs_to(
        &self,
        workspace: CheckpointWorkspace<'_>,
        saved_sha256: &str,
        size_bytes: u64,
    ) -> bool {
        self.version == RECORD_VERSION
            && self.workspace_binding == workspace.binding
            && self.copy_id == workspace.copy_id
            && self.source_sha256 == workspace.source_sha256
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

pub(super) fn is_record_sha256(hash: &str) -> bool {
    hash.len() == 64
        && hash
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

pub(super) fn encode(record: &CheckpointRecoveryRecord) -> Result<EncodedRecord> {
    let bytes = serde_json::to_vec(record).map_err(|_| record_error())?;
    if bytes.len() as u64 > MAX_RECORD_BYTES {
        return Err(record_error());
    }
    let sha256 = hex::encode(Sha256::digest(&bytes));
    Ok(EncodedRecord { bytes, sha256 })
}

pub(super) fn read(
    payload: &Path,
    workspace: CheckpointWorkspace<'_>,
    saved_sha256: &str,
    size_bytes: u64,
) -> Result<(CheckpointRecoveryRecord, String)> {
    let expected_sha256 = payload
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_suffix(".state.auto"))
        .and_then(|name| name.rsplit_once('-'))
        .map(|(_, sha256)| sha256)
        .filter(|sha256| is_record_sha256(sha256))
        .ok_or_else(record_error)?;
    let path = record_path(payload);
    let mut bytes = Vec::new();
    reader::open_file(&path)
        .map_err(|error| file_error(&path, error))?
        .take(MAX_RECORD_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| file_error(&path, error))?;
    if bytes.len() as u64 > MAX_RECORD_BYTES
        || hex::encode(Sha256::digest(&bytes)) != expected_sha256
    {
        return Err(record_error());
    }
    let record: CheckpointRecoveryRecord =
        serde_json::from_slice(&bytes).map_err(|_| record_error())?;
    if !record.belongs_to(workspace, saved_sha256, size_bytes) {
        return Err(record_error());
    }
    Ok((record, expected_sha256.into()))
}

pub(super) fn publish<T>(
    payload: &Path,
    record: &EncodedRecord,
    check_binding: impl FnOnce() -> Result<T>,
) -> Result<()> {
    let output = record_path(payload);
    let directory = output.parent().ok_or_else(record_error)?;
    let stage = StagedOutput::new(directory)?;
    stage
        .file()
        .write_all(&record.bytes)
        .map_err(|error| file_error(stage.path(), error))?;
    if let Some(error) = stage.publish_with_check(&output, check_binding)? {
        return Err(file_error(&output, error));
    }
    Ok(())
}

use super::{
    MAX_REPORT_BYTES, PriorItem, RaPreparationBatchItem, RaPreparationBatchRequest,
    read_batch_file, validate_prior_item,
};
use crate::{
    Error, Result,
    backup::{StagedOutput, available_destination, file_error, resolve_destination_path},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    io::Write as _,
    path::{Path, PathBuf},
};
use tokio::io::AsyncWriteExt;

const FORMAT_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Header {
    format_version: u32,
    request_sha256: String,
    item_count: usize,
}

pub(super) struct BatchCheckpoint {
    path: PathBuf,
    file: tokio::fs::File,
    size: usize,
}

impl BatchCheckpoint {
    pub(super) fn create(
        requested: &Path,
        request_sha256: &str,
        requests: &[RaPreparationBatchRequest],
    ) -> Result<Self> {
        let path = available_destination(requested)?;
        if requests
            .iter()
            .any(|item| resolve_destination_path(&item.output).is_ok_and(|output| output == path))
        {
            return Err(invalid(
                "Choose a checkpoint path separate from the batch outputs",
            ));
        }
        let header = encode_line(&Header {
            format_version: FORMAT_VERSION,
            request_sha256: request_sha256.to_owned(),
            item_count: requests.len(),
        })?;
        let parent = path
            .parent()
            .ok_or_else(|| invalid("Choose an existing checkpoint folder"))?;
        let staged = StagedOutput::new(parent)?;
        // Keep the original file open across publication. Do not reopen a path
        // that another process could replace before the first append.
        let mut file = staged
            .file()
            .try_clone()
            .map_err(|error| file_error(staged.path(), error))?;
        file.write_all(&header)
            .map_err(|error| file_error(staged.path(), error))?;
        staged.publish(&path)?;
        Ok(Self {
            path,
            file: tokio::fs::File::from_std(file),
            size: header.len(),
        })
    }

    pub(super) async fn record(&mut self, item: &RaPreparationBatchItem) -> Result<()> {
        let line = encode_line(item)?;
        let size = self
            .size
            .checked_add(line.len())
            .filter(|size| *size <= MAX_REPORT_BYTES)
            .ok_or_else(|| invalid("The batch checkpoint exceeds 4 MiB"))?;
        self.file
            .write_all(&line)
            .await
            .map_err(|error| file_error(&self.path, error))?;
        self.file
            .sync_data()
            .await
            .map_err(|error| file_error(&self.path, error))?;
        self.size = size;
        Ok(())
    }
}

pub(super) fn read_checkpoint(
    path: &Path,
    requests: &[RaPreparationBatchRequest],
    request_sha256: &str,
) -> Result<Vec<Option<Value>>> {
    let bytes = read_batch_file(path, MAX_REPORT_BYTES, "batch checkpoint")?;
    // A process can stop during a write. Only complete newline-delimited
    // records are eligible for recovery.
    let mut lines = bytes
        .split_inclusive(|&byte| byte == b'\n')
        .take_while(|line| line.ends_with(b"\n"));
    let header = lines
        .next()
        .ok_or_else(|| invalid("The batch checkpoint has no complete header"))?;
    let header: Header = serde_json::from_slice(header).map_err(|error| {
        Error::InvalidStoredValue(format!("Invalid batch checkpoint header. {error}"))
    })?;
    if header.format_version != FORMAT_VERSION
        || header.request_sha256 != request_sha256
        || header.item_count != requests.len()
    {
        return Err(invalid(
            "The batch checkpoint must match the same request and working directory",
        ));
    }
    lines
        .enumerate()
        .map(|(index, line)| {
            let request = requests
                .get(index)
                .ok_or_else(|| invalid("The batch checkpoint contains excess items"))?;
            let item: PriorItem = serde_json::from_slice(line).map_err(|error| {
                Error::InvalidStoredValue(format!("Invalid batch checkpoint item. {error}"))
            })?;
            validate_prior_item(item, request)
        })
        .collect()
}

fn encode_line(value: &impl Serialize) -> Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec(value)?;
    bytes.push(b'\n');
    Ok(bytes)
}

fn invalid(message: &'static str) -> Error {
    Error::InvalidStoredValue(message.into())
}

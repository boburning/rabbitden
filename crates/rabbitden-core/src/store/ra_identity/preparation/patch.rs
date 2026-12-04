use crate::{Result, backup::file_error, paths::open_no_follow};
use sha2::{Digest, Sha256};
use std::{
    borrow::Cow,
    fs::{self, File},
    io::{self, Read},
    path::Path,
};

use super::super::{ArchiveReadLimits, MAX_BPS_PATCH_BYTES};

// Local patches use the same size limit as the existing catalog archives.
pub(super) const MAX_PATCH_BYTES: usize = MAX_BPS_PATCH_BYTES;

pub(super) struct AppliedPatch {
    pub(super) bytes: Vec<u8>,
    pub(super) sha256: String,
    pub(super) archive_sha256: Option<String>,
}

pub(super) fn read_local_patch(
    patch_path: &Path,
    limits: ArchiveReadLimits,
    format: &str,
) -> Result<std::result::Result<Vec<u8>, String>> {
    let patch_file = open_no_follow(patch_path).map_err(|error| file_error(patch_path, error))?;
    let metadata = patch_file
        .metadata()
        .map_err(|error| file_error(patch_path, error))?;
    if !metadata.is_file() || metadata.len() > MAX_PATCH_BYTES as u64 {
        return Ok(Err(format!(
            "Use a regular {format} patch or archive of at most 16 MiB"
        )));
    }
    if metadata.len() > limits.source_bytes {
        return Ok(Err(format!(
            "The {format} patch input exceeds the source byte budget ({})",
            limits.source_bytes
        )));
    }
    let mut supplied = Vec::with_capacity(metadata.len() as usize);
    patch_file
        .take((MAX_PATCH_BYTES as u64).min(limits.source_bytes) + 1)
        .read_to_end(&mut supplied)
        .map_err(|error| file_error(patch_path, error))?;
    if supplied.len() > MAX_PATCH_BYTES {
        return Ok(Err(format!(
            "Use a {format} patch or archive of at most 16 MiB"
        )));
    }
    Ok(Ok(supplied))
}

pub(super) fn apply_xps(
    supplied: &[u8],
    patch: Cow<'_, [u8]>,
    input: &[u8],
    target_bytes: usize,
) -> Result<std::result::Result<AppliedPatch, String>> {
    // xps-rs opens and renames paths itself. Give it only private, bounded files.
    let mut builder = tempfile::Builder::new();
    builder.prefix("rabbitden-patch-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o700));
    }
    let work = builder
        .tempdir()
        .map_err(|error| file_error(&std::env::temp_dir(), error))?;
    let source = work.path().join("source");
    let staged_patch = work.path().join("patch");
    let target = work.path().join("target");
    fs::write(&source, input).map_err(|error| file_error(&source, error))?;
    fs::write(&staged_patch, &patch).map_err(|error| file_error(&staged_patch, error))?;
    match xps_rs::apply(&source, &staged_patch, &target, &mut |_| {}) {
        Ok(None) => {}
        Ok(Some(warning)) => return Ok(Err(warning.to_string())),
        Err(xps_rs::Error::Io(error)) => return Err(file_error(work.path(), error)),
        Err(error) => return Ok(Err(error.to_string())),
    }
    let mut bytes = Vec::with_capacity(target_bytes);
    File::open(&target)
        .and_then(|file| file.take(target_bytes as u64 + 1).read_to_end(&mut bytes))
        .map_err(|error| file_error(&target, error))?;
    if bytes.len() != target_bytes {
        return Err(file_error(
            &target,
            io::Error::other("The patch output length changed"),
        ));
    }
    Ok(Ok(AppliedPatch {
        bytes,
        sha256: hex::encode(Sha256::digest(&patch)),
        archive_sha256: matches!(patch, Cow::Owned(_))
            .then(|| hex::encode(Sha256::digest(supplied))),
    }))
}

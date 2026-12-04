use crate::{Result, backup::file_error, paths::open_no_follow};
use sha2::{Digest, Sha256};
use std::{
    borrow::Cow,
    fs::{self, File},
    io::{self, Read},
    path::Path,
};

use super::super::{ArchiveReadLimits, MAX_BPS_PATCH_BYTES as MAX_PATCH_BYTES, archive};

pub(super) struct AppliedPatch {
    pub(super) bytes: Vec<u8>,
    pub(super) sha256: String,
    pub(super) archive_sha256: Option<String>,
}

pub(super) fn apply(
    patch_path: &Path,
    input: &[u8],
    limits: ArchiveReadLimits,
) -> Result<std::result::Result<AppliedPatch, String>> {
    let patch_file = open_no_follow(patch_path).map_err(|error| file_error(patch_path, error))?;
    let metadata = patch_file
        .metadata()
        .map_err(|error| file_error(patch_path, error))?;
    if !metadata.is_file() || metadata.len() > MAX_PATCH_BYTES as u64 {
        return Ok(Err(
            "Use a regular BPS patch or archive of at most 16 MiB".into()
        ));
    }
    if metadata.len() > limits.source_bytes {
        return Ok(Err(format!(
            "The BPS patch input exceeds the source byte budget ({})",
            limits.source_bytes
        )));
    }
    let mut supplied = Vec::with_capacity(metadata.len() as usize);
    patch_file
        .take((MAX_PATCH_BYTES as u64).min(limits.source_bytes) + 1)
        .read_to_end(&mut supplied)
        .map_err(|error| file_error(patch_path, error))?;
    if supplied.len() > MAX_PATCH_BYTES {
        return Ok(Err("Use a BPS patch or archive of at most 16 MiB".into()));
    }
    apply_bytes(&supplied, input, limits)
}

pub(super) fn apply_bytes(
    supplied: &[u8],
    input: &[u8],
    limits: ArchiveReadLimits,
) -> Result<std::result::Result<AppliedPatch, String>> {
    if supplied.len() > MAX_PATCH_BYTES {
        return Ok(Err("Use a BPS patch or archive of at most 16 MiB".into()));
    }
    let patch = match archive::member_with_limits(supplied, &["bps"], MAX_PATCH_BYTES, limits) {
        Ok(patch) => patch,
        Err(reason) => return Ok(Err(reason.to_string())),
    };
    let archive_sha256 =
        matches!(&patch, Cow::Owned(_)).then(|| hex::encode(Sha256::digest(supplied)));
    let Some(target_bytes) = declared_target_bytes(&patch) else {
        return Ok(Err("The BPS header is invalid".into()));
    };
    let decoded_limit = limits.decoded_bytes.min(isize::MAX as u64 - 1);
    if target_bytes as u64 > decoded_limit {
        return Ok(Err(format!(
            "The BPS target exceeds the decoded byte budget ({})",
            decoded_limit
        )));
    }

    // xps-rs opens and renames paths itself. Give it only private, bounded files.
    let mut builder = tempfile::Builder::new();
    builder.prefix("rabbitden-bps-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o700));
    }
    let work = builder
        .tempdir()
        .map_err(|error| file_error(&std::env::temp_dir(), error))?;
    let source = work.path().join("source");
    let staged_patch = work.path().join("patch.bps");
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
            io::Error::other("The BPS output length changed"),
        ));
    }
    Ok(Ok(AppliedPatch {
        bytes,
        sha256: hex::encode(Sha256::digest(patch)),
        archive_sha256,
    }))
}

fn declared_target_bytes(patch: &[u8]) -> Option<usize> {
    // xps-rs validates the complete patch, but its path API has no output size limit.
    let body = patch.get(..patch.len().checked_sub(12)?)?;
    let header = body.strip_prefix(b"BPS1")?;
    let (_, remaining) = read_number(header)?;
    let (size, _) = read_number(remaining)?;
    (size > 0).then_some(size)
}

fn read_number(mut encoded: &[u8]) -> Option<(usize, &[u8])> {
    let mut value = 0usize;
    for shift in (0..usize::BITS).step_by(7) {
        let (&byte, rest) = encoded.split_first()?;
        encoded = rest;
        let group = usize::from(byte & 0x7f) + usize::from(shift != 0);
        value = value.checked_add(group.checked_mul(1usize << shift)?)?;
        if byte & 0x80 != 0 {
            return Some((value, encoded));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preflight_bounds_the_declared_bps_target_before_the_engine_runs() {
        let mut header = b"BPS1\x81\x7f\x80".to_vec();
        header.extend_from_slice(&[0; 12]);
        assert_eq!(declared_target_bytes(&header), Some(255));
        let limits = ArchiveReadLimits {
            decoded_bytes: 254,
            ..ArchiveReadLimits::default()
        };
        assert!(
            matches!(apply_bytes(&header, &[], limits).unwrap(), Err(reason)
            if reason == "The BPS target exceeds the decoded byte budget (254)")
        );
        header[6] = 0x7f;
        assert_eq!(declared_target_bytes(&header), None);
    }
}

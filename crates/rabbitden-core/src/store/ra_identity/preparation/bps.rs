use crate::Result;
use std::path::Path;

use super::super::{ArchiveReadLimits, archive};
use super::patch::{AppliedPatch, MAX_PATCH_BYTES, apply_xps, read_local_patch};

pub(super) fn apply(
    patch_path: &Path,
    input: &[u8],
    limits: ArchiveReadLimits,
) -> Result<std::result::Result<AppliedPatch, String>> {
    let supplied = match read_local_patch(patch_path, limits, "BPS")? {
        Ok(bytes) => bytes,
        Err(reason) => return Ok(Err(reason)),
    };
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

    apply_xps(supplied, patch, input, target_bytes)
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

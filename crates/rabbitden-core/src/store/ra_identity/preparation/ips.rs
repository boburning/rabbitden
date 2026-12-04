use crate::Result;
use sha2::{Digest, Sha256};
use std::path::Path;

use super::super::{ArchiveReadLimits, archive};
use super::patch::{AppliedPatch, MAX_PATCH_BYTES, apply_xps, read_local_patch};

pub(super) fn apply(
    patch_path: &Path,
    input: &[u8],
    source_sha256: &str,
    limits: ArchiveReadLimits,
) -> Result<std::result::Result<AppliedPatch, String>> {
    if source_sha256.len() != 64 || !source_sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Ok(Err(
            "Enter the expected source SHA-256 as 64 hexadecimal digits".into(),
        ));
    }
    if !source_sha256.eq_ignore_ascii_case(&hex::encode(Sha256::digest(input))) {
        return Ok(Err(
            "The decoded NES source does not match the expected SHA-256".into(),
        ));
    }

    let supplied = match read_local_patch(patch_path, limits, "IPS")? {
        Ok(bytes) => bytes,
        Err(reason) => return Ok(Err(reason)),
    };
    let patch = match archive::member_with_limits(&supplied, &["ips"], MAX_PATCH_BYTES, limits) {
        Ok(patch) => patch,
        Err(reason) => return Ok(Err(reason.to_string())),
    };
    let limit = limits.decoded_bytes.min(isize::MAX as u64 - 1) as usize;
    let target = match target_bytes(&patch, input.len(), limit) {
        Ok(target) => target,
        Err(reason) => return Ok(Err(reason)),
    };
    apply_xps(&supplied, patch, input, target)
}

fn target_bytes(
    patch: &[u8],
    source_bytes: usize,
    limit: usize,
) -> std::result::Result<usize, String> {
    // xps-rs owns patch application. Preflight its exact output length and bound
    // all writes, including repeated RLE records that overwrite the same range.
    let malformed = || String::from("The IPS patch is malformed");
    let over_budget =
        || format!("The IPS target or record writes exceed the decoded byte budget ({limit})");
    let mut tail = patch.strip_prefix(b"PATCH").ok_or_else(malformed)?;
    let mut end = 0;
    let mut writes = 0;
    loop {
        let (offset, rest) = tail.split_first_chunk::<3>().ok_or_else(malformed)?;
        if offset == b"EOF" {
            let extent = source_bytes.max(end);
            return match rest {
                [] if extent <= limit => Ok(extent),
                [] => Err(over_budget()),
                [high, middle, low] => {
                    let truncation = offset_bytes([*high, *middle, *low]);
                    if truncation == 0 || truncation < end || truncation >= source_bytes {
                        Err(malformed())
                    } else {
                        (truncation <= limit)
                            .then_some(truncation)
                            .ok_or_else(over_budget)
                    }
                }
                _ => Err(malformed()),
            };
        }
        let (size, rest) = rest.split_first_chunk::<2>().ok_or_else(malformed)?;
        let size = usize::from(u16::from_be_bytes(*size));
        let (length, remainder) = if size == 0 {
            let (run, rest) = rest.split_first_chunk::<2>().ok_or_else(malformed)?;
            let length = usize::from(u16::from_be_bytes(*run));
            if length == 0 {
                return Err(malformed());
            }
            (length, rest.get(1..).ok_or_else(malformed)?)
        } else {
            (size, rest.get(size..).ok_or_else(malformed)?)
        };
        end = end.max(offset_bytes(*offset) + length);
        if end > limit || length > limit - writes {
            return Err(over_budget());
        }
        writes += length;
        tail = remainder;
    }
}

fn offset_bytes(offset: [u8; 3]) -> usize {
    let [high, middle, low] = offset;
    u32::from_be_bytes([0, high, middle, low]) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preflight_checks_ips_extent_truncation_and_repeated_run_work() {
        let patch = b"PATCH\x00\x00\x10\x00\x01A\x00\x00\x14\x00\x00\x00\x04BEOF";
        assert_eq!(target_bytes(patch, 16, 24), Ok(24));
        assert!(target_bytes(patch, 16, 23).unwrap_err().contains("budget"));
        let truncated = [patch.as_slice(), &[0, 0, 24]].concat();
        assert_eq!(target_bytes(&truncated, 32, 24), Ok(24));
        assert!(target_bytes(&truncated, 24, 24).is_err());
        assert!(target_bytes(&patch[..patch.len() - 1], 16, 24).is_err());

        let repeated = b"PATCH\0\0\0\0\0\0\x10A\0\0\0\0\0\0\x10BEOF";
        assert!(
            target_bytes(repeated, 16, 16)
                .unwrap_err()
                .contains("budget")
        );
    }
}

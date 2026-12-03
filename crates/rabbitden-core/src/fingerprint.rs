//! Bounded byte reads shared by the desktop scanner and native storage adapters.

use sha2::{Digest, Sha256};
use std::io::{self, Read};

/// The bytes actually read and their local SHA-256 fingerprint.
pub struct LocalFingerprint {
    pub size_bytes: u64,
    pub sha256: String,
}

#[derive(Debug, thiserror::Error)]
pub enum FingerprintReadError {
    #[error(transparent)]
    Cancelled(io::Error),
    #[error(transparent)]
    Read(#[from] io::Error),
}

/// Hash the bytes from an open reader. The caller owns access and source checks.
///
/// The callback can cancel between reads. A read already blocked in the storage
/// adapter can only return when that adapter completes it.
pub fn fingerprint_reader(
    mut reader: impl Read,
    mut checkpoint: impl FnMut() -> io::Result<()>,
) -> Result<LocalFingerprint, FingerprintReadError> {
    let mut digest = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    let mut size_bytes = 0_u64;
    loop {
        checkpoint().map_err(FingerprintReadError::Cancelled)?;
        let count = reader.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        let bytes = buffer
            .get(..count)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Invalid read size"))?;
        digest.update(bytes);
        size_bytes = size_bytes
            .checked_add(count as u64)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Read size overflow"))?;
    }
    Ok(LocalFingerprint {
        size_bytes,
        sha256: hex::encode(digest.finalize()),
    })
}

//! Bounded byte observations shared by the desktop scanner and native storage adapters.

use sha2::{Digest, Sha256};
use std::io::{self, Read, Write};

/// The bytes actually read and their local SHA-256 fingerprint.
pub struct LocalFingerprint {
    pub size_bytes: u64,
    pub sha256: String,
}

#[derive(Debug, thiserror::Error)]
pub enum FingerprintError {
    #[error(transparent)]
    Cancelled(io::Error),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("Read {observed} bytes, expected {expected}")]
    LengthChanged { expected: u64, observed: u64 },
}

/// Hash the bytes from an open reader. The caller owns access and source checks.
/// When the adapter supplies a size, reject both short and long reads.
///
/// The callback can cancel between reads. A read already blocked in the storage
/// adapter can only return when that adapter completes it.
pub fn fingerprint_reader(
    reader: impl Read,
    expected_size: Option<u64>,
    checkpoint: impl FnMut() -> io::Result<()>,
) -> Result<LocalFingerprint, FingerprintError> {
    fingerprint_chunks(reader, expected_size, checkpoint, |_| Ok(()))
}

/// Copy a reviewed number of bytes into an adapter-owned staging output.
/// Return their fingerprint only when the length matches.
/// The caller must keep a failed output unpublished and reopen a published copy
/// to verify the bytes that the destination actually retained.
pub fn fingerprint_copy(
    reader: impl Read,
    mut staged_output: impl Write,
    expected_size: u64,
    checkpoint: impl FnMut() -> io::Result<()>,
) -> Result<LocalFingerprint, FingerprintError> {
    let fingerprint = fingerprint_chunks(reader, Some(expected_size), checkpoint, |bytes| {
        staged_output.write_all(bytes)
    })?;
    staged_output.flush()?;
    Ok(fingerprint)
}

fn fingerprint_chunks(
    mut reader: impl Read,
    expected_size: Option<u64>,
    mut checkpoint: impl FnMut() -> io::Result<()>,
    mut record: impl FnMut(&[u8]) -> io::Result<()>,
) -> Result<LocalFingerprint, FingerprintError> {
    let mut digest = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    let mut size_bytes = 0_u64;
    loop {
        checkpoint().map_err(FingerprintError::Cancelled)?;
        let count = reader.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        let bytes = buffer
            .get(..count)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Invalid read size"))?;
        size_bytes = size_bytes
            .checked_add(count as u64)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Read size overflow"))?;
        if let Some(expected) = expected_size
            && size_bytes > expected
        {
            return Err(FingerprintError::LengthChanged {
                expected,
                observed: size_bytes,
            });
        }
        record(bytes)?;
        digest.update(bytes);
    }
    if let Some(expected) = expected_size
        && size_bytes != expected
    {
        return Err(FingerprintError::LengthChanged {
            expected,
            observed: size_bytes,
        });
    }
    Ok(LocalFingerprint {
        size_bytes,
        sha256: hex::encode(digest.finalize()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_fingerprint_matches_independently_read_output() {
        let source: Vec<u8> = (0..=255).cycle().take(150_000).collect();
        let mut staged = Vec::new();
        let copied = fingerprint_copy(source.as_slice(), &mut staged, source.len() as u64, || {
            Ok(())
        })
        .unwrap();
        let reopened = fingerprint_reader(staged.as_slice(), None, || Ok(())).unwrap();
        assert_eq!(staged, source);
        assert_eq!(copied.size_bytes, reopened.size_bytes);
        assert_eq!(copied.sha256, reopened.sha256);
    }

    #[test]
    fn cancelled_copy_leaves_only_partial_staging_without_a_fingerprint() {
        let mut staged = Vec::new();
        let mut checkpoints = 0;
        let copy = fingerprint_copy(io::repeat(6).take(100_000), &mut staged, 100_000, || {
            checkpoints += 1;
            if checkpoints == 2 {
                return Err(io::Error::new(io::ErrorKind::Interrupted, "Cancelled"));
            }
            Ok(())
        });
        assert!(matches!(copy, Err(FingerprintError::Cancelled(_))));
        assert!(!staged.is_empty());
        assert!(staged.len() < 100_000);
    }

    #[test]
    fn a_short_stream_does_not_produce_a_fingerprint_for_the_declared_size() {
        let result = fingerprint_reader(b"abc".as_slice(), Some(4), || Ok(()));
        assert!(matches!(
            result,
            Err(FingerprintError::LengthChanged {
                expected: 4,
                observed: 3
            })
        ));
    }

    #[test]
    fn copy_checks_the_reviewed_length_before_writing_an_excess_chunk() {
        let buffer_size = 64 * 1024;
        let mut staged = Vec::new();
        let result = fingerprint_copy(
            io::repeat(6).take(buffer_size + 1),
            &mut staged,
            buffer_size,
            || Ok(()),
        );
        assert!(matches!(
            result,
            Err(FingerprintError::LengthChanged { expected, observed })
            if expected == buffer_size && observed == buffer_size + 1
        ));
        assert_eq!(staged.len() as u64, buffer_size);
    }
}

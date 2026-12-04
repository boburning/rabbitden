//! A per-invocation seekable input for the pinned Nintendo DS family hasher.

use crate::{CartridgeHashError, decode_hash};
use std::{
    ffi::{c_int, c_void},
    io::{self, Read, Seek, SeekFrom},
    panic::{AssertUnwindSafe, catch_unwind},
};

const HEADER_BYTES: u64 = 512;
const MAX_HASHED_ARM_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Debug)]
pub enum NintendoDsHashError {
    Cartridge(CartridgeHashError),
    Read(io::Error),
}

impl From<CartridgeHashError> for NintendoDsHashError {
    fn from(error: CartridgeHashError) -> Self {
        Self::Cartridge(error)
    }
}

impl From<io::Error> for NintendoDsHashError {
    fn from(error: io::Error) -> Self {
        Self::Read(error)
    }
}

#[allow(
    unsafe_code,
    reason = "Synchronous callbacks borrow only the current seekable input"
)]
unsafe extern "C" {
    fn rabbitden_hash_nintendo_ds(
        context: *mut c_void,
        seek: unsafe extern "C" fn(*mut c_void, u64) -> c_int,
        read: unsafe extern "C" fn(*mut c_void, *mut u8, usize) -> usize,
        dsi: c_int,
        hash: *mut u8,
    ) -> c_int;
}

/// Validate a standalone cartridge and run the upstream algorithm on a seekable reader.
/// Reader failures invalidate even a digest that the upstream function reported as successful.
#[allow(
    unsafe_code,
    reason = "The reader and output stay live across the synchronous C call"
)]
pub fn hash_nintendo_ds<R: Read + Seek>(
    mut reader: R,
    dsi: bool,
) -> Result<String, NintendoDsHashError> {
    let length = reader.seek(SeekFrom::End(0))?;
    let header = read_validated_header(&mut reader, length, dsi)?;
    let mut input = Input {
        reader,
        header,
        length,
        position: 0,
        error: None,
    };
    let mut hash = [0_u8; 33];
    // SAFETY: C uses these callbacks and the matching context type synchronously.
    // It writes at most 33 bytes, retains no pointer, and owns no reader handle.
    let result = unsafe {
        rabbitden_hash_nintendo_ds(
            std::ptr::from_mut(&mut input).cast(),
            seek::<R>,
            read::<R>,
            c_int::from(dsi),
            hash.as_mut_ptr(),
        )
    };
    if let Some(error) = input.error {
        return Err(error.into());
    }
    Ok(decode_hash(result, hash)?)
}

struct ValidatedHeader {
    bytes: [u8; 2 * HEADER_BYTES as usize],
    length: usize,
}

fn read_validated_header(
    reader: &mut (impl Read + Seek),
    length: u64,
    dsi: bool,
) -> Result<ValidatedHeader, NintendoDsHashError> {
    use CartridgeHashError::{EngineRejected, MalformedImage, UnsupportedFormat};

    if length < HEADER_BYTES {
        return Err(MalformedImage.into());
    }
    let mut bytes = [0; 2 * HEADER_BYTES as usize];
    let (first, second) = bytes.split_at_mut(HEADER_BYTES as usize);
    reader.rewind()?;
    reader.read_exact(first)?;
    let mut payload_length = length;
    let prefixed =
        first.starts_with(&[0x2e, 0x00, 0x00, 0xea]) && first[0xb0..0xb4] == [0x44, 0x46, 0x96, 0];
    let header = if prefixed {
        payload_length -= HEADER_BYTES;
        if payload_length < HEADER_BYTES {
            return Err(MalformedImage.into());
        }
        reader.read_exact(second)?;
        second
    } else {
        first
    };

    if !matches!((dsi, header[0x12]), (false, 0 | 2) | (true, 2 | 3)) {
        return Err(UnsupportedFormat.into());
    }
    let field = |offset| {
        let value = u32::from_le_bytes(std::array::from_fn(|index| header[offset + index]));
        u64::from(value)
    };
    let arm9_size = field(0x2c);
    let arm7_size = field(0x3c);
    if arm9_size + arm7_size > MAX_HASHED_ARM_BYTES {
        return Err(EngineRejected.into());
    }
    let region_is_stored = |offset, size| {
        size != 0
            && (HEADER_BYTES..=i32::MAX as u64).contains(&offset)
            && offset + size <= payload_length
    };
    if !region_is_stored(field(0x20), arm9_size)
        || !region_is_stored(field(0x30), arm7_size)
        || field(0x68) > payload_length.min(i32::MAX as u64)
    {
        return Err(MalformedImage.into());
    }
    if dsi
        && (!region_is_stored(field(0x1c0), field(0x1cc))
            || !region_is_stored(field(0x1d0), field(0x1dc)))
    {
        return Err(MalformedImage.into());
    }
    Ok(ValidatedHeader {
        bytes,
        length: (1 + usize::from(prefixed)) * HEADER_BYTES as usize,
    })
}

struct Input<R> {
    reader: R,
    header: ValidatedHeader,
    length: u64,
    position: u64,
    error: Option<io::Error>,
}

#[allow(unsafe_code, reason = "C returns the pointer to the matching Input<R>")]
unsafe extern "C" fn seek<R: Read + Seek>(context: *mut c_void, offset: u64) -> c_int {
    // SAFETY: the synchronous call keeps the original, exclusively borrowed Input alive.
    let input = unsafe { &mut *context.cast::<Input<R>>() };
    let seek = input.perform(|input| {
        if offset > input.length {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Invalid cartridge seek",
            ));
        }
        input.position = offset;
        Ok(())
    });
    c_int::from(seek.is_some())
}

#[allow(
    unsafe_code,
    reason = "C provides its live hash region and the matching Input<R>"
)]
unsafe extern "C" fn read<R: Read + Seek>(
    context: *mut c_void,
    buffer: *mut u8,
    requested: usize,
) -> usize {
    // SAFETY: C provides a live buffer of this size. Initialize it before
    // borrowing it in Rust, including any suffix an upstream short read hashes.
    let (input, output) = unsafe {
        buffer.write_bytes(0, requested);
        (
            &mut *context.cast::<Input<R>>(),
            std::slice::from_raw_parts_mut(buffer, requested),
        )
    };
    input
        .perform(|input| {
            let available = (input.length - input.position).min(requested as u64) as usize;
            // Serve the exact header and prefix bytes already validated in Rust.
            let header_start = input.position.min(input.header.length as u64) as usize;
            let header_available = (input.header.length - header_start).min(available);
            output[..header_available].copy_from_slice(
                &input.header.bytes[header_start..header_start + header_available],
            );
            if header_available < available {
                let file_offset = input.position + header_available as u64;
                if input.reader.seek(SeekFrom::Start(file_offset))? != file_offset {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "Invalid cartridge seek",
                    ));
                }
                input
                    .reader
                    .read_exact(&mut output[header_available..available])?;
            }
            input.position += available as u64;
            Ok(available)
        })
        .unwrap_or(0)
}

impl<R> Input<R> {
    fn perform<T>(&mut self, operation: impl FnOnce(&mut Self) -> io::Result<T>) -> Option<T> {
        if self.error.is_some() {
            return None;
        }
        match catch_unwind(AssertUnwindSafe(|| operation(self))) {
            Ok(Ok(result)) => Some(result),
            Ok(Err(error)) => {
                self.error = Some(error);
                None
            }
            Err(_) => {
                self.error = Some(io::Error::other("Cartridge reader panicked"));
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn cartridge() -> Vec<u8> {
        let mut bytes = vec![0_u8; 0x20b];
        for (index, value) in [
            (0x20, 0x200_u32),
            (0x2c, 4),
            (0x30, 0x204),
            (0x3c, 4),
            (0x68, 0x208),
        ] {
            bytes[index..index + 4].copy_from_slice(&value.to_le_bytes());
        }
        bytes[0x200..].copy_from_slice(b"ARM9ARM7ICO");
        bytes
    }

    #[test]
    fn nintendo_ds_hashes_a_short_banner_and_ignores_a_supercard_prefix() {
        let cart = cartridge();
        let expected = "711438ce9622f0c8931f6759bc342349";
        assert_eq!(
            hash_nintendo_ds(Cursor::new(&cart), false).unwrap(),
            expected
        );
        let mut prefixed = vec![0; HEADER_BYTES as usize];
        prefixed[..4].copy_from_slice(&[0x2e, 0, 0, 0xea]);
        prefixed[0xb0..0xb4].copy_from_slice(&[0x44, 0x46, 0x96, 0]);
        assert!(matches!(
            hash_nintendo_ds(Cursor::new(&prefixed), false),
            Err(NintendoDsHashError::Cartridge(
                CartridgeHashError::MalformedImage
            ))
        ));
        prefixed.extend(&cart);
        assert_eq!(
            hash_nintendo_ds(Cursor::new(prefixed), false).unwrap(),
            expected
        );
    }

    #[test]
    fn nintendo_ds_rejects_incomplete_arm_regions_and_read_errors() {
        let mut invalid = cartridge();
        invalid[0x3c..0x40].copy_from_slice(&8_u32.to_le_bytes());
        assert!(matches!(
            hash_nintendo_ds(Cursor::new(invalid), false),
            Err(NintendoDsHashError::Cartridge(
                CartridgeHashError::MalformedImage
            ))
        ));
        struct RefusedArmRead(Cursor<Vec<u8>>);
        impl Read for RefusedArmRead {
            fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
                if self.0.position() == 0x200 {
                    return Err(io::Error::other("Read refused after header validation"));
                }
                self.0.read(output)
            }
        }
        impl Seek for RefusedArmRead {
            fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
                self.0.seek(position)
            }
        }
        let reader = RefusedArmRead(Cursor::new(cartridge()));
        assert!(matches!(
            hash_nintendo_ds(reader, false),
            Err(NintendoDsHashError::Read(_))
        ));
    }

    #[test]
    fn nintendo_ds_engine_reads_the_already_validated_header() {
        struct OneHeaderRead {
            bytes: Cursor<Vec<u8>>,
            header_read: bool,
        }
        impl Read for OneHeaderRead {
            fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
                if self.bytes.position() == 0 && std::mem::replace(&mut self.header_read, true) {
                    return Err(io::Error::other(
                        "Cartridge header changed after validation",
                    ));
                }
                self.bytes.read(output)
            }
        }
        impl Seek for OneHeaderRead {
            fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
                self.bytes.seek(position)
            }
        }
        let reader = OneHeaderRead {
            bytes: Cursor::new(cartridge()),
            header_read: false,
        };
        assert_eq!(
            hash_nintendo_ds(reader, false).unwrap(),
            "711438ce9622f0c8931f6759bc342349"
        );
    }
}

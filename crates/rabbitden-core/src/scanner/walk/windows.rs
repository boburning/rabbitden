//! Windows directory batches read directly from a retained handle.

use cap_std::fs::Dir;
use std::{ffi::OsString, io, mem::offset_of, os::windows::ffi::OsStringExt};
use windows_namespace_request_sys::{
    AlignedBuf,
    file_id::{FileIdInfo, QueryFileIdInfo},
    query::{FileInformationClass, PerformIntoError, QueryFileInformation},
};
use windows_sys::Win32::{
    Foundation::{ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_FILES},
    Storage::FileSystem::{
        FILE_FULL_DIR_INFO, FileFullDirectoryInfo, FileFullDirectoryRestartInfo,
    },
};

const DIRECTORY_BATCH_BYTES: usize = 64 * 1024;
const FILE_NAME_OFFSET: usize = offset_of!(FILE_FULL_DIR_INFO, FileName);

pub(super) struct ReadNames {
    buffer: AlignedBuf,
    restart: QueryFileInformation,
    next: QueryFileInformation,
    position: Option<usize>,
    first: bool,
    finished: bool,
}

pub(super) fn read_names(directory: &Dir) -> io::Result<ReadNames> {
    // These requests share a kernel enumeration cursor with each other. Only
    // this iterator advances it. The directory capability still opens children.
    let next = QueryFileInformation::new(
        directory.try_clone()?.into_std_file(),
        FileInformationClass::from_raw(FileFullDirectoryInfo),
    );
    let restart = QueryFileInformation::new(
        next.handle().clone(),
        FileInformationClass::from_raw(FileFullDirectoryRestartInfo),
    );
    let buffer =
        AlignedBuf::zeroed(DIRECTORY_BATCH_BYTES, align_of::<u64>()).map_err(io::Error::other)?;
    Ok(ReadNames {
        buffer,
        restart,
        next,
        position: None,
        first: true,
        finished: false,
    })
}

pub(super) fn directory_id(directory: &Dir) -> io::Result<FileIdInfo> {
    QueryFileIdInfo::new(directory.try_clone()?.into_std_file())
        .perform()
        .map_err(|error| io::Error::from_raw_os_error(error.code() as i32))
}

impl ReadNames {
    fn next_name(&mut self) -> io::Result<Option<OsString>> {
        loop {
            let position = match self.position {
                Some(position) => position,
                None if self.refill()? => 0,
                None => return Ok(None),
            };
            let (name, advance) = read_record(&self.buffer[position..])?;
            self.position = advance.map(|advance| position + advance);
            if name != "." && name != ".." {
                return Ok(Some(name));
            }
        }
    }

    fn refill(&mut self) -> io::Result<bool> {
        // Win32 does not return a byte count. Clear old contents before reading
        // the new batch, then use its bounded record offsets and name lengths.
        self.buffer.fill(0);
        let first = std::mem::replace(&mut self.first, false);
        let request = if first { &self.restart } else { &self.next };
        match request.perform_into(&mut self.buffer) {
            Ok(()) => Ok(true),
            Err(PerformIntoError::Win32(error))
                if error.code() == ERROR_NO_MORE_FILES
                    || (first && error.code() == ERROR_FILE_NOT_FOUND) =>
            {
                Ok(false)
            }
            Err(PerformIntoError::Win32(error)) => {
                Err(io::Error::from_raw_os_error(error.code() as i32))
            }
            Err(error) => Err(io::Error::other(error)),
        }
    }
}

impl Iterator for ReadNames {
    type Item = io::Result<OsString>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.finished {
            return None;
        }
        match self.next_name() {
            Ok(Some(name)) => Some(Ok(name)),
            Ok(None) => {
                self.finished = true;
                None
            }
            Err(error) => {
                self.finished = true;
                Some(Err(error))
            }
        }
    }
}

fn read_record(bytes: &[u8]) -> io::Result<(OsString, Option<usize>)> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidData, "Invalid directory information");
    let uint = |offset| -> Option<usize> {
        let bytes = bytes.get(offset..)?.first_chunk::<4>()?;
        usize::try_from(u32::from_le_bytes(*bytes)).ok()
    };
    let next = uint(offset_of!(FILE_FULL_DIR_INFO, NextEntryOffset)).ok_or_else(invalid)?;
    let length = uint(offset_of!(FILE_FULL_DIR_INFO, FileNameLength)).ok_or_else(invalid)?;
    let end = FILE_NAME_OFFSET.checked_add(length).ok_or_else(invalid)?;
    let name = bytes.get(FILE_NAME_OFFSET..end).ok_or_else(invalid)?;
    let advance = if next == 0 {
        None
    } else if next >= end && next < bytes.len() && next.is_multiple_of(align_of::<u64>()) {
        Some(next)
    } else {
        return Err(invalid());
    };
    if name.is_empty() || !length.is_multiple_of(2) {
        return Err(invalid());
    }
    let units: Vec<_> = name
        .as_chunks::<2>()
        .0
        .iter()
        .map(|bytes| u16::from_le_bytes(*bytes))
        .collect();
    if units
        .iter()
        .any(|unit| matches!(*unit, 0 | 0x2f | 0x3a | 0x5c))
    {
        return Err(invalid());
    }
    Ok((OsString::from_wide(&units), advance))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::BTreeSet, fs};

    #[test]
    fn enumerates_multiple_batches_without_restarting_the_shared_cursor() {
        let temp = tempfile::tempdir().unwrap();
        let mut expected = BTreeSet::new();
        for index in 0..800 {
            let name = format!("fixture-{index:04}-with-room-for-unicode-α.bin");
            fs::write(temp.path().join(&name), b"fixture").unwrap();
            expected.insert(OsString::from(name));
        }
        let root = super::super::super::open_root_directory(temp.path()).unwrap();
        let observed: Vec<_> = read_names(&root.directory)
            .unwrap()
            .collect::<io::Result<_>>()
            .unwrap();
        assert_eq!(observed.len(), expected.len());
        assert_eq!(observed.into_iter().collect::<BTreeSet<_>>(), expected);
    }

    #[test]
    fn rejects_records_that_cross_their_batch_or_contain_path_separators() {
        let mut batch = [0; 128];
        let write_field = |batch: &mut [u8], offset, value: u32| {
            batch[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        };
        write_field(
            &mut batch,
            offset_of!(FILE_FULL_DIR_INFO, FileNameLength),
            2,
        );
        batch[FILE_NAME_OFFSET] = b'x';
        assert_eq!(read_record(&batch).unwrap(), (OsString::from("x"), None));
        write_field(
            &mut batch,
            offset_of!(FILE_FULL_DIR_INFO, NextEntryOffset),
            128,
        );
        assert!(read_record(&batch).is_err());
        write_field(
            &mut batch,
            offset_of!(FILE_FULL_DIR_INFO, NextEntryOffset),
            0,
        );
        batch[FILE_NAME_OFFSET] = b'\\';
        assert!(read_record(&batch).is_err());
        write_field(
            &mut batch,
            offset_of!(FILE_FULL_DIR_INFO, FileNameLength),
            u32::MAX,
        );
        assert!(read_record(&batch).is_err());
    }
}

use std::{fs::File, io};

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum FileIdentity {
    DeviceIndex {
        device: u64,
        index: u64,
    },
    #[cfg(windows)]
    Windows(windows_namespace_request_sys::file_id::FileIdInfo),
}

impl FileIdentity {
    #[cfg(unix)]
    pub(super) fn read(file: &File) -> io::Result<Self> {
        Ok(Self::from_metadata(&file.metadata()?))
    }

    #[cfg(unix)]
    fn from_metadata(metadata: &std::fs::Metadata) -> Self {
        use std::os::unix::fs::MetadataExt;

        Self::DeviceIndex {
            device: metadata.dev(),
            index: metadata.ino(),
        }
    }

    #[cfg(unix)]
    pub(crate) fn at_path(path: &std::path::Path) -> io::Result<Self> {
        Ok(Self::from_metadata(&std::fs::symlink_metadata(path)?))
    }

    #[cfg(windows)]
    pub(crate) fn at_path(path: &std::path::Path) -> io::Result<Self> {
        Self::read(&crate::paths::open_no_follow(path)?)
    }

    #[cfg(windows)]
    pub(super) fn read(file: &File) -> io::Result<Self> {
        use windows_namespace_request_sys::{
            file_id::QueryFileIdInfo, file_info::QueryFileInformationByHandle,
            volume::QueryVolumeInformation,
        };
        use windows_sys::Win32::Foundation::{
            ERROR_INVALID_FUNCTION, ERROR_INVALID_LEVEL, ERROR_INVALID_PARAMETER,
            ERROR_NOT_SUPPORTED,
        };

        let request = QueryFileIdInfo::new(file.try_clone()?);
        match request.perform() {
            Ok(id) if id.file_id() != [0; 16] => return Ok(Self::Windows(id)),
            Ok(_) => {}
            Err(error)
                if matches!(
                    error.code(),
                    ERROR_INVALID_FUNCTION
                        | ERROR_INVALID_LEVEL
                        | ERROR_INVALID_PARAMETER
                        | ERROR_NOT_SUPPORTED
                ) => {}
            Err(error) => return Err(io::Error::from_raw_os_error(error.code() as i32)),
        }
        // ReFS can have different 128-bit IDs with the same 64-bit legacy
        // index. Accept legacy IDs only when the handle identifies a known
        // filesystem that uses them.
        let volume = QueryVolumeInformation::new(request.handle().clone())
            .perform()
            .map_err(|error| io::Error::from_raw_os_error(error.code() as i32))?;
        let info = QueryFileInformationByHandle::new(request.handle().clone())
            .perform()
            .map_err(|error| io::Error::from_raw_os_error(error.code() as i32))?;
        let index = u64::from(info.nFileIndexHigh) << 32 | u64::from(info.nFileIndexLow);
        if !usable_legacy_index(&volume.filesystem_name().to_string_lossy(), index) {
            return Err(io::Error::other(
                "The volume did not report a usable file ID",
            ));
        }
        Ok(Self::DeviceIndex {
            device: u64::from(info.dwVolumeSerialNumber),
            index,
        })
    }

    #[cfg(windows)]
    pub(super) fn is_legacy(&self) -> bool {
        matches!(self, Self::DeviceIndex { .. })
    }

    #[cfg(windows)]
    pub(super) fn local_ntfs_key(&self, file: &File) -> Option<[u8; 24]> {
        use windows_namespace_request_sys::{
            final_path::{FinalPathFlags, QueryFinalPath},
            volume::QueryVolumeInformation,
        };

        let Self::Windows(id) = self else { return None };
        let query = QueryVolumeInformation::new(file.try_clone().ok()?);
        let volume = query.perform().ok()?;
        if !volume
            .filesystem_name()
            .to_string_lossy()
            .eq_ignore_ascii_case("NTFS")
        {
            return None;
        }
        // Network shares have no volume GUID path, even when mapped to a drive letter.
        QueryFinalPath::new(query.handle().clone())
            .with_flags(FinalPathFlags::VOLUME_NAME_GUID | FinalPathFlags::NAME_OPENED)
            .perform()
            .ok()?;

        let mut key = [0; 24];
        key[..8].copy_from_slice(&id.volume_serial_number().to_le_bytes());
        key[8..].copy_from_slice(&id.file_id());
        Some(key)
    }
}

#[cfg(windows)]
fn usable_legacy_index(filesystem: &str, index: u64) -> bool {
    index != 0
        && index != u64::MAX
        && ["NTFS", "FAT", "FAT32", "exFAT", "UDF", "UDFS", "CDFS"]
            .iter()
            .any(|name| filesystem.eq_ignore_ascii_case(name))
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn only_known_filesystems_can_supply_a_legacy_identity() {
        assert!(usable_legacy_index("exFAT", 7));
        assert!(usable_legacy_index("NTFS", 7));
        assert!(!usable_legacy_index("ReFS", 7));
        assert!(!usable_legacy_index("unknown", 7));
        assert!(!usable_legacy_index("FAT32", u64::MAX));
        assert!(!usable_legacy_index("FAT32", 0));
    }
}

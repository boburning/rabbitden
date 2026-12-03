//! Entry kinds shared by local paths and document providers.

use std::fs::FileType;

/// The access that an adapter can provide for an observed entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    Directory,
    ByteFile,
    Other,
}

impl From<FileType> for EntryKind {
    fn from(file_type: FileType) -> Self {
        if file_type.is_dir() {
            Self::Directory
        } else if file_type.is_file() {
            Self::ByteFile
        } else {
            Self::Other
        }
    }
}

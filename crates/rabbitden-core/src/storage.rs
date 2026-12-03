//! Source references and entry kinds shared by local paths and document providers.

use serde::Serialize;
use std::fs::FileType;

/// An Android document tree's provider identity, without the device grant.
#[derive(Serialize)]
pub struct DocumentTree<'a> {
    authority: &'a str,
    // Android providers own the meaning of this Java String. Preserve its
    // UTF-16 code units even when they do not form a Unicode scalar string.
    document_id: &'a [u16],
}

impl<'a> DocumentTree<'a> {
    pub fn new(authority: &'a str, document_id: &'a [u16]) -> Option<Self> {
        if authority.is_empty() || document_id.is_empty() {
            return None;
        }
        Some(Self {
            authority,
            document_id,
        })
    }
}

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

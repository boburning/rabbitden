//! Source references and entry kinds shared by local paths and document providers.

use serde::Serialize;
use std::fs::Metadata;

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

/// Storage facts observed by an adapter within its access scope.
/// The adapter still owns the handle or grant required for each operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageEntry {
    Directory { can_create_file: bool },
    ByteFile { declared_size: Option<u64> },
    Other,
}

impl From<&Metadata> for StorageEntry {
    fn from(metadata: &Metadata) -> Self {
        if metadata.is_dir() {
            // A desktop metadata read alone does not grant output access.
            Self::Directory {
                can_create_file: false,
            }
        } else if metadata.is_file() {
            Self::ByteFile {
                declared_size: Some(metadata.len()),
            }
        } else {
            Self::Other
        }
    }
}

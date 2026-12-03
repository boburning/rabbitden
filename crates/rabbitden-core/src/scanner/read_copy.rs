use super::{open_at_current_path, open_root_directory, verify_root, verify_unchanged};
use crate::{Error, Result, fingerprint::fingerprint_reader, paths::verify_saved_root_path};
use std::{
    io::Read,
    path::{Component, Path},
};

/// Read a single registered copy with a bounded buffer and the scanner's
/// handle-relative access checks. Validate the bytes against its scan evidence.
pub(crate) fn read_verified_copy(
    root: &Path,
    relative: &Path,
    expected_bytes: u64,
    expected_sha256: &str,
    limit: usize,
) -> Result<Option<Vec<u8>>> {
    if relative.as_os_str().is_empty()
        || !relative
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
    {
        return Err(Error::InvalidStoredValue(
            "Invalid relative copy path".into(),
        ));
    }
    let path = root.join(relative);
    let access_error = |source| Error::ScanSource {
        path: path.clone(),
        source,
    };
    verify_saved_root_path(root)?;
    let source = open_root_directory(root).map_err(access_error)?;
    verify_root(root, Some(&source)).map_err(access_error)?;
    verify_saved_root_path(root)?;
    let mut file = open_at_current_path(&source.directory, relative).map_err(access_error)?;
    let opened = file.metadata().map_err(access_error)?;
    if !opened.is_file() || opened.len() != expected_bytes || opened.len() > limit as u64 {
        return Ok(None);
    }
    let mut bytes = Vec::with_capacity(opened.len() as usize);
    file.by_ref()
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(access_error)?;
    if bytes.len() as u64 != expected_bytes {
        return Ok(None);
    }
    verify_unchanged(
        || open_at_current_path(&source.directory, relative),
        &file,
        &opened,
    )
    .map_err(|(_, error)| access_error(error))?;
    verify_root(root, Some(&source)).map_err(access_error)?;
    verify_saved_root_path(root)?;
    let fingerprint = fingerprint_reader(bytes.as_slice(), Some(expected_bytes), || Ok(()))
        .map_err(|error| access_error(std::io::Error::other(error)))?;
    Ok((fingerprint.sha256 == expected_sha256).then_some(bytes))
}

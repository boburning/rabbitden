use super::{open_at_current_path, open_root_directory, verify_root, verify_unchanged};
use crate::{
    Error, Result,
    fingerprint::{FingerprintError, fingerprint_reader},
    paths::verify_saved_root_path,
};
use std::{
    fs::File,
    io::{self, Read},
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
    let bytes = observe_copy(root, relative, expected_bytes, |file| {
        if expected_bytes > limit as u64 {
            return Ok(None);
        }
        let mut bytes = Vec::with_capacity(expected_bytes as usize);
        file.take(limit as u64 + 1).read_to_end(&mut bytes)?;
        Ok((bytes.len() as u64 == expected_bytes).then_some(bytes))
    })?;
    let Some(bytes) = bytes else {
        return Ok(None);
    };
    let fingerprint = fingerprint_reader(bytes.as_slice(), Some(expected_bytes), || Ok(()))
        .map_err(|source| Error::ScanSource {
            path: root.join(relative),
            source: io::Error::other(source),
        })?;
    Ok((fingerprint.sha256 == expected_sha256).then_some(bytes))
}

/// Verify a scanned copy in fixed-size chunks without buffering its contents.
pub(crate) fn verify_copy_fingerprint(
    root: &Path,
    relative: &Path,
    expected_bytes: u64,
    expected_sha256: &str,
) -> Result<bool> {
    Ok(observe_copy(
        root,
        relative,
        expected_bytes,
        |file| match fingerprint_reader(file, Some(expected_bytes), || Ok(())) {
            Ok(fingerprint) => Ok(Some(fingerprint.sha256 == expected_sha256)),
            Err(FingerprintError::LengthChanged { .. }) => Ok(None),
            Err(FingerprintError::Io(error) | FingerprintError::Cancelled(error)) => Err(error),
        },
    )?
    .unwrap_or(false))
}

fn observe_copy<T>(
    root: &Path,
    relative: &Path,
    expected_bytes: u64,
    read: impl FnOnce(&mut File) -> io::Result<Option<T>>,
) -> Result<Option<T>> {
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
    if !opened.is_file() || opened.len() != expected_bytes {
        return Ok(None);
    }
    let Some(result) = read(&mut file).map_err(access_error)? else {
        return Ok(None);
    };
    verify_unchanged(
        || open_at_current_path(&source.directory, relative),
        &file,
        &opened,
    )
    .map_err(|(_, error)| access_error(error))?;
    verify_root(root, Some(&source)).map_err(access_error)?;
    verify_saved_root_path(root)?;
    Ok(Some(result))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn observed_length_mismatch_is_returned_before_the_post_read_check() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let relative = Path::new("disc.chd");
        let path = root.join(relative);
        fs::write(&path, b"original").unwrap();

        let result = observe_copy(&root, relative, 8, |file| {
            fs::write(&path, b"short")?;
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes)?;
            assert_eq!(bytes, b"short");
            Ok(None::<()>)
        })
        .unwrap();

        assert_eq!(result, None);
    }
}

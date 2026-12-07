use super::{RetroArchRecoveryFile, RetroArchRecoveryFiles};
use crate::{
    Result,
    backup::file_error,
    fingerprint::{FingerprintError, fingerprint_reader},
    paths::open_no_follow,
    store::MAX_SAVE_BYTES,
};
use std::{
    fs::{self, File},
    io::{self, Read as _},
    path::{Path, PathBuf},
    time::SystemTime,
};

const SCAN_LIMIT: usize = 64;
const RESULT_LIMIT: usize = 16;
const READ_BUDGET: u64 = 4 * MAX_SAVE_BYTES;

struct RecoveryCandidate {
    path: PathBuf,
    display: PathBuf,
    checksum: String,
    modified: Option<SystemTime>,
}

enum RecoveryCheck {
    Verified(RetroArchRecoveryFile),
    Changed,
    Unreadable,
}

pub(super) fn read(
    directory: &Path,
    display: &Path,
    checksum_for: impl for<'a> Fn(&'a str) -> Option<&'a str>,
) -> Result<RetroArchRecoveryFiles> {
    let mut found = RetroArchRecoveryFiles::default();
    let mut entries = fs::read_dir(directory).map_err(|error| file_error(display, error))?;
    let mut candidates = Vec::new();
    for entry in entries.by_ref().take(SCAN_LIMIT) {
        let entry = entry.map_err(|error| file_error(display, error))?;
        let name = entry.file_name();
        let Some(checksum) = name.to_str().and_then(&checksum_for) else {
            continue;
        };
        let path = entry.path();
        candidates.push(RecoveryCandidate {
            modified: fs::symlink_metadata(&path)
                .and_then(|metadata| metadata.modified())
                .ok(),
            path,
            display: display.join(&name),
            checksum: checksum.into(),
        });
    }
    found.truncated = entries.next().is_some() || candidates.len() > RESULT_LIMIT;
    candidates.sort_unstable_by(|first, second| {
        second
            .modified
            .cmp(&first.modified)
            .then_with(|| first.path.cmp(&second.path))
    });
    let mut remaining = READ_BUDGET;
    for candidate in candidates.into_iter().take(RESULT_LIMIT) {
        // Reserve the largest possible read before opening another candidate.
        if remaining < MAX_SAVE_BYTES + 1 {
            found.truncated = true;
            break;
        }
        match verify_candidate(candidate, &mut remaining) {
            RecoveryCheck::Verified(file) => found.files.push(file),
            RecoveryCheck::Changed => found.changed += 1,
            RecoveryCheck::Unreadable => found.unreadable += 1,
        }
    }
    Ok(found)
}

pub(super) fn open_file(path: &Path) -> io::Result<File> {
    let file = open_no_follow(path)?;
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::MetadataExt as _;
        let metadata = file.metadata()?;
        if !metadata.is_file() || metadata.nlink() != 1 || metadata.mode() & 0o077 != 0 {
            return Err(io::Error::other("Choose a private regular recovery file"));
        }
    }
    Ok(file)
}

fn verify_candidate(candidate: RecoveryCandidate, remaining: &mut u64) -> RecoveryCheck {
    let open = || open_file(&candidate.path).and_then(same_file::Handle::from_file);
    let Ok(file) = open() else {
        return RecoveryCheck::Unreadable;
    };
    let Ok(metadata) = file.as_file().metadata() else {
        return RecoveryCheck::Unreadable;
    };
    let size_bytes = metadata.len();
    if !metadata.is_file() || size_bytes == 0 || size_bytes > MAX_SAVE_BYTES {
        return RecoveryCheck::Changed;
    }
    *remaining -= size_bytes + 1;
    let verified = fingerprint_reader(
        file.as_file().take(size_bytes + 1),
        Some(size_bytes),
        || Ok(()),
    );
    match verified {
        Ok(fingerprint) if fingerprint.sha256 == candidate.checksum => {}
        Ok(_) | Err(FingerprintError::LengthChanged { .. }) => return RecoveryCheck::Changed,
        Err(_) => return RecoveryCheck::Unreadable,
    }
    match open() {
        Ok(current) if current == file => {}
        Ok(_) => return RecoveryCheck::Changed,
        Err(_) => return RecoveryCheck::Unreadable,
    }
    let Some(path) = candidate.display.to_str() else {
        return RecoveryCheck::Unreadable;
    };
    RecoveryCheck::Verified(RetroArchRecoveryFile {
        path: path.into(),
        saved_sha256: candidate.checksum,
        size_bytes: size_bytes as u32,
        checkpoint_record_sha256: None,
    })
}

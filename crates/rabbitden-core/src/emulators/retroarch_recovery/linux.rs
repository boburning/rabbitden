use super::{RetroArchRecoveryKind, recovery_scope};
use crate::{
    Channel, Error, Result,
    backup::file_error,
    fingerprint::{LocalFingerprint, fingerprint_reader},
    paths::open_no_follow,
    store::stage_snapshot_bytes,
};
use cap_fs_ext::DirExt as _;
use cap_std::{
    ambient_authority,
    fs::{Dir, DirBuilder, DirBuilderExt, MetadataExt as _},
};
use std::{
    fs,
    io::{self, Read as _},
    os::{fd::AsRawFd as _, unix::fs::MetadataExt as _},
    path::{Path, PathBuf},
};

pub(crate) async fn retain_checkpoint(
    channel: Channel,
    copy_id: String,
    source_sha256: String,
    content: Vec<u8>,
    fingerprint: LocalFingerprint,
) -> Result<String> {
    tokio::task::spawn_blocking(move || {
        let directories = channel
            .directories()
            .ok_or(Error::DataDirectoryUnavailable)?;
        let root = directories
            .cache
            .parent()
            .and_then(Path::parent)
            .ok_or(Error::DataDirectoryUnavailable)?;
        let scope = recovery_scope(&copy_id, &source_sha256, RetroArchRecoveryKind::Checkpoint);
        let parts = [channel.application_id(), "cache", &scope];
        fs::create_dir_all(root).map_err(|error| file_error(root, error))?;
        retain(root, parts, &content, &fingerprint)
    })
    .await?
}

fn open_scope(root: &Path, parts: [&str; 3], create: bool) -> io::Result<Dir> {
    let mut directory = Dir::open_ambient_dir(root, ambient_authority())?;
    let mut options = DirBuilder::new();
    options.mode(0o700);
    for part in parts {
        if create {
            match directory.create_dir_with(part, &options) {
                Ok(()) => (),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => (),
                Err(error) => return Err(error),
            }
        }
        directory = directory.open_dir_nofollow(part)?;
    }
    if directory.dir_metadata()?.mode() & 0o077 != 0 {
        return Err(io::Error::other(
            "The checkpoint recovery folder must be private",
        ));
    }
    Ok(directory)
}

fn directory_identity(directory: &Dir) -> io::Result<same_file::Handle> {
    same_file::Handle::from_file(directory.try_clone()?.into_std_file())
}

fn retain(
    root: &Path,
    parts: [&str; 3],
    content: &[u8],
    fingerprint: &LocalFingerprint,
) -> Result<String> {
    let display = parts
        .into_iter()
        .fold(root.to_owned(), |path, part| path.join(part));
    let directory = open_scope(root, parts, true).map_err(|error| file_error(&display, error))?;
    let identity = directory_identity(&directory).map_err(|error| file_error(&display, error))?;
    // Use the same descriptor-relative publication path as Linux emulator
    // preferences. Keep the handle until the write and recheck complete.
    let anchored = PathBuf::from(format!("/proc/self/fd/{}", directory.as_raw_fd()));
    let name = format!("retroarch-save-{}.state.auto", fingerprint.sha256);
    let output = anchored.join(&name);
    let reported = display.join(name);
    let reported_name = reported
        .to_str()
        .ok_or_else(|| Error::UnsupportedPath(reported.clone()))?
        .to_owned();

    let check_binding = || {
        let current = open_scope(root, parts, false)
            .and_then(|current| directory_identity(&current))
            .map_err(|error| file_error(&display, error))?;
        if current != identity {
            return Err(file_error(
                &display,
                io::Error::other("The checkpoint recovery folder changed"),
            ));
        }
        Ok(current)
    };
    if let Err(error) = publish_checkpoint(&output, content, fingerprint, check_binding) {
        match error {
            Error::BackupDestinationInUse(_) => verify_existing(&output, fingerprint)?,
            error => return Err(error),
        }
    }
    check_binding()?;
    Ok(reported_name)
}

fn publish_checkpoint(
    output: &Path,
    content: &[u8],
    fingerprint: &LocalFingerprint,
    check_binding: impl FnOnce() -> Result<same_file::Handle>,
) -> Result<()> {
    if output.symlink_metadata().is_ok() {
        return Err(Error::BackupDestinationInUse(output.into()));
    }
    let size = i64::try_from(fingerprint.size_bytes).map_err(|_| {
        Error::InvalidSaveSnapshot("The checkpoint size exceeds the recovery limit")
    })?;
    let (staged, _) = stage_snapshot_bytes(content, size, &fingerprint.sha256, output)?;
    if let Some(error) = staged.publish_with_check(output, check_binding)? {
        return Err(file_error(output, error));
    }
    Ok(())
}

fn verify_existing(output: &Path, fingerprint: &LocalFingerprint) -> Result<()> {
    let file = open_no_follow(output).map_err(|error| file_error(output, error))?;
    let metadata = file.metadata().map_err(|error| file_error(output, error))?;
    if !metadata.is_file() || metadata.nlink() != 1 || metadata.mode() & 0o077 != 0 {
        return Err(Error::BackupDestinationInUse(output.into()));
    }
    let read = fingerprint_reader(
        (&file).take(fingerprint.size_bytes + 1),
        Some(fingerprint.size_bytes),
        || Ok(()),
    )
    .map_err(|error| file_error(output, io::Error::other(error)))?;
    if read.sha256 != fingerprint.sha256 {
        return Err(Error::BackupDestinationInUse(output.into()));
    }
    file.sync_all().map_err(|error| file_error(output, error))?;
    let held = same_file::Handle::from_file(file).map_err(|error| file_error(output, error))?;
    let current = open_no_follow(output)
        .and_then(same_file::Handle::from_file)
        .map_err(|error| file_error(output, error))?;
    if held != current {
        return Err(Error::BackupDestinationInUse(output.into()));
    }
    let directory = output.parent().ok_or(Error::DataDirectoryUnavailable)?;
    fs::File::open(directory)
        .and_then(|folder| folder.sync_all())
        .map_err(|error| file_error(directory, error))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_verified_private_checkpoint_and_preserves_occupied_bytes() {
        let root = tempfile::tempdir().unwrap();
        let content = b"verified checkpoint";
        let fingerprint = fingerprint_reader(content.as_slice(), None, || Ok(())).unwrap();
        let parts = ["channel", "cache", "checkpoint-scope"];
        let target = retain(root.path(), parts, content, &fingerprint).unwrap();
        let file = Path::new(&target);
        assert_eq!(fs::read(file).unwrap(), content);
        assert_eq!(file.metadata().unwrap().mode() & 0o077, 0);
        assert_eq!(
            retain(root.path(), parts, content, &fingerprint).unwrap(),
            target
        );
        fs::write(file, b"occupied").unwrap();
        assert!(retain(root.path(), parts, content, &fingerprint).is_err());
        assert_eq!(fs::read(file).unwrap(), b"occupied");
    }

    #[test]
    fn refuses_a_linked_cache_namespace() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), root.path().join("channel")).unwrap();
        let content = b"checkpoint";
        let fingerprint = fingerprint_reader(content.as_slice(), None, || Ok(())).unwrap();
        assert!(
            retain(
                root.path(),
                ["channel", "cache", "scope"],
                content,
                &fingerprint
            )
            .is_err()
        );
        assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
    }
}

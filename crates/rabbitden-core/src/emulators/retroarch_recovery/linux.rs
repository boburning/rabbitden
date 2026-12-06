use super::{
    RetroArchRecoveryFiles, RetroArchRecoveryKind, reader, recovery_scope, workspace_files,
};
use crate::{
    Channel, Error, LibraryLocation, Result, SaveFileExport,
    backup::file_error,
    fingerprint::{LocalFingerprint, fingerprint_reader},
    store::{export_verified_linux_recovery_file, stage_snapshot_bytes},
};
use cap_fs_ext::DirExt as _;
use cap_std::{
    ambient_authority,
    fs::{Dir, DirBuilder, DirBuilderExt, MetadataExt as _},
};
use std::{
    fs,
    io::{self, Read as _},
    os::fd::AsRawFd as _,
    path::{Path, PathBuf},
};

pub(crate) async fn retain(
    channel: Option<Channel>,
    database: &Path,
    copy_id: String,
    source_sha256: String,
    content: Vec<u8>,
    fingerprint: LocalFingerprint,
    kind: RetroArchRecoveryKind,
) -> Result<String> {
    let database = database.to_owned();
    tokio::task::spawn_blocking(move || {
        let location = match channel {
            Some(channel) => LibraryLocation::Channel(channel),
            None => LibraryLocation::Explicit(database),
        };
        let (root, parts) = scope_path(&location, &copy_id, &source_sha256, kind)?;
        fs::create_dir_all(&root).map_err(|error| file_error(&root, error))?;
        retain_at(
            &root,
            parts.each_ref().map(String::as_str),
            &content,
            &fingerprint,
            kind,
        )
    })
    .await?
}

fn open_scope(root: &Path, parts: [&str; 3], create: bool) -> io::Result<Dir> {
    let mut directory = Dir::open_ambient_dir(root, ambient_authority())?;
    let owner = rustix::process::geteuid().as_raw();
    check_directory(&directory, owner, 0o022)?;
    let mut options = DirBuilder::new();
    options.mode(0o700);
    for (index, part) in parts.into_iter().enumerate() {
        if create {
            match directory.create_dir_with(part, &options) {
                Ok(()) => (),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => (),
                Err(error) => return Err(error),
            }
        }
        directory = directory.open_dir_nofollow(part)?;
        let forbidden_mode = if index == parts.len() - 1 {
            0o077
        } else {
            0o022
        };
        check_directory(&directory, owner, forbidden_mode)?;
    }
    Ok(directory)
}

fn check_directory(directory: &Dir, owner: u32, forbidden_mode: u32) -> io::Result<()> {
    let metadata = directory.dir_metadata()?;
    if metadata.uid() != owner || metadata.mode() & forbidden_mode != 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "The RetroArch recovery path must be owned by this user and protected from other users",
        ));
    }
    Ok(())
}

fn directory_identity(directory: &Dir) -> io::Result<same_file::Handle> {
    same_file::Handle::from_file(directory.try_clone()?.into_std_file())
}

fn directory_path(directory: &Dir) -> PathBuf {
    PathBuf::from(format!("/proc/self/fd/{}", directory.as_raw_fd()))
}

fn scope_path(
    location: &LibraryLocation,
    copy_id: &str,
    source_sha256: &str,
    kind: RetroArchRecoveryKind,
) -> Result<(PathBuf, [String; 3])> {
    use crate::channel::{RETROARCH_WORKSPACE_NAMESPACE, explicit_workspace_cache};

    let scope = recovery_scope(copy_id, source_sha256, kind);
    match location {
        LibraryLocation::Channel(channel) => {
            let directories = channel
                .directories()
                .ok_or(Error::DataDirectoryUnavailable)?;
            let root = directories
                .cache
                .parent()
                .and_then(Path::parent)
                .ok_or(Error::DataDirectoryUnavailable)?;
            Ok((
                root.to_owned(),
                [channel.application_id().into(), "cache".into(), scope],
            ))
        }
        LibraryLocation::Explicit(database) => {
            let (root, workspace) = explicit_workspace_cache(database)?;
            Ok((
                root,
                [RETROARCH_WORKSPACE_NAMESPACE.into(), workspace, scope],
            ))
        }
    }
}

fn existing_scope(
    location: &LibraryLocation,
    copy_id: &str,
    source_sha256: &str,
    kind: RetroArchRecoveryKind,
) -> Result<Option<(PathBuf, Dir)>> {
    let (root, parts) = scope_path(location, copy_id, source_sha256, kind)?;
    let display = parts
        .iter()
        .fold(root.clone(), |path, part| path.join(part));
    match open_scope(&root, parts.each_ref().map(String::as_str), false) {
        Ok(directory) => Ok(Some((display, directory))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(file_error(&display, error)),
    }
}

fn recovery_suffix(kind: RetroArchRecoveryKind) -> &'static str {
    match kind {
        RetroArchRecoveryKind::Checkpoint => ".state.auto",
        RetroArchRecoveryKind::CartridgeSave => ".srm",
    }
}

fn recovery_checksum(name: &str, kind: RetroArchRecoveryKind) -> Option<&str> {
    let checksum = name
        .strip_prefix("retroarch-save-")?
        .strip_suffix(recovery_suffix(kind))?;
    (checksum.len() == 64
        && checksum
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)))
    .then_some(checksum)
}

pub(super) fn read(
    location: &LibraryLocation,
    copy_id: &str,
    source_sha256: &str,
    kind: RetroArchRecoveryKind,
) -> Result<RetroArchRecoveryFiles> {
    let Some((display, directory)) = existing_scope(location, copy_id, source_sha256, kind)? else {
        return Ok(RetroArchRecoveryFiles::default());
    };
    reader::read(&directory_path(&directory), &display, |name| {
        recovery_checksum(name, kind)
    })
}

pub(super) fn export(
    location: &LibraryLocation,
    copy_id: &str,
    source_sha256: &str,
    kind: RetroArchRecoveryKind,
    selected: &Path,
    destination: &Path,
) -> Result<SaveFileExport> {
    let (display, directory) =
        existing_scope(location, copy_id, source_sha256, kind)?.ok_or_else(|| wrong_file(kind))?;
    let reserved = workspace_files(location)?;
    export_from_scope(&directory, &display, &reserved, kind, selected, destination)
}

fn wrong_file(kind: RetroArchRecoveryKind) -> Error {
    Error::InvalidSaveSnapshot(match kind {
        RetroArchRecoveryKind::Checkpoint => "Choose a retained checkpoint for this copy",
        RetroArchRecoveryKind::CartridgeSave => "Choose a retained cartridge save for this copy",
    })
}

fn export_from_scope(
    directory: &Dir,
    display: &Path,
    reserved: &[PathBuf],
    kind: RetroArchRecoveryKind,
    selected: &Path,
    destination: &Path,
) -> Result<SaveFileExport> {
    if selected.parent() != Some(display) {
        return Err(wrong_file(kind));
    }
    let name = selected
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| wrong_file(kind))?;
    let checksum = recovery_checksum(name, kind).ok_or_else(|| wrong_file(kind))?;
    let source = directory_path(directory).join(name);
    export_verified_linux_recovery_file(&source, reserved, checksum, destination, || {
        reader::open_file(&source)
    })
}

fn retain_at(
    root: &Path,
    parts: [&str; 3],
    content: &[u8],
    fingerprint: &LocalFingerprint,
    kind: RetroArchRecoveryKind,
) -> Result<String> {
    let display = parts
        .into_iter()
        .fold(root.to_owned(), |path, part| path.join(part));
    let directory = open_scope(root, parts, true).map_err(|error| file_error(&display, error))?;
    let identity = directory_identity(&directory).map_err(|error| file_error(&display, error))?;
    // Use the same descriptor-relative publication path as Linux emulator
    // preferences. Keep the handle until the write and recheck complete.
    let anchored = directory_path(&directory);
    let suffix = recovery_suffix(kind);
    let name = format!("retroarch-save-{}{suffix}", fingerprint.sha256);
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
                io::Error::other("The RetroArch recovery folder changed"),
            ));
        }
        Ok(current)
    };
    if let Err(error) = publish_recovery(&output, content, fingerprint, check_binding) {
        match error {
            Error::BackupDestinationInUse(_) => verify_existing(&output, fingerprint)?,
            error => return Err(error),
        }
    }
    check_binding()?;
    Ok(reported_name)
}

fn publish_recovery(
    output: &Path,
    content: &[u8],
    fingerprint: &LocalFingerprint,
    check_binding: impl FnOnce() -> Result<same_file::Handle>,
) -> Result<()> {
    if output.symlink_metadata().is_ok() {
        return Err(Error::BackupDestinationInUse(output.into()));
    }
    let size = i64::try_from(fingerprint.size_bytes)
        .map_err(|_| Error::InvalidSaveSnapshot("The save size exceeds the recovery limit"))?;
    let (staged, _) = stage_snapshot_bytes(content, size, &fingerprint.sha256, output)?;
    if let Some(error) = staged.publish_with_check(output, check_binding)? {
        return Err(file_error(output, error));
    }
    Ok(())
}

fn verify_existing(output: &Path, fingerprint: &LocalFingerprint) -> Result<()> {
    let file = reader::open_file(output).map_err(|error| file_error(output, error))?;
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
    let current = reader::open_file(output)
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
    use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};

    #[test]
    fn refuses_a_writable_cache_parent_before_creating_a_recovery_scope() {
        let root = tempfile::tempdir().unwrap();
        let channel = root.path().join("channel");
        let cache = channel.join("cache");
        fs::create_dir_all(&cache).unwrap();
        for path in [root.path(), &channel, &cache] {
            fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let parts = ["channel", "cache", "scope"];
        let scope = cache.join("scope");
        for path in [root.path(), &channel, &cache] {
            fs::set_permissions(path, fs::Permissions::from_mode(0o775)).unwrap();
            assert_eq!(
                open_scope(root.path(), parts, true).unwrap_err().kind(),
                io::ErrorKind::PermissionDenied
            );
            assert!(!scope.exists());
            fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        assert!(open_scope(root.path(), parts, true).is_ok());
    }

    #[test]
    fn keeps_cartridge_saves_separate_from_checkpoints_for_the_same_copy() {
        let root = tempfile::tempdir().unwrap();
        let content = b"test recovery bytes";
        let fingerprint = fingerprint_reader(content.as_slice(), None, || Ok(())).unwrap();
        let save_kind = RetroArchRecoveryKind::CartridgeSave;
        let checkpoint_kind = RetroArchRecoveryKind::Checkpoint;
        let save_scope = recovery_scope("copy", "source", save_kind);
        let checkpoint_scope = recovery_scope("copy", "source", checkpoint_kind);
        let save = retain_at(
            root.path(),
            ["channel", "cache", &save_scope],
            content,
            &fingerprint,
            save_kind,
        )
        .unwrap();
        let checkpoint = retain_at(
            root.path(),
            ["channel", "cache", &checkpoint_scope],
            content,
            &fingerprint,
            checkpoint_kind,
        )
        .unwrap();
        assert!(Path::new(&save).ends_with(
            Path::new(&save_scope).join(format!("retroarch-save-{}.srm", fingerprint.sha256))
        ));
        assert!(
            Path::new(&checkpoint).ends_with(
                Path::new(&checkpoint_scope)
                    .join(format!("retroarch-save-{}.state.auto", fingerprint.sha256))
            )
        );
        assert_eq!(fs::read(save).unwrap(), content);
        assert_eq!(fs::read(checkpoint).unwrap(), content);
    }

    #[test]
    fn lists_and_exports_only_verified_files_for_the_open_scope_and_kind() {
        use RetroArchRecoveryKind::{CartridgeSave, Checkpoint};

        for (kind, other_kind) in [(CartridgeSave, Checkpoint), (Checkpoint, CartridgeSave)] {
            let root = tempfile::tempdir().unwrap();
            let content = b"verified recovery file";
            let fingerprint = fingerprint_reader(content.as_slice(), None, || Ok(())).unwrap();
            let parts = ["channel", "cache", "selected-scope"];
            let retained = retain_at(root.path(), parts, content, &fingerprint, kind).unwrap();
            let retained = Path::new(&retained);
            let display = retained.parent().unwrap();
            let scope = open_scope(root.path(), parts, false).unwrap();
            let list = |kind| {
                reader::read(&directory_path(&scope), display, |name| {
                    recovery_checksum(name, kind)
                })
                .unwrap()
            };
            let listed = list(kind);
            assert_eq!(listed.files.len(), 1);
            assert_eq!(Path::new(&listed.files[0].path), retained);
            assert!(list(other_kind).files.is_empty());
            let output = root.path().join(format!("export{}", recovery_suffix(kind)));
            assert!(
                export_from_scope(&scope, display, &[], other_kind, retained, &output).is_err()
            );
            let copied = export_from_scope(&scope, display, &[], kind, retained, &output).unwrap();
            assert_eq!(copied.sha256, fingerprint.sha256);
            assert_eq!(fs::read(&output).unwrap(), content);
            let other_copy = root
                .path()
                .join("other")
                .join(retained.file_name().unwrap());
            assert!(export_from_scope(&scope, display, &[], kind, &other_copy, &output).is_err());
            assert!(matches!(
                export_from_scope(&scope, display, &[], kind, retained, &output),
                Err(Error::BackupDestinationInUse(_))
            ));
            fs::write(retained, b"changed recovery file!").unwrap();
            let changed = list(kind);
            assert!(changed.files.is_empty());
            assert_eq!(changed.changed, 1);
            let new_output = root
                .path()
                .join(format!("changed{}", recovery_suffix(kind)));
            assert!(export_from_scope(&scope, display, &[], kind, retained, &new_output).is_err());
            assert!(!new_output.exists());
            assert_eq!(fs::read(output).unwrap(), content);
            assert_eq!(fs::read(retained).unwrap(), b"changed recovery file!");
        }
    }

    #[test]
    fn rechecks_the_private_checkpoint_for_replacement_and_aliasing_before_export() {
        use std::cell::Cell;

        for replace in [true, false] {
            let root = tempfile::tempdir().unwrap();
            let content = b"verified checkpoint";
            let fingerprint = fingerprint_reader(content.as_slice(), None, || Ok(())).unwrap();
            let retained = retain_at(
                root.path(),
                ["channel", "cache", "scope"],
                content,
                &fingerprint,
                RetroArchRecoveryKind::Checkpoint,
            )
            .unwrap();
            let source = Path::new(&retained);
            let output = root.path().join("export.state.auto");
            let checked_once = Cell::new(false);
            let exported = export_verified_linux_recovery_file(
                source,
                &[],
                &fingerprint.sha256,
                &output,
                || {
                    if checked_once.replace(true) {
                        if replace {
                            // Same bytes and permissions under a different inode.
                            use std::io::Write as _;
                            let mut new =
                                tempfile::NamedTempFile::new_in(source.parent().unwrap())?;
                            new.write_all(content)?;
                            new.persist(source).map_err(|error| error.error)?;
                        } else {
                            fs::hard_link(source, root.path().join("outside-alias"))?;
                        }
                    }
                    reader::open_file(source)
                },
            );
            assert!(exported.is_err(), "{replace}");
            assert!(!output.exists());
            assert_eq!(fs::read(source).unwrap(), content);
        }
    }

    #[tokio::test]
    async fn explicit_recovery_uses_the_opened_path_after_workspace_replacement() {
        use crate::channel::{RETROARCH_WORKSPACE_NAMESPACE, explicit_workspace_cache};

        let root = tempfile::tempdir().unwrap();
        let selected = root.path().join("selected");
        let other = root.path().join("other");
        fs::create_dir(&selected).unwrap();
        fs::create_dir(&other).unwrap();
        let database = fs::canonicalize(&selected).unwrap().join("library.sqlite3");
        fs::write(&database, b"original workspace").unwrap();
        let (base, key) = explicit_workspace_cache(&database).unwrap();
        let cache = base.join(RETROARCH_WORKSPACE_NAMESPACE).join(key);

        fs::rename(&selected, root.path().join("moved")).unwrap();
        std::os::unix::fs::symlink(&other, &selected).unwrap();
        let content = b"captured checkpoint";
        let fingerprint = fingerprint_reader(content.as_slice(), None, || Ok(())).unwrap();
        let retained = PathBuf::from(
            retain(
                None,
                &database,
                "copy".into(),
                "source".into(),
                content.to_vec(),
                fingerprint,
                RetroArchRecoveryKind::Checkpoint,
            )
            .await
            .unwrap(),
        );
        assert!(
            fs::canonicalize(&retained)
                .unwrap()
                .starts_with(fs::canonicalize(&cache).unwrap())
        );
        assert_eq!(fs::read(&retained).unwrap(), content);
        assert!(fs::read_dir(&other).unwrap().next().is_none());
        fs::write(other.join("library.sqlite3"), b"replacement workspace").unwrap();

        let kind = RetroArchRecoveryKind::Checkpoint;
        let replaced = super::super::read_retroarch_recovery_files(
            LibraryLocation::Explicit(database.clone()),
            "copy".into(),
            "source".into(),
            kind,
        )
        .await
        .unwrap();
        assert!(replaced.files.is_empty());

        fs::remove_file(&selected).unwrap();
        fs::rename(root.path().join("moved"), &selected).unwrap();
        let listed = super::super::read_retroarch_recovery_files(
            LibraryLocation::Explicit(selected.join(".").join("library.sqlite3")),
            "copy".into(),
            "source".into(),
            kind,
        )
        .await
        .unwrap();
        assert_eq!(listed.files.len(), 1);
        assert_eq!(Path::new(&listed.files[0].path), retained);
        let output = root.path().join("export.state.auto");
        let exported = super::super::export_retroarch_recovery_file(
            LibraryLocation::Explicit(database.clone()),
            "copy".into(),
            "source".into(),
            kind,
            retained.clone(),
            output.clone(),
        )
        .await
        .unwrap();
        assert_eq!(exported.sha256, listed.files[0].saved_sha256);
        assert_eq!(fs::read(output).unwrap(), content);
        assert_eq!(fs::read(&retained).unwrap(), content);
        assert_eq!(fs::read(database).unwrap(), b"original workspace");
        fs::remove_dir_all(cache).unwrap();
    }

    #[test]
    fn keeps_a_verified_private_checkpoint_and_preserves_occupied_bytes() {
        let root = tempfile::tempdir().unwrap();
        let content = b"verified checkpoint";
        let fingerprint = fingerprint_reader(content.as_slice(), None, || Ok(())).unwrap();
        let parts = ["channel", "cache", "checkpoint-scope"];
        let kind = RetroArchRecoveryKind::Checkpoint;
        let target = retain_at(root.path(), parts, content, &fingerprint, kind).unwrap();
        let file = Path::new(&target);
        assert_eq!(fs::read(file).unwrap(), content);
        assert_eq!(file.metadata().unwrap().mode() & 0o077, 0);
        assert_eq!(
            retain_at(root.path(), parts, content, &fingerprint, kind).unwrap(),
            target
        );
        fs::write(file, b"occupied").unwrap();
        assert!(retain_at(root.path(), parts, content, &fingerprint, kind).is_err());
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
            retain_at(
                root.path(),
                ["channel", "cache", "scope"],
                content,
                &fingerprint,
                RetroArchRecoveryKind::Checkpoint,
            )
            .is_err()
        );
        assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
    }
}

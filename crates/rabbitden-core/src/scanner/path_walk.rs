// Retain the established Windows path traversal, including UNC shares.
// cap-std 4.0.3 reconstructs paths to enumerate on Windows and loses the UNC prefix.
use super::{
    FileResult, ScanDiagnostics, ScanObservation, ScanProgress, open_no_follow, scan_file,
    stage_file, workspace_files,
};
use crate::{ScanIssue, ScanIssueCode};
use same_file::Handle;
use std::{fs, io, path::Path};
use walkdir::WalkDir;

pub(super) fn collect(
    root: &Path,
    database: &Path,
    progress: &ScanProgress,
    mut stage: impl FnMut(ScanObservation) -> io::Result<()>,
) -> io::Result<ScanDiagnostics> {
    let mut result = ScanDiagnostics::default();
    let excluded = workspace_files(database);
    for entry in WalkDir::new(root)
        .follow_links(false)
        .follow_root_links(false)
    {
        progress.check()?;
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                stage(ScanObservation::Issue(ScanIssue {
                    path: error.path().unwrap_or(root).to_string_lossy().into_owned(),
                    code: ScanIssueCode::EntryUnreadable,
                    message: error.to_string(),
                }))?;
                continue;
            }
        };
        if entry.depth() == 0 && !entry.file_type().is_dir() {
            stage(ScanObservation::Issue(ScanIssue {
                path: root.to_string_lossy().into_owned(),
                code: ScanIssueCode::RootNotDirectory,
                message: "The scan root is no longer a directory".into(),
            }))?;
            break;
        }
        if entry.file_type().is_symlink() {
            result.symlinks_skipped += 1;
            continue;
        }
        if !entry.file_type().is_file() || excluded.iter().any(|p| p == entry.path()) {
            continue;
        }
        let path = entry.path();
        let result = path
            .strip_prefix(root)
            .map_err(|error| {
                (
                    ScanIssueCode::OutsideRoot,
                    io::Error::new(io::ErrorKind::InvalidData, error),
                )
            })
            .and_then(|relative| {
                scan_file(
                    path,
                    relative,
                    progress,
                    || open_observed_file(path),
                    || reopen(path),
                )
            });
        stage_file(path, progress, &mut stage, result)?;
    }
    Ok(result)
}

fn open_observed_file(path: &Path) -> FileResult<Handle> {
    let before =
        fs::symlink_metadata(path).map_err(|error| (ScanIssueCode::FileUnreadable, error))?;
    if !before.is_file() {
        return Err((
            ScanIssueCode::FileChanged,
            io::Error::other("File type changed while scanning"),
        ));
    }
    reopen(path).map_err(|error| (ScanIssueCode::FileUnreadable, error))
}

fn reopen(path: &Path) -> io::Result<Handle> {
    Handle::from_file(open_no_follow(path)?)
}

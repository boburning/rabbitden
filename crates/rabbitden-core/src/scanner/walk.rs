use super::{FileIdentity, ScanProgress};
use cap_fs_ext::DirExt;
use cap_std::fs::Dir;
use spill::Spill;
use std::{
    ffi::{OsStr, OsString},
    io,
    ops::Range,
    path::{Path, PathBuf},
};

mod spill;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows::{ReadNames, read_names};

#[cfg(unix)]
type ReadNames = std::iter::Map<
    cap_std::fs::ReadDir,
    fn(io::Result<cap_std::fs::DirEntry>) -> io::Result<OsString>,
>;

#[cfg(unix)]
fn read_names(directory: &Dir) -> io::Result<ReadNames> {
    Ok(directory
        .entries()?
        .map(|entry| entry.map(|entry| entry.file_name())))
}

// Keep at most ten live directory iterators. Deep traversal spools the unread
// names from an ancestor to scratch storage before opening another.
const OPEN_DIRECTORY_BUDGET: usize = 10;

pub(super) enum Entry<'a> {
    File {
        directory: &'a Dir,
        name: &'a OsStr,
        relative: &'a Path,
    },
    Symlink,
    Unreadable {
        relative: &'a Path,
        error: io::Error,
    },
}

enum Entries {
    Open {
        directory: Dir,
        entries: ReadNames,
    },
    Buffered {
        anchor: BufferedDirectory,
        names: Range<u64>,
    },
}

enum BufferedDirectory {
    ByIdentity(FileIdentity),
    #[cfg(windows)]
    Retained(Dir),
}

impl BufferedDirectory {
    fn remember(directory: &Dir) -> io::Result<Self> {
        let identity = FileIdentity::read(&directory.try_clone()?.into_std_file())?;
        #[cfg(windows)]
        if identity.is_legacy() {
            // Legacy file indexes can be reused after closing a directory.
            // Release the enumeration buffer and keep this directory pinned.
            return Ok(Self::Retained(directory.try_clone()?));
        }
        Ok(Self::ByIdentity(identity))
    }

    fn reopen(&self, root: &Dir, relative: &Path) -> io::Result<Dir> {
        match self {
            #[cfg(windows)]
            Self::Retained(directory) => directory.try_clone(),
            Self::ByIdentity(expected) => {
                let directory = reopen(root, relative)?;
                if *expected != FileIdentity::read(&directory.try_clone()?.into_std_file())? {
                    return Err(io::Error::other("The directory changed during the scan"));
                }
                Ok(directory)
            }
        }
    }
}

struct Frame {
    relative: PathBuf,
    entries: Entries,
}

impl Frame {
    fn open(relative: PathBuf, directory: Dir) -> io::Result<Self> {
        let entries = read_names(&directory)?;
        Ok(Self {
            relative,
            entries: Entries::Open { directory, entries },
        })
    }

    fn next_name(&mut self, spill: &mut Spill<'_>) -> io::Result<Option<io::Result<OsString>>> {
        match &mut self.entries {
            Entries::Open { entries, .. } => Ok(entries.next()),
            Entries::Buffered { names, .. } => spill.next_name(names),
        }
    }

    fn spill(&mut self, spill: &mut Spill<'_>, progress: &ScanProgress) -> io::Result<()> {
        if let Entries::Open { directory, entries } = &mut self.entries {
            let anchor = BufferedDirectory::remember(directory)?;
            let names = spill.append(entries, progress)?;
            self.entries = Entries::Buffered { anchor, names };
        }
        Ok(())
    }
}

pub(super) fn reopen(root: &Dir, relative: &Path) -> io::Result<Dir> {
    let mut directory = root.try_clone()?;
    for part in relative.components() {
        directory = open_child(&directory, part.as_os_str())?;
    }
    Ok(directory)
}

fn open_child(directory: &Dir, name: &OsStr) -> io::Result<Dir> {
    let child = directory.open_dir_nofollow(name)?;
    #[cfg(windows)]
    {
        use cap_std::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        if child.dir_metadata()?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(io::Error::other("Reparse points are not followed"));
        }
    }
    Ok(child)
}

pub(super) fn walk(
    root: &Dir,
    root_path: &Path,
    workspace: &Path,
    progress: &ScanProgress,
    mut visit: impl FnMut(Entry<'_>) -> io::Result<()>,
) -> io::Result<()> {
    let first = match Frame::open(PathBuf::new(), root.try_clone()?) {
        Ok(frame) => frame,
        Err(error) => {
            return visit(Entry::Unreadable {
                relative: Path::new(""),
                error,
            });
        }
    };
    let mut stack = vec![first];
    let mut open_directories = 1;
    let mut spill = Spill::new(workspace);
    while let Some(frame) = stack.last_mut() {
        progress.check()?;
        let Some(name) = frame.next_name(&mut spill)? else {
            open_directories -= usize::from(matches!(frame.entries, Entries::Open { .. }));
            stack.pop();
            continue;
        };
        let name = match name {
            Ok(name) => name,
            Err(error) => {
                visit(Entry::Unreadable {
                    relative: &frame.relative,
                    error,
                })?;
                continue;
            }
        };
        let relative = frame.relative.join(&name);
        if spill.is_scratch_path(root_path, &relative) {
            continue;
        }
        let reopened;
        let directory = match &frame.entries {
            Entries::Open { directory, .. } => directory,
            Entries::Buffered { anchor, .. } => {
                reopened = match anchor.reopen(root, &frame.relative) {
                    Ok(directory) => directory,
                    Err(error) => {
                        visit(Entry::Unreadable {
                            relative: &frame.relative,
                            error,
                        })?;
                        stack.pop();
                        continue;
                    }
                };
                &reopened
            }
        };
        let entry_type = match directory.symlink_metadata(&name) {
            Ok(metadata) => metadata.file_type(),
            Err(error) => {
                visit(Entry::Unreadable {
                    relative: &relative,
                    error,
                })?;
                continue;
            }
        };
        if entry_type.is_symlink() {
            visit(Entry::Symlink)?;
        } else if entry_type.is_file() {
            visit(Entry::File {
                directory,
                name: &name,
                relative: &relative,
            })?;
        } else if entry_type.is_dir() {
            let child_directory = open_child(directory, &name);
            if child_directory.is_ok() && open_directories == OPEN_DIRECTORY_BUDGET {
                let oldest = stack
                    .iter_mut()
                    .find(|frame| matches!(frame.entries, Entries::Open { .. }))
                    .ok_or_else(|| io::Error::other("The scan directory budget is inconsistent"))?;
                oldest.spill(&mut spill, progress)?;
                open_directories -= 1;
            }
            let child = match child_directory.and_then(|dir| Frame::open(relative.clone(), dir)) {
                Ok(child) => child,
                Err(error) => {
                    visit(Entry::Unreadable {
                        relative: &relative,
                        error,
                    })?;
                    continue;
                }
            };
            stack.push(child);
            open_directories += 1;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::BTreeSet, fs};

    #[test]
    fn unavailable_workspace_scratch_is_a_fatal_traversal_error() {
        use super::super::{CollectionFailure, collect};

        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("source");
        let child = (0..OPEN_DIRECTORY_BUDGET).fold(root.clone(), |parent, _| parent.join("next"));
        fs::create_dir_all(child).unwrap();
        let database = temp.path().join("unavailable").join("library.sqlite3");
        let result = collect(&root, &database, None, &ScanProgress::default(), |_| Ok(()));
        assert!(matches!(result, Err(CollectionFailure::Traverse(_))));
    }

    #[test]
    fn deep_walk_keeps_all_siblings_when_the_directory_budget_is_reused() {
        let temp = tempfile::tempdir().unwrap();
        let mut directory = temp.path().to_owned();
        let mut expected = BTreeSet::new();
        for depth in 0..(OPEN_DIRECTORY_BUDGET + 3) {
            let child = directory.join("child");
            fs::create_dir(&child).unwrap();
            let file = directory.join(format!("game-{depth}.bin"));
            fs::write(&file, b"fixture").unwrap();
            expected.insert(file.strip_prefix(temp.path()).unwrap().to_owned());
            directory = child;
        }
        let root = super::super::open_root_directory(temp.path()).unwrap();
        let mut visited = BTreeSet::new();
        walk(
            &root.directory,
            temp.path(),
            temp.path(),
            &ScanProgress::default(),
            |entry| {
                let Entry::File { relative, .. } = entry else {
                    panic!("each generated entry is an ordinary directory or file");
                };
                assert!(visited.insert(relative.to_owned()));
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(visited, expected);
    }

    #[test]
    fn buffered_names_are_not_reused_in_a_replacement_directory() {
        let temp = tempfile::tempdir().unwrap();
        let relative = Path::new("selected");
        let directory = temp.path().join(relative);
        fs::create_dir(&directory).unwrap();
        fs::write(directory.join("fixture.bin"), b"original").unwrap();
        let root = super::super::open_root_directory(temp.path()).unwrap();
        let mut frame =
            Frame::open(relative.into(), reopen(&root.directory, relative).unwrap()).unwrap();
        let mut spill = Spill::new(temp.path());
        frame.spill(&mut spill, &ScanProgress::default()).unwrap();
        let Entries::Buffered { anchor, .. } = frame.entries else {
            panic!("the test frame must be buffered");
        };
        let renamed = fs::rename(&directory, temp.path().join("original"));
        match &anchor {
            BufferedDirectory::ByIdentity(_) => {
                renamed.unwrap();
                fs::create_dir(&directory).unwrap();
                fs::write(directory.join("fixture.bin"), b"replacement").unwrap();
                assert!(anchor.reopen(&root.directory, relative).is_err());
            }
            #[cfg(windows)]
            BufferedDirectory::Retained(_) => {
                assert!(renamed.is_err());
                assert!(anchor.reopen(&root.directory, relative).is_ok());
            }
        }
    }
}

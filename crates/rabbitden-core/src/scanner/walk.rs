use super::ScanProgress;
use cap_fs_ext::DirExt;
use cap_std::fs::{Dir, ReadDir};
use std::{
    ffi::{OsStr, OsString},
    io,
    path::{Path, PathBuf},
};

// Keep the former WalkDir budget for live directory iterators. Deep traversal
// buffers only the remaining names in one ancestor before opening another.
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
    Open { directory: Dir, entries: ReadDir },
    Buffered(std::vec::IntoIter<io::Result<OsString>>),
}

struct Frame {
    relative: PathBuf,
    entries: Entries,
}

impl Frame {
    fn open(relative: PathBuf, directory: Dir) -> io::Result<Self> {
        let entries = directory.entries()?;
        Ok(Self {
            relative,
            entries: Entries::Open { directory, entries },
        })
    }

    fn next_name(&mut self) -> Option<io::Result<OsString>> {
        match &mut self.entries {
            Entries::Open { entries, .. } => entries
                .next()
                .map(|entry| entry.map(|entry| entry.file_name())),
            Entries::Buffered(entries) => entries.next(),
        }
    }

    fn spill(&mut self, progress: &ScanProgress) -> io::Result<()> {
        if let Entries::Open { entries, .. } = &mut self.entries {
            let mut names = Vec::new();
            for entry in entries {
                progress.check()?;
                names.push(entry.map(|entry| entry.file_name()));
            }
            self.entries = Entries::Buffered(names.into_iter());
        }
        Ok(())
    }
}

fn reopen(root: &Dir, relative: &Path) -> io::Result<Dir> {
    let mut directory = root.try_clone()?;
    for part in relative.components() {
        directory = open_child(&directory, part.as_os_str())?;
    }
    Ok(directory)
}

fn open_child(parent: &Dir, name: &OsStr) -> io::Result<Dir> {
    let child = parent.open_dir_nofollow(name)?;
    #[cfg(windows)]
    {
        use cap_std::fs::MetadataExt;
        if child.dir_metadata()?.file_attributes() & 0x0000_0400 != 0 {
            return Err(io::Error::other("Reparse points are not followed"));
        }
    }
    Ok(child)
}

pub(super) fn walk(
    root: &Dir,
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
    while let Some(frame) = stack.last_mut() {
        progress.check()?;
        let Some(name) = frame.next_name() else {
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
        let reopened;
        let directory = match &frame.entries {
            Entries::Open { directory, .. } => directory,
            Entries::Buffered(_) => {
                reopened = match reopen(root, &frame.relative) {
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
            let child = match open_child(directory, &name)
                .and_then(|dir| Frame::open(relative.clone(), dir))
            {
                Ok(child) => child,
                Err(error) => {
                    visit(Entry::Unreadable {
                        relative: &relative,
                        error,
                    })?;
                    continue;
                }
            };
            if open_directories == OPEN_DIRECTORY_BUDGET {
                let oldest = stack
                    .iter_mut()
                    .find(|frame| matches!(frame.entries, Entries::Open { .. }))
                    .ok_or_else(|| io::Error::other("The scan directory budget is inconsistent"))?;
                oldest.spill(progress)?;
                open_directories -= 1;
            }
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
        walk(&root.directory, &ScanProgress::default(), |entry| {
            let Entry::File { relative, .. } = entry else {
                panic!("each generated entry is an ordinary directory or file");
            };
            assert!(visited.insert(relative.to_owned()));
            Ok(())
        })
        .unwrap();
        assert_eq!(visited, expected);
    }
}

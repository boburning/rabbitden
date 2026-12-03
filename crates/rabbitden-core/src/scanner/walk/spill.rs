use super::ScanProgress;
use crate::paths::SCAN_SCRATCH_PREFIX;
use std::{
    ffi::OsString,
    fs::File,
    io::{self, BufWriter, Read, Seek, SeekFrom, Write},
    ops::Range,
    path::{Path, PathBuf},
};

type Name = io::Result<OsString>;

/// One scratch file for the outstanding names of all closed directory iterators.
pub(super) struct Spill<'a> {
    workspace: &'a Path,
    file: Option<SpillFile>,
}

impl<'a> Spill<'a> {
    pub(super) fn new(workspace: &'a Path) -> Self {
        Self {
            workspace,
            file: None,
        }
    }

    pub(super) fn append(
        &mut self,
        entries: impl Iterator<Item = Name>,
        progress: &ScanProgress,
    ) -> io::Result<Range<u64>> {
        if self.file.is_none() {
            self.file = Some(SpillFile::create(self.workspace)?);
        }
        let file = self.file()?;
        let start = file.seek(SeekFrom::End(0))?;
        let mut writer = BufWriter::new(&mut *file);
        for entry in entries {
            progress.check()?;
            let (tag, bytes) = match entry {
                Ok(name) => (b'N', encode(name)),
                Err(error) => (b'E', error.to_string().into_bytes()),
            };
            let length = u32::try_from(bytes.len()).map_err(io::Error::other)?;
            writer.write_all(&[tag])?;
            writer.write_all(&length.to_le_bytes())?;
            writer.write_all(&bytes)?;
        }
        writer.flush()?;
        drop(writer);
        Ok(start..file.stream_position()?)
    }

    pub(super) fn next_name(&mut self, names: &mut Range<u64>) -> io::Result<Option<Name>> {
        if names.start == names.end {
            return Ok(None);
        }
        let file = self.file()?;
        file.seek(SeekFrom::Start(names.start))?;
        let mut tag = [0];
        let mut length = [0; 4];
        file.read_exact(&mut tag)?;
        file.read_exact(&mut length)?;
        let length = u32::from_le_bytes(length);
        let next = names
            .start
            .checked_add(5 + u64::from(length))
            .filter(|next| *next <= names.end)
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "Invalid scan scratch record")
            })?;
        let mut bytes = vec![0; length as usize];
        file.read_exact(&mut bytes)?;
        names.start = next;
        let name = match tag[0] {
            b'N' => Ok(decode(bytes)?),
            b'E' => Err(io::Error::other(
                String::from_utf8(bytes).map_err(io::Error::other)?,
            )),
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Invalid scan scratch tag",
                ));
            }
        };
        Ok(Some(name))
    }

    pub(super) fn is_scratch_path(&self, root: &Path, relative: &Path) -> bool {
        self.file
            .as_ref()
            .and_then(|file| file.visible_path.as_ref())
            .is_some_and(|path| *path == root.join(relative))
    }

    fn file(&mut self) -> io::Result<&mut File> {
        self.file
            .as_mut()
            .map(|file| &mut file.handle)
            .ok_or_else(|| io::Error::other("Scan scratch file is unavailable"))
    }
}

struct SpillFile {
    handle: File,
    visible_path: Option<PathBuf>,
}

impl SpillFile {
    #[cfg(unix)]
    fn create(workspace: &Path) -> io::Result<Self> {
        let (handle, path) = tempfile::Builder::new()
            .prefix(SCAN_SCRATCH_PREFIX)
            .tempfile_in(workspace)?
            .into_parts();
        Ok(Self {
            handle: unlink_scratch(handle, path)?,
            visible_path: None,
        })
    }

    #[cfg(windows)]
    fn create(workspace: &Path) -> io::Result<Self> {
        use std::{fs::OpenOptions, os::windows::fs::OpenOptionsExt};
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_ATTRIBUTE_TEMPORARY, FILE_FLAG_DELETE_ON_CLOSE,
        };

        let mut file = tempfile::Builder::new()
            .prefix(SCAN_SCRATCH_PREFIX)
            .make_in(workspace, |path| {
                OpenOptions::new()
                    .create_new(true)
                    .read(true)
                    .write(true)
                    .share_mode(0)
                    .custom_flags(FILE_ATTRIBUTE_TEMPORARY | FILE_FLAG_DELETE_ON_CLOSE)
                    .open(path)
            })?;
        let visible_path = Some(file.path().to_owned());
        // Windows deletes the file when the handle closes, including on process death.
        file.disable_cleanup(true);
        Ok(Self {
            handle: file.into_file(),
            visible_path,
        })
    }
}

#[cfg(unix)]
fn unlink_scratch(file: File, path: tempfile::TempPath) -> io::Result<File> {
    use std::os::unix::fs::MetadataExt;

    path.close()?;
    if file.metadata()?.nlink() != 0 {
        return Err(io::Error::other("The scan scratch file is still linked"));
    }
    Ok(file)
}

#[cfg(unix)]
fn encode(name: OsString) -> Vec<u8> {
    use std::os::unix::ffi::OsStringExt;
    name.into_vec()
}

#[cfg(unix)]
fn decode(bytes: Vec<u8>) -> io::Result<OsString> {
    use std::os::unix::ffi::OsStringExt;
    Ok(OsString::from_vec(bytes))
}

#[cfg(windows)]
fn encode(name: OsString) -> Vec<u8> {
    use std::os::windows::ffi::OsStrExt;
    name.encode_wide().flat_map(u16::to_le_bytes).collect()
}

#[cfg(windows)]
fn decode(bytes: Vec<u8>) -> io::Result<OsString> {
    use std::os::windows::ffi::OsStringExt;
    let (units, leftover) = bytes.as_chunks::<2>();
    if !leftover.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid scan scratch name",
        ));
    }
    let units: Vec<_> = units
        .iter()
        .map(|bytes| u16::from_le_bytes(*bytes))
        .collect();
    Ok(OsString::from_wide(&units))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn refuses_to_write_names_to_a_still_linked_file() {
        let workspace = tempfile::tempdir().unwrap();
        let scratch = tempfile::NamedTempFile::new_in(workspace.path()).unwrap();
        let alias = workspace.path().join("alias");
        std::fs::hard_link(scratch.path(), &alias).unwrap();
        let (file, path) = scratch.into_parts();
        assert!(unlink_scratch(file, path).is_err());
        assert_eq!(std::fs::metadata(alias).unwrap().len(), 0);
    }

    #[test]
    fn spilled_ranges_keep_names_and_diagnostics_in_order() {
        let workspace = tempfile::tempdir().unwrap();
        let mut store = Spill::new(workspace.path());
        let progress = ScanProgress::default();
        #[cfg(unix)]
        let opaque = {
            use std::os::unix::ffi::OsStringExt;
            OsString::from_vec(vec![b'a', 0xff])
        };
        #[cfg(windows)]
        let opaque = {
            use std::os::windows::ffi::OsStringExt;
            OsString::from_wide(&[0x61, 0xd800])
        };
        let mut first = store
            .append(
                [
                    Ok(opaque.clone()),
                    Err(io::Error::other("directory record failed")),
                ]
                .into_iter(),
                &progress,
            )
            .unwrap();
        let mut second = store
            .append([Ok(OsString::from("another file"))].into_iter(), &progress)
            .unwrap();
        assert_eq!(
            store.next_name(&mut first).unwrap().unwrap().unwrap(),
            opaque
        );
        assert_eq!(
            store.next_name(&mut second).unwrap().unwrap().unwrap(),
            "another file"
        );
        assert_eq!(
            store
                .next_name(&mut first)
                .unwrap()
                .unwrap()
                .unwrap_err()
                .to_string(),
            "directory record failed"
        );
        assert!(store.next_name(&mut first).unwrap().is_none());
        assert!(store.next_name(&mut second).unwrap().is_none());
        drop(store);
        assert_eq!(std::fs::read_dir(workspace.path()).unwrap().count(), 0);
    }
}

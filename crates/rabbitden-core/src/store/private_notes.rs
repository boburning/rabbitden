use crate::{Error, Result, backup::file_error, paths::open_no_follow};
use std::{io::Read, path::Path};

pub(super) const MAX_NOTES_BYTES: usize = 64 * 1024;

pub(super) fn read_notes_file(
    path: &Path,
    too_large: &'static str,
    invalid: impl Fn(&'static str) -> Error,
) -> Result<String> {
    let selected = std::fs::canonicalize(path).map_err(|error| file_error(path, error))?;
    let file = open_no_follow(&selected).map_err(|error| file_error(path, error))?;
    if !file
        .metadata()
        .map_err(|error| file_error(path, error))?
        .is_file()
    {
        return Err(invalid("Choose a regular UTF-8 text file for the notes"));
    }
    let mut notes = Vec::new();
    file.take(MAX_NOTES_BYTES as u64 + 1)
        .read_to_end(&mut notes)
        .map_err(|error| file_error(path, error))?;
    if notes.len() > MAX_NOTES_BYTES {
        return Err(invalid(too_large));
    }
    String::from_utf8(notes).map_err(|_| invalid("Choose a UTF-8 text file for the notes"))
}

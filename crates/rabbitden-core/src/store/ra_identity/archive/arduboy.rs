use super::{ArchiveReadError, ArchiveReadLimits, ArchiveResource, check_limit, read_error, zip};
use crate::store::ra_identity::{RaHashStatus, rejected_cartridge};
use rabbitden_rcheevos::{arduboy_package_member_extension, hash_arduboy_package};
use serde::Deserialize;
use std::{
    collections::HashSet,
    io::{self, Cursor, Read, Write},
};

#[derive(Deserialize)]
struct Manifest {
    binaries: Vec<Program>,
}

#[derive(Deserialize)]
struct Program {
    filename: String,
    flashdata: Option<String>,
    flashsave: Option<String>,
}

pub(in crate::store::ra_identity) fn hash_package(
    bytes: &[u8],
    limits: ArchiveReadLimits,
) -> Result<String, RaHashStatus> {
    let members =
        read_package(bytes, limits).map_err(|reason| RaHashStatus::ArchiveRejected { reason })?;
    let records: Vec<_> = members
        .iter()
        .map(|(name, data)| (name.as_str(), data.as_slice()))
        .collect();
    hash_arduboy_package(&records).map_err(rejected_cartridge)
}

fn read_package(
    bytes: &[u8],
    limits: ArchiveReadLimits,
) -> Result<Vec<(String, Vec<u8>)>, ArchiveReadError> {
    use ArchiveReadError::{
        AmbiguousMembers, Corrupt, NoMatchingMember, UnsafeMember, UnsupportedLayout,
    };

    let mut package = zip::checked_archive(Cursor::new(bytes), bytes.len() as u64, None, limits)?;
    zip::check_arduboy_directory(bytes, &package)?;
    let mut names = HashSet::new();
    let mut files = Vec::new();
    let mut expanded = 0_u64;
    let mut manifest_index = None;
    for index in 0..package.len() {
        let entry = package.by_index_raw(index).map_err(zip::zip_error)?;
        zip::check_arduboy_entry(bytes, &entry)?;
        let name = std::str::from_utf8(entry.name_raw()).map_err(|_| UnsafeMember)?;
        if !names.insert(name.trim_end_matches('/').to_ascii_lowercase()) {
            return Err(AmbiguousMembers);
        }
        let path = if entry.is_dir() {
            name.trim_end_matches('/')
        } else {
            name
        };
        if path.contains(['\\', ':'])
            || path.chars().any(char::is_control)
            || path.split('/').any(|part| matches!(part, "" | "." | ".."))
        {
            return Err(UnsafeMember);
        }
        if entry.is_dir() {
            if !matches!(entry.unix_mode().unwrap_or(0) & 0o170000, 0 | 0o040000)
                || entry.size() != 0
                || entry.encrypted()
            {
                return Err(UnsafeMember);
            }
            continue;
        }
        // The pinned ZIP algorithm also treats the DOS directory bit as a directory.
        if entry.external_attributes() & 0x10 != 0 {
            return Err(UnsafeMember);
        }
        zip::check_regular_member(&entry, name)?;
        expanded = expanded.checked_add(entry.size()).ok_or(Corrupt)?;
        check_limit(
            expanded,
            limits.decoded_bytes,
            ArchiveResource::DecodedBytes,
        )?;
        if name.eq_ignore_ascii_case("info.json") {
            check_limit(
                entry.size(),
                limits.metadata_bytes,
                ArchiveResource::MetadataBytes,
            )?;
            manifest_index = Some(index);
        }
        files.push((name.to_owned(), index));
    }
    let manifest_index = manifest_index.ok_or(UnsupportedLayout)?;
    let mut metadata = Vec::new();
    copy_entry(
        package.by_index(manifest_index).map_err(zip::zip_error)?,
        &mut metadata,
    )?;
    let Manifest { binaries } = serde_json::from_slice(&metadata).map_err(|_| Corrupt)?;
    let [program] = binaries.as_slice() else {
        return Err(UnsupportedLayout);
    };
    let mut payloads = HashSet::new();
    for (name, expected) in [
        (Some(&program.filename), "hex"),
        (program.flashdata.as_ref(), "bin"),
        (program.flashsave.as_ref(), "bin"),
    ] {
        if let Some(name) = name {
            if arduboy_package_member_extension(name.as_bytes()) != Some(expected)
                || !payloads.insert(name.as_str())
            {
                return Err(UnsupportedLayout);
            }
            if !files.iter().any(|(member, _)| member == name) {
                return Err(NoMatchingMember);
            }
        }
    }
    if program.flashsave.is_some() && program.flashdata.is_none() {
        return Err(UnsupportedLayout);
    }

    let mut records = Vec::with_capacity(payloads.len());
    for (name, index) in files {
        if index == manifest_index {
            continue;
        }
        let entry = package.by_index(index).map_err(zip::zip_error)?;
        if payloads.contains(name.as_str()) {
            if entry.size() == 0 {
                return Err(Corrupt);
            }
            let mut data = Vec::new();
            copy_entry(entry, &mut data)?;
            records.push((name, data));
        } else {
            if arduboy_package_member_extension(name.as_bytes()).is_some() {
                return Err(AmbiguousMembers);
            }
            copy_entry(entry, &mut io::sink())?;
        }
    }
    Ok(records)
}

fn copy_entry<R: Read>(
    entry: ::zip::read::ZipFile<'_, R>,
    output: &mut impl Write,
) -> Result<(), ArchiveReadError> {
    let size = entry.size();
    let bound = size.checked_add(1).ok_or(ArchiveReadError::Corrupt)?;
    if io::copy(&mut entry.take(bound), output).map_err(read_error)? != size {
        return Err(ArchiveReadError::Corrupt);
    }
    Ok(())
}

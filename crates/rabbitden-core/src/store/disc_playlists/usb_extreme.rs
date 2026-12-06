use super::{
    DiscMemberVerification, DiscReference, IndexedMember, MAX_MANIFEST_BYTES, ProbeSource,
    indexed_disc_files, open_disc_review_workspace, probe_source, relative_target,
    verify_indexed_disc_files,
};
use crate::{Error, Library, LibraryLocation, Result, scanner::observe_verified_prefix};
use serde::Serialize;
use sqlx::SqlitePool;
use std::{collections::HashMap, path::Path};

const ENTRY_BYTES: usize = 64;
const MAX_PARTS: u8 = 10;

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscUsbExtremeReview {
    pub copy_id: String,
    pub sha256: String,
    pub entries: Vec<DiscUsbExtremeEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selected: Option<DiscUsbExtremeSelection>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscUsbExtremeEntry {
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub number: usize,
    #[serde(flatten)]
    pub status: DiscUsbExtremeEntryStatus,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum DiscUsbExtremeEntryStatus {
    Disc {
        title: String,
        startup: String,
        media: DiscUsbExtremeMedia,
        part_count: u8,
    },
    InvalidRecord,
    UnsupportedTitle,
    UnsupportedPartCount {
        part_count: u8,
    },
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscUsbExtremeMedia {
    Cd,
    Dvd,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscUsbExtremeSelection {
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub entry_number: usize,
    pub parts: Vec<DiscUsbExtremePart>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscUsbExtremePart {
    pub number: u8,
    pub relative_path: String,
    pub reference: DiscReference,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verification: Option<DiscMemberVerification>,
}

impl LibraryLocation {
    /// Read a scanned USBExtreme configuration and optionally verify the numbered files of one entry.
    pub async fn inspect_disc_usb_extreme(
        &self,
        copy_id: &str,
        entry_number: Option<usize>,
        verify_files: bool,
    ) -> Result<DiscUsbExtremeReview> {
        let pool = open_disc_review_workspace(
            self,
            "Open and update the workspace before reviewing the USBExtreme configuration",
        )
        .await?;
        let result = review_usb_extreme(&pool, copy_id, None, entry_number, verify_files).await;
        pool.close().await;
        result
    }
}

impl Library {
    /// Review the exact USBExtreme configuration selected in desktop Library.
    pub async fn inspect_selected_disc_usb_extreme(
        &self,
        copy_id: &str,
        source_sha256: &str,
        entry_number: Option<usize>,
        verify_files: bool,
    ) -> Result<DiscUsbExtremeReview> {
        review_usb_extreme(
            &self.pool,
            copy_id,
            Some(source_sha256),
            entry_number,
            verify_files,
        )
        .await
    }
}

async fn review_usb_extreme(
    pool: &SqlitePool,
    copy_id: &str,
    selected_sha256: Option<&str>,
    entry_number: Option<usize>,
    verify_files: bool,
) -> Result<DiscUsbExtremeReview> {
    if verify_files && entry_number.is_none() {
        return Err(Error::InvalidEmulatorContent(
            "Choose a USBExtreme entry before verifying its files",
        ));
    }
    let source = {
        let mut read = pool.acquire().await?;
        probe_source(&mut read, copy_id).await?
    }
    .filter(|source| {
        source.availability == "present"
            && Path::new(&source.relative_path)
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case("ul.cfg"))
    })
    .ok_or(Error::InvalidEmulatorContent(
        "Choose a present ul.cfg file from the desktop library",
    ))?;
    if selected_sha256.is_some_and(|sha256| sha256 != source.sha256) {
        return Err(changed());
    }
    let size = u64::try_from(source.size_bytes)
        .map_err(|_| Error::InvalidStoredValue("Negative USBExtreme configuration size".into()))?;
    if size > MAX_MANIFEST_BYTES as u64 {
        return Err(Error::InvalidEmulatorContent(
            "Choose a USBExtreme configuration of 64 KiB or less",
        ));
    }
    let inspected_source = source.clone();
    let (entries, configuration) = tokio::task::spawn_blocking(move || {
        let (bytes, configuration) = observe_verified_prefix::<MAX_MANIFEST_BYTES>(
            Path::new(&inspected_source.locator),
            Path::new(&inspected_source.relative_path),
            size,
            &inspected_source.sha256,
            inspected_source.windows_ntfs_identity.as_deref(),
        )?
        .ok_or_else(changed)?;
        Ok::<_, Error>((parse_entries(&bytes)?, configuration))
    })
    .await??;

    let paths = entry_number
        .map(|number| entry_paths(&entries, number, Path::new(&source.relative_path)))
        .transpose()?
        .unwrap_or_default();
    let paths_json = serde_json::to_string(&paths)?;
    let indexed = indexed_disc_files(pool, copy_id, &source, &paths_json, changed()).await?;
    let inspected_source = source.clone();
    let (parts, indexed) = tokio::task::spawn_blocking(move || {
        let parts = review_parts(&inspected_source, paths, &indexed, verify_files)?;
        configuration.recheck().map_err(|_| changed())?;
        Ok::<_, Error>((parts, indexed))
    })
    .await??;
    if indexed_disc_files(pool, copy_id, &source, &paths_json, changed()).await? != indexed {
        return Err(Error::InvalidEmulatorContent(
            "The split ISO inventory changed. Review the USBExtreme configuration again",
        ));
    }
    Ok(DiscUsbExtremeReview {
        copy_id: copy_id.into(),
        sha256: source.sha256,
        entries,
        selected: entry_number.map(|entry_number| DiscUsbExtremeSelection {
            entry_number,
            parts,
        }),
    })
}

fn parse_entries(bytes: &[u8]) -> Result<Vec<DiscUsbExtremeEntry>> {
    let (records, remainder) = bytes.as_chunks::<ENTRY_BYTES>();
    if !remainder.is_empty() {
        return Err(Error::InvalidEmulatorContent(
            "The USBExtreme configuration ends in an incomplete entry",
        ));
    }
    Ok(records
        .iter()
        .enumerate()
        .map(|(index, record)| DiscUsbExtremeEntry {
            number: index + 1,
            status: parse_entry(record),
        })
        .collect())
}

fn parse_entry(record: &[u8; ENTRY_BYTES]) -> DiscUsbExtremeEntryStatus {
    use DiscUsbExtremeEntryStatus::{Disc, InvalidRecord, UnsupportedPartCount, UnsupportedTitle};
    let media = match record[48] {
        0x12 => DiscUsbExtremeMedia::Cd,
        0x14 => DiscUsbExtremeMedia::Dvd,
        _ => return InvalidRecord,
    };
    let part_count = record[47];
    if &record[32..35] != b"ul." || part_count == 0 {
        return InvalidRecord;
    }
    let startup = before_nul(&record[35..47]);
    if startup.len() != 11
        || startup[4] != b'_'
        || startup[8] != b'.'
        || !startup[..4].iter().all(u8::is_ascii_uppercase)
        || !startup[5..8]
            .iter()
            .chain(&startup[9..])
            .all(u8::is_ascii_digit)
    {
        return InvalidRecord;
    }
    if part_count > MAX_PARTS {
        return UnsupportedPartCount { part_count };
    }
    let title = before_nul(&record[..32]);
    if title.is_empty()
        || !title
            .iter()
            .all(|byte| byte.is_ascii_graphic() || *byte == b' ')
    {
        return UnsupportedTitle;
    }
    Disc {
        title: String::from_utf8_lossy(title).into_owned(),
        startup: String::from_utf8_lossy(startup).into_owned(),
        media,
        part_count,
    }
}

fn before_nul(bytes: &[u8]) -> &[u8] {
    &bytes[..bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len())]
}

fn entry_paths(
    entries: &[DiscUsbExtremeEntry],
    number: usize,
    config: &Path,
) -> Result<Vec<String>> {
    let entry = number
        .checked_sub(1)
        .and_then(|index| entries.get(index))
        .ok_or(Error::InvalidEmulatorContent(
            "Choose an entry number listed in ul.cfg",
        ))?;
    let DiscUsbExtremeEntryStatus::Disc {
        title,
        startup,
        part_count,
        ..
    } = &entry.status
    else {
        return Err(Error::InvalidEmulatorContent(
            "The selected USBExtreme entry cannot be reviewed. Check its status in the entry list",
        ));
    };
    let parent = config.parent().ok_or_else(changed)?;
    let checksum = title_checksum(title.as_bytes());
    (0..*part_count)
        .map(|number| {
            relative_target(parent, &format!("ul.{checksum:08X}.{startup}.{number:02}")).ok_or(
                Error::InvalidEmulatorContent("The USBExtreme part path could not be resolved"),
            )
        })
        .collect()
}

// USBExtreme complements the lookup index and includes the title's terminating NUL.
fn title_checksum(title: &[u8]) -> u32 {
    title
        .iter()
        .copied()
        .chain([0])
        .fold(crc_word(255), |crc, byte| {
            crc_word(!(byte ^ ((crc >> 24) as u8))) ^ (crc << 8)
        })
}

fn crc_word(byte: u8) -> u32 {
    let word = u32::from(byte) << 24;
    (0..8).fold(word, |bits, _| {
        (bits << 1)
            ^ if bits & (1 << 31) == 0 {
                0x04c1_1db7
            } else {
                0
            }
    })
}

fn review_parts(
    source: &ProbeSource,
    paths: Vec<String>,
    indexed: &[IndexedMember],
    verify_files: bool,
) -> Result<Vec<DiscUsbExtremePart>> {
    let by_path: HashMap<_, _> = indexed
        .iter()
        .map(|member| (member.relative_path.as_str(), member))
        .collect();
    let verification = if verify_files {
        verify_indexed_disc_files(source, indexed)?
    } else {
        HashMap::new()
    };
    Ok(paths
        .into_iter()
        .zip(0_u8..)
        .map(|(relative_path, number)| DiscUsbExtremePart {
            number,
            reference: by_path
                .get(relative_path.as_str())
                .map_or(DiscReference::Unindexed, |member| member.reference()),
            verification: verification.get(&relative_path).copied(),
            relative_path,
        })
        .collect())
}

fn changed() -> Error {
    Error::InvalidEmulatorContent(
        "The USBExtreme configuration changed. Rescan its folder and review it again",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn record(title: &[u8], part_count: u8) -> [u8; ENTRY_BYTES] {
        let mut bytes = [0; ENTRY_BYTES];
        bytes[..title.len()].copy_from_slice(title);
        bytes[32..46].copy_from_slice(b"ul.SLUS_123.45");
        bytes[47] = part_count;
        bytes[48] = 0x14;
        bytes[53] = 0x08;
        bytes
    }

    #[test]
    fn titles_and_bounds_match_the_reference_writer() {
        assert_eq!(title_checksum(b"First Volume"), 0xd502_54e9);
        assert_eq!(title_checksum(b"Second Volume"), 0x680f_c2a5);
        let full_title = b"12345678901234567890123456789012";
        assert_eq!(title_checksum(full_title), 0x9a86_b8b2);
        let bytes = record(full_title, 10);
        let entries = parse_entries(&bytes).unwrap();
        let parts = entry_paths(&entries, 1, Path::new("ul.cfg")).unwrap();
        assert_eq!(parts.len(), 10);
        assert_eq!(parts[9], "ul.9A86B8B2.SLUS_123.45.09");
        assert!(matches!(
            parse_entry(&record(b"Other", 11)),
            DiscUsbExtremeEntryStatus::UnsupportedPartCount { part_count: 11 }
        ));
        assert!(matches!(
            parse_entry(&record(&[0xfe], 1)),
            DiscUsbExtremeEntryStatus::UnsupportedTitle
        ));
        assert!(parse_entries(&bytes[..63]).is_err());
    }

    #[tokio::test]
    async fn selects_one_record_and_checks_its_ordered_indexed_parts() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        let shelf = games.join("Volumes");
        fs::create_dir_all(&shelf).unwrap();
        let manifest = shelf.join("UL.CFG");
        let first = record(b"First Volume", 2);
        let second = record(b"Second Volume", 1);
        let mut damaged = second;
        damaged[35] = b'/';
        let contents = [first, damaged, second].concat();
        fs::write(&manifest, &contents).unwrap();
        let zero = shelf.join("ul.D50254E9.SLUS_123.45.00");
        let one = shelf.join("ul.D50254E9.SLUS_123.45.01");
        fs::write(&zero, b"first").unwrap();
        fs::write(games.join(one.file_name().unwrap()), b"decoy").unwrap();
        fs::write(shelf.join("ul.680FC2A5.SLUS_123.45.00"), b"second volume").unwrap();
        let database = temp.path().join("library.sqlite3");
        let location = LibraryLocation::Explicit(database.clone());
        let library = Library::open(database).await.unwrap();
        library.scan(&games).await.unwrap();
        let snapshot = library.snapshot().await.unwrap();
        let config = snapshot
            .entries
            .iter()
            .find(|entry| entry.file_name == "UL.CFG")
            .unwrap();
        let id = &config.id;
        let list = location
            .inspect_disc_usb_extreme(id, None, false)
            .await
            .unwrap();
        assert_eq!(list.entries.len(), 3);
        assert!(matches!(
            list.entries[1].status,
            DiscUsbExtremeEntryStatus::InvalidRecord
        ));
        assert!(list.selected.is_none());
        assert!(
            location
                .inspect_disc_usb_extreme(id, Some(2), false)
                .await
                .is_err()
        );
        let initial = location
            .inspect_disc_usb_extreme(id, Some(1), true)
            .await
            .unwrap()
            .selected
            .unwrap();
        assert_eq!(initial.parts.len(), 2);
        assert_eq!(initial.parts[0].number, 0);
        assert!(matches!(
            initial.parts[0].verification,
            Some(DiscMemberVerification::Verified)
        ));
        assert!(matches!(
            initial.parts[1].reference,
            DiscReference::Unindexed
        ));
        let later = location
            .inspect_disc_usb_extreme(id, Some(3), true)
            .await
            .unwrap()
            .selected
            .unwrap();
        assert_eq!(later.parts.len(), 1);
        assert!(
            later.parts[0]
                .relative_path
                .ends_with("ul.680FC2A5.SLUS_123.45.00")
        );
        assert!(matches!(
            later.parts[0].verification,
            Some(DiscMemberVerification::Verified)
        ));

        fs::write(&one, b"next").unwrap();
        library.scan(&games).await.unwrap();
        fs::write(&zero, b"other").unwrap();
        let checked = location
            .inspect_disc_usb_extreme(id, Some(1), true)
            .await
            .unwrap()
            .selected
            .unwrap();
        assert!(matches!(
            checked.parts[0].verification,
            Some(DiscMemberVerification::Changed)
        ));
        assert!(matches!(
            checked.parts[1].verification,
            Some(DiscMemberVerification::Verified)
        ));
        fs::write(&manifest, [second, damaged, first].concat()).unwrap();
        assert!(matches!(
            location.inspect_disc_usb_extreme(id, Some(1), true).await,
            Err(Error::InvalidEmulatorContent(message)) if message.contains("Rescan")
        ));
        library.scan(&games).await.unwrap();
        assert!(matches!(
            library
                .inspect_selected_disc_usb_extreme(id, &config.sha256, Some(1), true)
                .await,
            Err(Error::InvalidEmulatorContent(message)) if message.contains("Rescan")
        ));
        let current = location
            .inspect_disc_usb_extreme(id, None, false)
            .await
            .unwrap();
        let kept = library
            .inspect_selected_disc_usb_extreme(id, &current.sha256, Some(1), true)
            .await
            .unwrap()
            .selected
            .unwrap();
        assert_eq!(kept.parts.len(), 1);
        assert!(
            kept.parts[0]
                .relative_path
                .ends_with("ul.680FC2A5.SLUS_123.45.00")
        );
    }
}

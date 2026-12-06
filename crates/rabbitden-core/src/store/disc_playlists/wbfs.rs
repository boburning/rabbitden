use super::{
    DiscMemberVerification, DiscReference, IndexedMember, has_extension, indexed_disc_files,
    probe_source,
};
use crate::{
    Error, LibraryLocation, Result,
    scanner::{observe_verified_copy, observe_verified_prefix},
    schema::{inspect_workspace, open_read_only},
};
use serde::Serialize;
use sqlx::SqlitePool;
use std::{collections::HashMap, path::Path};

const HEADER_BYTES: usize = 12;
const MAX_CONTINUATIONS: usize = 9;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscWbfsReview {
    pub copy_id: String,
    pub sha256: String,
    pub relative_path: String,
    pub first_file_bytes: u64,
    pub declared_bytes: u64,
    pub contiguous_bytes: u64,
    pub extent: DiscWbfsExtent,
    pub continuations: Vec<DiscWbfsPart>,
    pub continuation_verification_requested: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscWbfsExtent {
    ShorterThanDeclared,
    MatchesDeclaredLength,
    LongerThanDeclared,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscWbfsPart {
    pub number: usize,
    pub relative_path: String,
    pub reference: DiscReference,
    pub size_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verification: Option<DiscMemberVerification>,
}

impl LibraryLocation {
    /// Review WBFS continuation files in an existing workspace without opening it for updates.
    pub async fn inspect_disc_wbfs(
        &self,
        copy_id: &str,
        verify_files: bool,
    ) -> Result<DiscWbfsReview> {
        let path = match self {
            Self::Channel(channel) => channel.checked_database_path()?,
            Self::Explicit(path) => std::fs::canonicalize(path).map_err(|source| Error::Io {
                path: path.clone(),
                source,
            })?,
        };
        let pool = open_read_only(&path).await?;
        let result = async {
            let mut read = pool.begin().await?;
            if !inspect_workspace(&mut read, &path).await? {
                return Err(Error::InvalidWorkspaceSchema(
                    "Open and update the workspace before reviewing the WBFS image",
                ));
            }
            read.commit().await?;
            review_wbfs(&pool, copy_id, verify_files).await
        }
        .await;
        pool.close().await;
        result
    }
}

async fn review_wbfs(
    pool: &SqlitePool,
    copy_id: &str,
    verify_files: bool,
) -> Result<DiscWbfsReview> {
    let source = {
        let mut read = pool.acquire().await?;
        probe_source(&mut read, copy_id).await?
    }
    .filter(|source| {
        source.availability == "present" && has_extension(Path::new(&source.relative_path), "wbfs")
    })
    .ok_or(Error::InvalidEmulatorContent(
        "Choose a present WBFS first file from the desktop library",
    ))?;
    let prefix = source
        .relative_path
        .strip_suffix(['s', 'S'])
        .ok_or(Error::InvalidEmulatorContent("Choose a WBFS first file"))?;
    let paths: [String; MAX_CONTINUATIONS] =
        std::array::from_fn(|index| format!("{prefix}{}", index + 1));
    let paths_json = serde_json::to_string(&paths)?;
    let indexed = indexed_disc_files(pool, copy_id, &source, &paths_json, changed()).await?;
    let inspected_source = source.clone();
    let review_id = copy_id.to_owned();
    let (review, indexed) = tokio::task::spawn_blocking(move || {
        let root = Path::new(&inspected_source.locator);
        let first_file_bytes = checked_size(inspected_source.size_bytes)?;
        let (header, first_file) = observe_verified_prefix::<HEADER_BYTES>(
            root,
            Path::new(&inspected_source.relative_path),
            first_file_bytes,
            &inspected_source.sha256,
        )?
        .ok_or_else(changed)?;
        let declared_bytes = declared_bytes(&header)?;
        let continuations = review_continuations(root, paths, &indexed, verify_files)?;
        first_file.recheck().map_err(|_| changed())?;
        let (contiguous_bytes, extent, continuations) = measure_extent(
            first_file_bytes,
            declared_bytes,
            continuations,
            verify_files,
        )?;
        let review = DiscWbfsReview {
            copy_id: review_id,
            sha256: inspected_source.sha256,
            relative_path: inspected_source.relative_path,
            first_file_bytes,
            declared_bytes,
            contiguous_bytes,
            extent,
            continuations,
            continuation_verification_requested: verify_files,
        };
        Ok::<_, Error>((review, indexed))
    })
    .await??;
    if indexed_disc_files(pool, copy_id, &source, &paths_json, changed()).await? != indexed {
        return Err(Error::InvalidEmulatorContent(
            "The WBFS inventory changed. Review the image again",
        ));
    }
    Ok(review)
}

fn review_continuations(
    root: &Path,
    paths: [String; MAX_CONTINUATIONS],
    indexed: &[IndexedMember],
    verify_files: bool,
) -> Result<Vec<DiscWbfsPart>> {
    let by_path: HashMap<_, _> = indexed
        .iter()
        .map(|member| (member.relative_path.as_str(), member))
        .collect();
    let mut observations = Vec::new();
    let mut parts = Vec::with_capacity(paths.len());
    for (index, relative_path) in paths.into_iter().enumerate() {
        let entry = by_path.get(relative_path.as_str()).copied();
        let size_bytes = entry
            .map(|member| checked_size(member.size_bytes))
            .transpose()?;
        let verification =
            if let (true, Some(member), Some(size)) = (verify_files, entry, size_bytes) {
                let status = match observe_verified_copy(
                    root,
                    Path::new(&relative_path),
                    size,
                    &member.sha256,
                ) {
                    Ok(Some(observation)) => {
                        observations.push((index, observation));
                        DiscMemberVerification::Verified
                    }
                    Ok(None) => DiscMemberVerification::Changed,
                    Err(_) => DiscMemberVerification::Unavailable,
                };
                Some(status)
            } else {
                None
            };
        parts.push(DiscWbfsPart {
            number: index + 1,
            reference: entry.map_or(DiscReference::Unindexed, IndexedMember::reference),
            relative_path,
            size_bytes,
            verification,
        });
    }
    for (index, observation) in observations {
        if observation.recheck().is_err() {
            parts[index].verification = Some(DiscMemberVerification::Unavailable);
        }
    }
    Ok(parts)
}

fn measure_extent(
    first_file_bytes: u64,
    declared_bytes: u64,
    mut parts: Vec<DiscWbfsPart>,
    verify_files: bool,
) -> Result<(u64, DiscWbfsExtent, Vec<DiscWbfsPart>)> {
    let mut contiguous_bytes = first_file_bytes;
    let mut contiguous_parts = 0;
    for part in &parts {
        let usable = if verify_files {
            matches!(part.verification, Some(DiscMemberVerification::Verified))
        } else {
            matches!(part.reference, DiscReference::RecordedPresent { .. })
        };
        let Some(size) = part.size_bytes.filter(|_| usable) else {
            break;
        };
        contiguous_bytes = contiguous_bytes.checked_add(size).ok_or_else(|| {
            Error::InvalidStoredValue("WBFS part sizes exceed the supported range".into())
        })?;
        contiguous_parts += 1;
    }
    let extent = match contiguous_bytes.cmp(&declared_bytes) {
        std::cmp::Ordering::Less => DiscWbfsExtent::ShorterThanDeclared,
        std::cmp::Ordering::Equal => DiscWbfsExtent::MatchesDeclaredLength,
        std::cmp::Ordering::Greater => DiscWbfsExtent::LongerThanDeclared,
    };
    let last_indexed = parts
        .iter()
        .rposition(|part| part.size_bytes.is_some())
        .map_or(0, |index| index + 1);
    let visible = if matches!(extent, DiscWbfsExtent::ShorterThanDeclared) {
        last_indexed.max(contiguous_parts + 1)
    } else {
        last_indexed
    };
    parts.truncate(visible);
    Ok((contiguous_bytes, extent, parts))
}

fn checked_size(size: i64) -> Result<u64> {
    u64::try_from(size).map_err(|_| Error::InvalidStoredValue("Negative WBFS file size".into()))
}

fn declared_bytes(header: &[u8]) -> Result<u64> {
    let invalid = || Error::InvalidEmulatorContent("The WBFS header has an invalid size");
    if !header.starts_with(b"WBFS") {
        return Err(Error::InvalidEmulatorContent(
            "The first file has no WBFS header",
        ));
    }
    let header = header.first_chunk::<HEADER_BYTES>().ok_or_else(invalid)?;
    let sectors = u64::from(u32::from_be_bytes([
        header[4], header[5], header[6], header[7],
    ]));
    if sectors == 0 || !(15..64).contains(&header[9]) {
        return Err(invalid());
    }
    let sector_size = 1_u64
        .checked_shl(u32::from(header[8]))
        .ok_or_else(invalid)?;
    sectors.checked_mul(sector_size).ok_or_else(invalid)
}

fn changed() -> Error {
    Error::InvalidEmulatorContent(
        "The WBFS first file changed. Rescan its folder and review it again",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Library;
    use std::fs;

    const PART_SIZE: usize = 32 * 1024;

    fn first_part(sectors: u32) -> Vec<u8> {
        let mut bytes = vec![0; PART_SIZE];
        bytes[..4].copy_from_slice(b"WBFS");
        bytes[4..8].copy_from_slice(&sectors.to_be_bytes());
        bytes[8..10].copy_from_slice(&[9, 15]);
        bytes
    }

    #[test]
    fn declared_extent_rejects_truncated_or_invalid_headers() {
        let mut image = first_part(256);
        assert_eq!(declared_bytes(&image[..HEADER_BYTES]).unwrap(), 131_072);
        assert!(declared_bytes(&image[..HEADER_BYTES - 1]).is_err());
        image[8] = 8;
        assert_eq!(declared_bytes(&image).unwrap(), 65_536);
        image[8] = 63;
        assert!(declared_bytes(&image).is_err());
        image[8] = 255;
        assert!(declared_bytes(&image).is_err());
        let mut image = first_part(0);
        assert!(declared_bytes(&image).is_err());
        image[..4].copy_from_slice(b"FSBW");
        assert!(declared_bytes(&image).is_err());
    }

    #[tokio::test]
    async fn gaps_and_changed_parts_do_not_count_toward_the_declared_length() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        fs::create_dir_all(games.join("Other")).unwrap();
        let first = games.join("Étoile  Disc.WbFs");
        let one = games.join("Étoile  Disc.WbF1");
        let two = games.join("Étoile  Disc.WbF2");
        let image = first_part(192);
        let bytes = vec![5; PART_SIZE];
        fs::write(&first, &image).unwrap();
        fs::write(&two, &bytes).unwrap();
        fs::write(games.join("Other").join(one.file_name().unwrap()), &bytes).unwrap();
        let database = temp.path().join("workspace.sqlite3");
        let location = LibraryLocation::Explicit(database.clone());
        assert!(location.inspect_disc_wbfs("missing", false).await.is_err());
        assert!(!database.exists());
        let library = Library::open(database).await.unwrap();
        library.scan(&games).await.unwrap();
        let snapshot = library.snapshot().await.unwrap();
        let copy = snapshot
            .entries
            .iter()
            .find(|entry| {
                first
                    .file_name()
                    .is_some_and(|name| name == entry.file_name.as_str())
            })
            .unwrap();
        let id = &copy.id;

        let gap = location.inspect_disc_wbfs(id, true).await.unwrap();
        assert!(matches!(gap.extent, DiscWbfsExtent::ShorterThanDeclared));
        assert_eq!(gap.contiguous_bytes, PART_SIZE as u64);
        assert_eq!(gap.continuations.len(), 2);
        assert!(matches!(
            gap.continuations[0].reference,
            DiscReference::Unindexed
        ));
        assert!(matches!(
            gap.continuations[1].verification,
            Some(DiscMemberVerification::Verified)
        ));

        fs::write(&one, &bytes).unwrap();
        assert!(matches!(
            location.inspect_disc_wbfs(id, true).await.unwrap().extent,
            DiscWbfsExtent::ShorterThanDeclared
        ));
        library.scan(&games).await.unwrap();
        let full = location.inspect_disc_wbfs(id, true).await.unwrap();
        assert!(matches!(full.extent, DiscWbfsExtent::MatchesDeclaredLength));
        assert_eq!(full.contiguous_bytes, PART_SIZE as u64 * 3);
        assert_eq!(full.continuations[0].relative_path, "Étoile  Disc.WbF1");
        let mut edited = bytes.clone();
        edited[0] ^= 1;
        fs::write(&one, &edited).unwrap();
        let stale = location.inspect_disc_wbfs(id, false).await.unwrap();
        assert!(matches!(
            stale.extent,
            DiscWbfsExtent::MatchesDeclaredLength
        ));
        assert!(stale.continuations[0].verification.is_none());
        let edited_review = location.inspect_disc_wbfs(id, true).await.unwrap();
        assert!(matches!(
            edited_review.extent,
            DiscWbfsExtent::ShorterThanDeclared
        ));
        assert!(matches!(
            edited_review.continuations[0].verification,
            Some(DiscMemberVerification::Changed)
        ));

        fs::remove_file(&one).unwrap();
        library.scan(&games).await.unwrap();
        let recorded_missing = location.inspect_disc_wbfs(id, true).await.unwrap();
        assert!(matches!(
            recorded_missing.continuations[0].reference,
            DiscReference::RecordedMissing { .. }
        ));
        assert!(matches!(
            recorded_missing.continuations[0].verification,
            Some(DiscMemberVerification::Unavailable)
        ));
        fs::write(&first, first_part(64)).unwrap();
        assert!(matches!(
            location.inspect_disc_wbfs(id, false).await,
            Err(Error::InvalidEmulatorContent(message)) if message.starts_with("The WBFS first file changed")
        ));
        library.scan(&games).await.unwrap();
        let first_only = location.inspect_disc_wbfs(id, false).await.unwrap();
        assert!(matches!(
            first_only.extent,
            DiscWbfsExtent::MatchesDeclaredLength
        ));
        assert_eq!(first_only.continuations.len(), 2);
        fs::write(&one, bytes).unwrap();
        library.scan(&games).await.unwrap();
        assert!(matches!(
            location.inspect_disc_wbfs(id, true).await.unwrap().extent,
            DiscWbfsExtent::LongerThanDeclared
        ));
    }
}

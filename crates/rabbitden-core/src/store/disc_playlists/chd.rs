use super::{has_extension, probe_source};
use crate::store::ra_identity::ProbeSource;
use crate::{Availability, Error, Library, Result, inventory, scanner::read_verified_prefix};
use serde::Serialize;
use sqlx::SqliteConnection;
use std::path::Path;

pub(super) const HEADER_BYTES: usize = 124;
const COMPRESSED_MAP_HEADER_BYTES: u64 = 16;
const UNCOMPRESSED_MAP_ENTRY_BYTES: u64 = 4;
const METADATA_HEADER_BYTES: u64 = 16;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscChdReview {
    pub copy_id: String,
    pub sha256: String,
    pub stored_bytes: u64,
    pub header: DiscChdHeader,
}

impl DiscChdReview {
    pub(super) fn from_verified_bytes(
        copy_id: String,
        sha256: String,
        stored_bytes: u64,
        bytes: &[u8],
    ) -> Result<Self> {
        Ok(Self {
            copy_id,
            sha256,
            stored_bytes,
            header: inspect_header(bytes, stored_bytes)?,
        })
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscChdHeader {
    pub version: u32,
    pub logical_bytes: u64,
    pub hunk_bytes: u32,
    pub unit_bytes: u32,
    pub compression: Vec<String>,
    pub sha1: Option<String>,
    pub data_sha1: Option<String>,
    pub parent_sha1: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscChdParentReview {
    pub child: DiscChdReview,
    pub candidate: DiscChdReview,
    pub parent_match: DiscChdParentMatch,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscChdParentMatch {
    MatchesDeclaredSha1,
    DifferentDeclaredSha1,
    CandidateSha1Unrecorded,
    NoParentRequired,
}

struct VerifiedChd {
    source: ProbeSource,
    size: u64,
    prefix: Vec<u8>,
}

impl VerifiedChd {
    fn read(source: ProbeSource) -> Result<Self> {
        let size = u64::try_from(source.size_bytes)
            .map_err(|_| Error::InvalidStoredValue("Negative CHD file size".into()))?;
        let prefix = read_verified_prefix::<HEADER_BYTES>(
            Path::new(&source.locator),
            Path::new(&source.relative_path),
            size,
            &source.sha256,
            source.windows_ntfs_identity.as_deref(),
        )?
        .ok_or_else(changed)?;
        Ok(Self {
            source,
            size,
            prefix,
        })
    }

    fn review(self, copy_id: &str) -> Result<DiscChdReview> {
        DiscChdReview::from_verified_bytes(
            copy_id.to_owned(),
            self.source.sha256,
            self.size,
            &self.prefix,
        )
    }
}

impl Library {
    /// Read declared CHD v5 facts from the exact file recorded by the desktop scanner.
    pub async fn inspect_disc_chd(&self, copy_id: &str) -> Result<DiscChdReview> {
        self.review_disc_chd(copy_id, None).await
    }

    /// Read the CHD header only if the chosen scan fingerprint is still current.
    pub async fn inspect_selected_disc_chd(
        &self,
        copy_id: &str,
        source_sha256: &str,
    ) -> Result<DiscChdReview> {
        self.review_disc_chd(copy_id, Some(source_sha256)).await
    }

    async fn review_disc_chd(
        &self,
        copy_id: &str,
        source_sha256: Option<&str>,
    ) -> Result<DiscChdReview> {
        let mut read = self.pool.acquire().await?;
        let source = chd_source(&mut read, copy_id).await?;
        if source_sha256.is_some_and(|sha256| sha256 != source.sha256) {
            return Err(changed());
        }
        drop(read);
        let verified = tokio::task::spawn_blocking(move || VerifiedChd::read(source)).await??;
        let mut read = self.pool.acquire().await?;
        require_current_chd_source(&mut read, copy_id, &verified.source).await?;
        verified.review(copy_id)
    }

    /// Compare a CHD child's declared parent SHA-1 with an explicitly selected CHD header.
    pub async fn compare_disc_chd_parent(
        &self,
        child_id: &str,
        candidate_id: &str,
    ) -> Result<DiscChdParentReview> {
        if child_id == candidate_id {
            return Err(invalid("Choose a different copy as the parent candidate"));
        }
        let mut read = self.pool.begin().await?;
        let child = chd_source(&mut read, child_id).await?;
        let candidate = chd_source(&mut read, candidate_id).await?;
        read.commit().await?;
        self.compare_chd_sources((child_id, child), (candidate_id, candidate))
            .await
    }

    /// Compare the selected child with a CHD chosen from the same registered folder.
    pub async fn compare_selected_disc_chd_parent(
        &self,
        child_id: &str,
        child_sha256: &str,
        candidate_path: &Path,
    ) -> Result<DiscChdParentReview> {
        let candidate_unavailable = || invalid("Choose a scanned CHD from the same Library folder");
        let directory = candidate_path
            .parent()
            .filter(|parent| parent.is_absolute())
            .ok_or_else(candidate_unavailable)?
            .to_owned();
        let name = candidate_path
            .file_name()
            .ok_or_else(candidate_unavailable)?;
        // Match the scanner's canonical directory representation, including Windows verbatim
        // prefixes. Leave the file itself to the existing no-follow fingerprint reader.
        let directory = tokio::task::spawn_blocking(move || std::fs::canonicalize(directory))
            .await?
            .map_err(|source| Error::Io {
                path: candidate_path.into(),
                source,
            })?;
        let candidate_path = directory.join(name);
        let mut read = self.pool.begin().await?;
        let child = chd_source(&mut read, child_id).await?;
        if child.sha256 != child_sha256 {
            return Err(changed());
        }
        let relative = candidate_path
            .strip_prefix(Path::new(&child.locator))
            .ok()
            .and_then(Path::to_str)
            .ok_or_else(candidate_unavailable)?;
        let candidate_entry = inventory::entry_at_path(&mut read, &child.root_id, relative)
            .await?
            .filter(|entry| entry.availability == Availability::Present)
            .ok_or_else(candidate_unavailable)?;
        if candidate_entry.id == child_id {
            return Err(invalid("Choose a different copy as the parent candidate"));
        }
        let candidate = chd_source(&mut read, &candidate_entry.id).await?;
        read.commit().await?;
        self.compare_chd_sources((child_id, child), (&candidate_entry.id, candidate))
            .await
    }

    async fn compare_chd_sources(
        &self,
        (child_id, child): (&str, ProbeSource),
        (candidate_id, candidate): (&str, ProbeSource),
    ) -> Result<DiscChdParentReview> {
        let (child, candidate) = tokio::task::spawn_blocking(move || {
            Ok::<_, Error>((VerifiedChd::read(child)?, VerifiedChd::read(candidate)?))
        })
        .await??;

        let mut read = self.pool.begin().await?;
        require_current_chd_source(&mut read, child_id, &child.source).await?;
        require_current_chd_source(&mut read, candidate_id, &candidate.source).await?;
        read.commit().await?;

        let child = child.review(child_id)?;
        let candidate = candidate.review(candidate_id)?;
        let parent_match = match (&child.header.parent_sha1, &candidate.header.sha1) {
            (None, _) => DiscChdParentMatch::NoParentRequired,
            (Some(_), None) => DiscChdParentMatch::CandidateSha1Unrecorded,
            (Some(required), Some(declared)) if required == declared => {
                DiscChdParentMatch::MatchesDeclaredSha1
            }
            (Some(_), Some(_)) => DiscChdParentMatch::DifferentDeclaredSha1,
        };
        Ok(DiscChdParentReview {
            child,
            candidate,
            parent_match,
        })
    }
}

async fn chd_source(connection: &mut SqliteConnection, copy_id: &str) -> Result<ProbeSource> {
    probe_source(connection, copy_id)
        .await?
        .filter(|source| {
            source.availability == "present"
                && has_extension(Path::new(&source.relative_path), "chd")
        })
        .ok_or_else(|| invalid("Choose a present CHD file from the desktop library"))
}

async fn require_current_chd_source(
    connection: &mut SqliteConnection,
    copy_id: &str,
    source: &ProbeSource,
) -> Result<()> {
    if probe_source(connection, copy_id).await?.as_ref() != Some(source) {
        return Err(changed());
    }
    Ok(())
}

fn inspect_header(bytes: &[u8], stored_bytes: u64) -> Result<DiscChdHeader> {
    if !bytes.starts_with(b"MComprHD") {
        return Err(invalid("The file does not have a CHD header"));
    }
    let version = read_u32(bytes, 12)?;
    if version != 5 {
        return Err(invalid("CHD header review requires version 5"));
    }
    let header: &[u8; HEADER_BYTES] = bytes
        .try_into()
        .map_err(|_| invalid("The CHD v5 header is incomplete"))?;
    if read_u32(header, 8)? != HEADER_BYTES as u32 {
        return Err(invalid("The CHD v5 header has an invalid length"));
    }
    let logical_bytes = read_u64(header, 32)?;
    let map_offset = read_u64(header, 40)?;
    let meta_offset = read_u64(header, 48)?;
    let hunk_bytes = read_u32(header, 56)?;
    let unit_bytes = read_u32(header, 60)?;
    if logical_bytes == 0
        || hunk_bytes == 0
        || unit_bytes == 0
        || !hunk_bytes.is_multiple_of(unit_bytes)
    {
        return Err(invalid("The CHD header has invalid hunk or unit sizes"));
    }
    let (codec_slots, _) = header[16..32].as_chunks::<4>();
    let used = codec_slots.iter().take_while(|&tag| tag != &[0; 4]).count();
    if codec_slots[used..].iter().any(|tag| tag != &[0; 4]) {
        return Err(invalid("The CHD header has noncontiguous compression tags"));
    }
    let map_bytes = if used == 0 {
        logical_bytes
            .div_ceil(u64::from(hunk_bytes))
            .checked_mul(UNCOMPRESSED_MAP_ENTRY_BYTES)
            .ok_or_else(|| invalid("The CHD hunk table exceeds the stored file"))?
    } else {
        COMPRESSED_MAP_HEADER_BYTES
    };
    if !inside_file(map_offset, map_bytes, stored_bytes) {
        return Err(invalid("The CHD hunk map is outside the stored file"));
    }
    if meta_offset != 0 && !inside_file(meta_offset, METADATA_HEADER_BYTES, stored_bytes) {
        return Err(invalid(
            "The CHD metadata header is outside the stored file",
        ));
    }
    let compression = codec_slots[..used]
        .iter()
        .map(|tag| {
            if tag.iter().all(u8::is_ascii_graphic) {
                String::from_utf8_lossy(tag).into_owned()
            } else {
                format!("0x{}", hex::encode(tag))
            }
        })
        .collect();
    Ok(DiscChdHeader {
        version,
        logical_bytes,
        hunk_bytes,
        unit_bytes,
        compression,
        data_sha1: optional_sha1(&header[64..84]),
        sha1: optional_sha1(&header[84..104]),
        parent_sha1: optional_sha1(&header[104..124]),
    })
}

fn inside_file(offset: u64, length: u64, stored_bytes: u64) -> bool {
    offset >= HEADER_BYTES as u64
        && offset
            .checked_add(length)
            .is_some_and(|end| end <= stored_bytes)
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32> {
    read_be(bytes, offset).map(u32::from_be_bytes)
}

fn read_u64(bytes: &[u8], offset: usize) -> Result<u64> {
    read_be(bytes, offset).map(u64::from_be_bytes)
}

fn read_be<const N: usize>(bytes: &[u8], offset: usize) -> Result<[u8; N]> {
    bytes
        .get(offset..offset + N)
        .and_then(|field| field.try_into().ok())
        .ok_or_else(|| invalid("The CHD header is incomplete"))
}

fn optional_sha1(bytes: &[u8]) -> Option<String> {
    bytes
        .iter()
        .any(|&byte| byte != 0)
        .then(|| hex::encode(bytes))
}

fn changed() -> Error {
    invalid("The CHD changed. Rescan its folder and review the file again")
}

fn invalid(message: &'static str) -> Error {
    Error::InvalidEmulatorContent(message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[tokio::test]
    async fn selected_parent_comparison_checks_both_scanned_files_in_the_registered_folder() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        let outside = temp.path().join("outside");
        fs::create_dir(&games).unwrap();
        fs::create_dir(&outside).unwrap();
        let mut base = [0; HEADER_BYTES + 16];
        base[..8].copy_from_slice(b"MComprHD");
        base[8..12].copy_from_slice(&(HEADER_BYTES as u32).to_be_bytes());
        base[12..16].copy_from_slice(&5_u32.to_be_bytes());
        base[32..40].copy_from_slice(&37632_u64.to_be_bytes());
        base[40..48].copy_from_slice(&(HEADER_BYTES as u64).to_be_bytes());
        base[56..60].copy_from_slice(&18816_u32.to_be_bytes());
        base[60..64].copy_from_slice(&2352_u32.to_be_bytes());
        let mut child = base;
        child[104..124].fill(0x4a);
        let mut parent = base;
        parent[84..104].fill(0x4a);
        let mut different = base;
        different[84..104].fill(0x3b);
        for (name, bytes) in [
            ("child.CHD", child),
            ("parent.CHD", parent),
            ("different.CHD", different),
            ("unrecorded.CHD", base),
        ] {
            fs::write(games.join(name), bytes).unwrap();
        }
        let other_folder = outside.join("parent.CHD");
        fs::write(&other_folder, parent).unwrap();
        let library = Library::open(temp.path().join("workspace.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        library.scan(&outside).await.unwrap();
        let snapshot = library.snapshot().await.unwrap();
        let entry = snapshot
            .entries
            .iter()
            .find(|entry| entry.file_name == "child.CHD")
            .unwrap();
        for (name, expected) in [
            ("parent.CHD", "matches_declared_sha1"),
            ("different.CHD", "different_declared_sha1"),
            ("unrecorded.CHD", "candidate_sha1_unrecorded"),
        ] {
            let report = library
                .compare_selected_disc_chd_parent(&entry.id, &entry.sha256, &games.join(name))
                .await
                .unwrap();
            assert_eq!(serde_json::to_value(report.parent_match).unwrap(), expected);
        }

        let other_root = library
            .compare_selected_disc_chd_parent(&entry.id, &entry.sha256, &other_folder)
            .await;
        assert!(
            matches!(other_root, Err(Error::InvalidEmulatorContent(message)) if message.contains("same Library folder"))
        );
        let wrong_selection = library
            .compare_selected_disc_chd_parent(&entry.id, &"a".repeat(64), &games.join("parent.CHD"))
            .await;
        assert!(
            matches!(wrong_selection, Err(Error::InvalidEmulatorContent(message)) if message.contains("CHD changed"))
        );
        let mut changed_parent = parent;
        changed_parent[HEADER_BYTES] = 1;
        let parent_path = games.join("parent.CHD");
        fs::write(&parent_path, changed_parent).unwrap();
        let modified = library
            .compare_selected_disc_chd_parent(&entry.id, &entry.sha256, &parent_path)
            .await;
        assert!(
            matches!(modified, Err(Error::InvalidEmulatorContent(message)) if message.contains("CHD changed"))
        );
        assert_eq!(fs::read(games.join("child.CHD")).unwrap(), child);
        assert_eq!(fs::read(parent_path).unwrap(), changed_parent);
    }

    #[tokio::test]
    async fn selected_chd_review_requires_the_current_fingerprint_and_preserves_exact_header_sizes()
    {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        fs::create_dir(&games).unwrap();
        let path = games.join("Child.CHD");
        let mut bytes = [0; HEADER_BYTES + 16];
        bytes[..8].copy_from_slice(b"MComprHD");
        bytes[8..12].copy_from_slice(&(HEADER_BYTES as u32).to_be_bytes());
        bytes[12..16].copy_from_slice(&5_u32.to_be_bytes());
        bytes[16..20].copy_from_slice(b"cdlz");
        let logical_bytes = 9_007_199_254_740_993_u64;
        bytes[32..40].copy_from_slice(&logical_bytes.to_be_bytes());
        bytes[40..48].copy_from_slice(&(HEADER_BYTES as u64).to_be_bytes());
        bytes[56..60].copy_from_slice(&18_816_u32.to_be_bytes());
        bytes[60..64].copy_from_slice(&2_352_u32.to_be_bytes());
        bytes[104..124].fill(0x4a);
        fs::write(&path, bytes).unwrap();

        let library = Library::open(temp.path().join("workspace.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let snapshot = library.snapshot().await.unwrap();
        let entry = snapshot.entries.first().unwrap();
        let report = library
            .inspect_selected_disc_chd(&entry.id, &entry.sha256)
            .await
            .unwrap();
        assert_eq!(report.header.logical_bytes, logical_bytes);
        assert_eq!(report.header.compression, ["cdlz"]);
        assert_eq!(report.header.parent_sha1, Some("4a".repeat(20)));
        assert_eq!(report.copy_id, entry.id);
        assert_eq!(report.sha256, entry.sha256);
        assert_eq!(fs::read(&path).unwrap(), bytes);

        // An edit outside of the header must invalidate the stored-file verification.
        bytes[HEADER_BYTES] ^= 1;
        fs::write(&path, bytes).unwrap();
        let stale = library
            .inspect_selected_disc_chd(&entry.id, &entry.sha256)
            .await;
        assert!(
            matches!(stale, Err(Error::InvalidEmulatorContent(message)) if message.contains("CHD changed"))
        );

        library.scan(&games).await.unwrap();
        let snapshot = library.snapshot().await.unwrap();
        let updated = snapshot.entries.first().unwrap();
        assert_eq!(updated.id, entry.id);
        assert_ne!(updated.sha256, entry.sha256);
        let stale_selection = library
            .inspect_selected_disc_chd(&entry.id, &entry.sha256)
            .await;
        assert!(
            matches!(stale_selection, Err(Error::InvalidEmulatorContent(message)) if message.contains("CHD changed"))
        );
        let current = library
            .inspect_selected_disc_chd(&updated.id, &updated.sha256)
            .await
            .unwrap();
        assert_eq!(current.header.logical_bytes, logical_bytes);
        assert_eq!(current.sha256, updated.sha256);
        assert_eq!(fs::read(path).unwrap(), bytes);
    }
}

use super::{
    DiscFileIndex, DiscManifest, DiscManifestKind, DiscMemberVerification, DiscReference,
    has_extension, relative_target,
};
use crate::{Library, Result};
use serde::Serialize;
use std::path::Path;

const SIGNATURE: &[u8; 16] = b"MEDIA DESCRIPTOR";
const HEADER_BYTES: usize = 0x58;
const SESSION_BYTES: usize = 0x18;
const TRACK_BYTES: usize = 0x50;
const FOOTER_BYTES: usize = 0x10;
const MDF_EXTENSIONS: [&str; 8] = ["mdf", "mdF", "mDf", "mDF", "Mdf", "MdF", "MDf", "MDF"];

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscMdsReview {
    pub copy_id: String,
    pub sha256: String,
    pub version: [u8; 2],
    pub declared_name: String,
    pub files: Vec<DiscMdsFile>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscMdsFile {
    pub relative_path: Option<String>,
    pub reference: DiscReference,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verification: Option<DiscMemberVerification>,
}

struct MdsDataReference {
    version: [u8; 2],
    declared_name: String,
    candidates: Vec<String>,
}

impl Library {
    /// Review a single data filename declared by a scanned Alcohol 120% MDS descriptor.
    pub async fn inspect_disc_mds(
        &self,
        copy_id: &str,
        verify_files: bool,
    ) -> Result<DiscMdsReview> {
        self.review_disc_mds(copy_id, None, verify_files).await
    }

    /// Inspect the selected MDS descriptor and optionally verify its indexed MDF.
    pub async fn inspect_selected_disc_mds(
        &self,
        copy_id: &str,
        source_sha256: &str,
        verify_files: bool,
    ) -> Result<DiscMdsReview> {
        self.review_disc_mds(copy_id, Some(source_sha256), verify_files)
            .await
    }

    async fn review_disc_mds(
        &self,
        copy_id: &str,
        source_sha256: Option<&str>,
        verify_files: bool,
    ) -> Result<DiscMdsReview> {
        let kind = DiscManifestKind::Mds;
        let (manifest, bytes) = self
            .read_selected_disc_manifest(copy_id, kind, source_sha256)
            .await?;
        self.review_mds_data(copy_id, &manifest, &bytes, verify_files)
            .await
    }

    pub(super) async fn review_mds_data(
        &self,
        copy_id: &str,
        manifest: &DiscManifest,
        bytes: &[u8],
        verify_files: bool,
    ) -> Result<DiscMdsReview> {
        let MdsDataReference {
            version,
            declared_name,
            candidates,
        } = data_reference(bytes, &manifest.source.relative_path)?;
        let supported = candidates
            .first()
            .is_some_and(|path| has_extension(Path::new(path), "mdf"));
        let paths = if supported {
            candidates.iter().map(String::as_str).collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        let index = self
            .disc_file_index(copy_id, manifest, &paths, verify_files.into())
            .await?;
        let mut files = paths
            .into_iter()
            .filter(|path| index.entries.contains_key(*path))
            .map(|path| reviewed_file(Some(path.into()), true, &index))
            .collect::<Vec<_>>();
        if files.is_empty() {
            files.push(reviewed_file(
                candidates.into_iter().next(),
                supported,
                &index,
            ));
        }
        Ok(DiscMdsReview {
            copy_id: copy_id.to_owned(),
            sha256: manifest.source.sha256.clone(),
            version,
            declared_name,
            files,
        })
    }
}

fn reviewed_file(path: Option<String>, supported: bool, index: &DiscFileIndex) -> DiscMdsFile {
    DiscMdsFile {
        reference: index.reference(path.as_deref(), supported),
        verification: index.verification(path.as_deref(), supported),
        relative_path: path,
    }
}

fn candidate_paths(descriptor_path: &str, name: &str) -> Vec<String> {
    if name.eq_ignore_ascii_case("*.mdf") {
        return descriptor_path
            .rsplit_once('.')
            .map_or_else(Vec::new, |(stem, _)| {
                MDF_EXTENSIONS
                    .map(|extension| format!("{stem}.{extension}"))
                    .into()
            });
    }
    if name.contains(['*', '?']) {
        return Vec::new();
    }
    Path::new(descriptor_path)
        .parent()
        .and_then(|parent| relative_target(parent, name))
        .into_iter()
        .collect()
}

fn data_reference(bytes: &[u8], descriptor_path: &str) -> Result<MdsDataReference> {
    let invalid =
        || DiscManifestKind::Mds.error("The MDS descriptor has an invalid file reference");
    let unsupported = || {
        DiscManifestKind::Mds
            .error("Choose an MDS version 1 descriptor with one session and one data file")
    };
    let header = section::<HEADER_BYTES>(bytes, 0).ok_or_else(invalid)?;
    if !header.starts_with(SIGNATURE) {
        return Err(invalid());
    }
    let version = [header[0x10], header[0x11]];
    if version[0] != 1 || u16::from_le_bytes([header[0x14], header[0x15]]) != 1 {
        return Err(unsupported());
    }
    let session_offset = offset(header, 0x50)
        .filter(|offset| *offset >= HEADER_BYTES)
        .ok_or_else(invalid)?;
    let session = section::<SESSION_BYTES>(bytes, session_offset).ok_or_else(invalid)?;
    let tracks_offset = offset(session, 0x14)
        .filter(|offset| *offset >= session_offset + SESSION_BYTES)
        .ok_or_else(invalid)?;
    let tracks_end = tracks_offset
        .checked_add(usize::from(session[0x0a]) * TRACK_BYTES)
        .ok_or_else(invalid)?;
    let tracks = bytes.get(tracks_offset..tracks_end).ok_or_else(invalid)?;
    let first = u16::from_le_bytes([session[0x0c], session[0x0d]]);
    let last = u16::from_le_bytes([session[0x0e], session[0x0f]]);
    if first == 0 || first > last || last > 99 {
        return Err(invalid());
    }
    let mut seen = [false; 100];
    let mut lead_in = 0usize;
    let mut reference: Option<MdsDataReference> = None;
    for track in tracks.as_chunks::<TRACK_BYTES>().0 {
        let number = u16::from(track[4]);
        if number >= 0xa0 {
            lead_in += 1;
            continue;
        }
        if !(first..=last).contains(&number)
            || std::mem::replace(&mut seen[usize::from(number)], true)
        {
            return Err(invalid());
        }
        if section::<4>(track, 0x30).map(|count| u32::from_le_bytes(*count)) != Some(1) {
            return Err(unsupported());
        }
        let footer_offset = offset(track, 0x34)
            .filter(|offset| *offset >= tracks_end)
            .ok_or_else(invalid)?;
        let declared_name = filename(bytes, footer_offset).ok_or_else(invalid)?;
        let Some(previous) = &mut reference else {
            reference = Some(MdsDataReference {
                version,
                candidates: candidate_paths(descriptor_path, &declared_name),
                declared_name,
            });
            continue;
        };
        if previous.declared_name != declared_name {
            let candidates = candidate_paths(descriptor_path, &declared_name);
            previous.candidates.retain(|path| candidates.contains(path));
            if previous.candidates.is_empty() {
                return Err(unsupported());
            }
        }
    }
    if lead_in != usize::from(session[0x0b])
        || !seen[usize::from(first)..=usize::from(last)]
            .iter()
            .all(|seen| *seen)
    {
        return Err(invalid());
    }
    reference.ok_or_else(invalid)
}

fn filename(bytes: &[u8], footer_offset: usize) -> Option<String> {
    let footer = section::<FOOTER_BYTES>(bytes, footer_offset)?;
    let start = offset(footer, 0)?;
    if start < footer_offset + FOOTER_BYTES {
        return None;
    }
    let bytes = bytes.get(start..)?;
    match u32::from_le_bytes(*section::<4>(footer, 4)?) {
        0 => {
            let length = bytes.iter().position(|byte| *byte == 0)?;
            std::str::from_utf8(&bytes[..length])
                .ok()
                .filter(|name| !name.is_empty())
                .map(str::to_owned)
        }
        1 => {
            let words = bytes.as_chunks::<2>().0;
            let length = words.iter().position(|word| *word == [0, 0])?;
            if length == 0 {
                return None;
            }
            let name = words[..length]
                .iter()
                .map(|word| u16::from_le_bytes(*word))
                .collect::<Vec<_>>();
            String::from_utf16(&name).ok()
        }
        _ => None,
    }
}

fn section<const N: usize>(bytes: &[u8], start: usize) -> Option<&[u8; N]> {
    bytes.get(start..start.checked_add(N)?)?.try_into().ok()
}

fn offset(bytes: &[u8], field: usize) -> Option<usize> {
    usize::try_from(u32::from_le_bytes(*section::<4>(bytes, field)?)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DiscPlaylistTrackReview;
    use std::fs;

    fn descriptor(name: &str, wide: bool) -> Vec<u8> {
        let session = HEADER_BYTES;
        let tracks = session + SESSION_BYTES;
        let footer = tracks + 3 * TRACK_BYTES;
        let filename = footer + FOOTER_BYTES;
        let mut bytes = vec![0; filename];
        bytes[..16].copy_from_slice(SIGNATURE);
        bytes[0x10..0x12].copy_from_slice(&[1, 5]);
        bytes[0x14] = 1;
        bytes[0x50..0x54].copy_from_slice(&(session as u32).to_le_bytes());
        bytes[session + 0x0a..session + 0x10].copy_from_slice(&[3, 1, 1, 0, 2, 0]);
        bytes[session + 0x14..session + 0x18].copy_from_slice(&(tracks as u32).to_le_bytes());
        bytes[tracks + 4] = 0xa0;
        for (i, mode) in [0xaa, 0xa9].into_iter().enumerate() {
            let track = tracks + (i + 1) * TRACK_BYTES;
            bytes[track] = mode;
            bytes[track + 4] = (i + 1) as u8;
            bytes[track + 0x30] = 1;
            bytes[track + 0x34..track + 0x38].copy_from_slice(&(footer as u32).to_le_bytes());
        }
        bytes[footer..footer + 4].copy_from_slice(&(filename as u32).to_le_bytes());
        bytes[footer + 4] = u8::from(wide);
        if wide {
            bytes.extend(name.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
        } else {
            bytes.extend_from_slice(name.as_bytes());
            bytes.push(0);
        }
        bytes
    }

    #[test]
    fn reads_one_declared_filename_without_allowing_alternate_roots() {
        let path = "Volumes/Orchard.MDS";
        let review = data_reference(&descriptor(r"Media\Étoile.mdf", true), path).unwrap();
        assert_eq!(review.version, [1, 5]);
        assert_eq!(review.declared_name, r"Media\Étoile.mdf");
        assert_eq!(
            review.candidates,
            [Path::new("Volumes")
                .join("Media")
                .join("Étoile.mdf")
                .to_str()
                .unwrap()]
        );
        let wildcard = data_reference(&descriptor("*.MDF", false), path).unwrap();
        assert_eq!(wildcard.declared_name, "*.MDF");
        assert_eq!(wildcard.candidates.len(), 8);
        for path in [
            "../Outside.mdf",
            r"C:\Images\Outside.mdf",
            "/Other.mdf",
            "Orchard?.mdf",
        ] {
            assert!(candidate_paths("Volumes/Orchard.MDS", path).is_empty());
        }
    }

    fn with_second_name(mut bytes: Vec<u8>, name: &str) -> Vec<u8> {
        let last_track = HEADER_BYTES + SESSION_BYTES + 2 * TRACK_BYTES;
        let footer = bytes.len();
        let filename = footer + FOOTER_BYTES;
        bytes[last_track + 0x34..last_track + 0x38].copy_from_slice(&(footer as u32).to_le_bytes());
        bytes.resize(filename, 0);
        bytes[footer..footer + 4].copy_from_slice(&(filename as u32).to_le_bytes());
        bytes.extend_from_slice(name.as_bytes());
        bytes.push(0);
        bytes
    }

    #[test]
    fn compares_resolved_file_names_across_tracks_without_folding_case() {
        let bytes = with_second_name(descriptor("Media/Disc.mdf", false), r"Media\Disc.mdf");
        assert!(data_reference(&bytes, "Orchard.mds").is_ok());
        let bytes = with_second_name(descriptor("Media/Disc.mdf", false), r"Media\disc.mdf");
        assert!(data_reference(&bytes, "Orchard.mds").is_err());
    }

    #[test]
    fn an_explicit_name_narrows_the_same_stem_wildcard() {
        let bytes = with_second_name(descriptor("*.mdf", false), "Orchard.MDF");
        let review = data_reference(&bytes, "Orchard.mds").unwrap();
        assert_eq!(review.candidates, ["Orchard.MDF"]);
        let bytes = with_second_name(descriptor("Orchard.mdf", false), "*.MDF");
        assert_eq!(
            data_reference(&bytes, "Orchard.mds").unwrap().candidates,
            ["Orchard.mdf"]
        );
        let bytes = with_second_name(descriptor("*.mdf", false), "Other.mdf");
        assert!(data_reference(&bytes, "Orchard.mds").is_err());
    }

    #[test]
    fn rejects_out_of_bounds_offsets_unterminated_names_and_multifile_tracks() {
        let path = "Orchard.mds";
        let source = descriptor("Selected.mdf", false);
        assert!(data_reference(&source[..source.len() - 1], path).is_err());
        let mut bad_offset = source.clone();
        bad_offset[0x50..0x54].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(data_reference(&bad_offset, path).is_err());
        let mut bad_count = source.clone();
        bad_count[HEADER_BYTES + 0x0b] = 3;
        assert!(data_reference(&bad_count, path).is_err());
        let mut split = source;
        split[HEADER_BYTES + SESSION_BYTES + TRACK_BYTES + 0x30] = 2;
        assert!(data_reference(&split, path).is_err());
    }

    #[tokio::test]
    async fn verifies_declared_data_for_a_later_mds_playlist_disc() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        let later = games.join("Volume 2");
        fs::create_dir_all(&later).unwrap();
        fs::write(games.join("First.cue"), b"FILE \"Track.bin\" BINARY\n").unwrap();
        fs::write(games.join("Track.bin"), b"track").unwrap();
        fs::write(
            games.join("Shelf.m3u"),
            b"First.cue\nVolume 2/Later.MDS\nVolume 2/Later.MDS\n",
        )
        .unwrap();
        let descriptor = descriptor("Declared  Data.mdf", true);
        fs::write(later.join("Later.MDS"), descriptor).unwrap();
        fs::write(later.join("Later.mdf"), b"same stem decoy").unwrap();
        let data = later.join("Declared  Data.mdf");
        fs::write(&data, b"original").unwrap();
        let library = Library::open(temp.path().join("workspace.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let inventory = library.snapshot().await.unwrap();
        let id = |name| {
            &inventory
                .entries
                .iter()
                .find(|entry| entry.file_name == name)
                .unwrap()
                .id
        };
        fs::write(&data, b"modified").unwrap();
        let result = library
            .verify_disc_playlist_tracks(id("Shelf.m3u"))
            .await
            .unwrap();
        assert_eq!(result.members.len(), 3);
        for member in &result.members {
            assert!(matches!(
                member.verification,
                Some(DiscMemberVerification::Verified)
            ));
        }
        let nested = result.track_reviews.unwrap();
        assert_eq!(nested.len(), 2);
        let DiscPlaylistTrackReview::Mds { review } = &nested[id("Later.MDS")] else {
            panic!("Expected an MDS track review for the later discs");
        };
        assert_eq!(review.declared_name, "Declared  Data.mdf");
        assert_eq!(review.files.len(), 1);
        let file = &review.files[0];
        assert!(matches!(
            file.verification,
            Some(DiscMemberVerification::Changed)
        ));
        assert!(matches!(
            &file.reference,
            DiscReference::RecordedPresent { copy_id, .. } if copy_id == id("Declared  Data.mdf")
        ));
    }

    #[tokio::test]
    async fn the_selected_descriptor_is_refused_after_an_external_rescan() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        fs::create_dir(&games).unwrap();
        let control = games.join("Disc.mds");
        fs::write(&control, descriptor("First.mdf", false)).unwrap();
        let library = Library::open(temp.path().join("workspace.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let snapshot = library.snapshot().await.unwrap();
        let original = snapshot.entries.first().unwrap();
        fs::write(&control, descriptor("Other.mdf", false)).unwrap();
        library.scan(&games).await.unwrap();
        assert!(matches!(
            library.inspect_selected_disc_mds(&original.id, &original.sha256, true).await,
            Err(crate::Error::InvalidEmulatorContent(message)) if message.starts_with("The MDS file changed")
        ));
        let current = library.inspect_disc_mds(&original.id, true).await.unwrap();
        assert_eq!(current.declared_name, "Other.mdf");
        assert_ne!(current.sha256, original.sha256);
    }
}

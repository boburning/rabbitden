use super::{DiscFileIndex, DiscManifest, DiscManifestKind, DiscMemberVerification, DiscReference};
use crate::{Library, Result};
use serde::Serialize;

const IMG_EXTENSIONS: [&str; 8] = ["img", "imG", "iMg", "iMG", "Img", "ImG", "IMg", "IMG"];
const SUB_EXTENSIONS: [&str; 8] = ["sub", "suB", "sUb", "sUB", "Sub", "SuB", "SUb", "SUB"];

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscCcdReview {
    pub copy_id: String,
    pub sha256: String,
    pub version: u8,
    pub data: DiscCcdSidecar,
    pub subchannel: DiscCcdSidecar,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscCcdSidecar {
    pub expected_path: String,
    pub files: Vec<DiscCcdFile>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscCcdFile {
    pub relative_path: String,
    pub reference: DiscReference,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verification: Option<DiscMemberVerification>,
}

impl Library {
    /// Review the data and subchannel files associated with a scanned CloneCD control file.
    pub async fn inspect_disc_ccd(
        &self,
        copy_id: &str,
        verify_files: bool,
    ) -> Result<DiscCcdReview> {
        self.inspect_disc_ccd_selection(copy_id, None, verify_files)
            .await
    }

    /// Inspect the selected CloneCD control file and optionally verify its indexed sidecars.
    pub async fn inspect_selected_disc_ccd(
        &self,
        copy_id: &str,
        source_sha256: &str,
        verify_files: bool,
    ) -> Result<DiscCcdReview> {
        self.inspect_disc_ccd_selection(copy_id, Some(source_sha256), verify_files)
            .await
    }

    async fn inspect_disc_ccd_selection(
        &self,
        copy_id: &str,
        source_sha256: Option<&str>,
        verify_files: bool,
    ) -> Result<DiscCcdReview> {
        let kind = DiscManifestKind::Ccd;
        let (manifest, bytes) = self
            .read_selected_disc_manifest(copy_id, kind, source_sha256)
            .await?;
        self.review_disc_ccd(copy_id, &manifest, &bytes, verify_files)
            .await
    }

    pub(super) async fn review_disc_ccd(
        &self,
        copy_id: &str,
        manifest: &DiscManifest,
        bytes: &[u8],
        verify_files: bool,
    ) -> Result<DiscCcdReview> {
        let version = control_version(bytes)?;
        let (stem, _) = manifest
            .source
            .relative_path
            .rsplit_once('.')
            .ok_or_else(|| manifest.kind.error("Choose a CCD file"))?;
        let data = IMG_EXTENSIONS.map(|extension| format!("{stem}.{extension}"));
        let subchannel = SUB_EXTENSIONS.map(|extension| format!("{stem}.{extension}"));
        let paths = data
            .iter()
            .chain(&subchannel)
            .map(String::as_str)
            .collect::<Vec<_>>();
        let index = self
            .disc_file_index(copy_id, manifest, &paths, verify_files.into())
            .await?;
        Ok(DiscCcdReview {
            copy_id: copy_id.to_owned(),
            sha256: manifest.source.sha256.clone(),
            version,
            data: sidecar(data, &index),
            subchannel: sidecar(subchannel, &index),
        })
    }
}

fn sidecar(paths: [String; 8], index: &DiscFileIndex) -> DiscCcdSidecar {
    let expected_path = paths[0].clone();
    let files = paths
        .into_iter()
        .filter(|path| index.entries.contains_key(path))
        .map(|relative_path| DiscCcdFile {
            reference: index.reference(Some(&relative_path), true),
            verification: index.verification(Some(&relative_path), true),
            relative_path,
        })
        .collect();
    DiscCcdSidecar {
        expected_path,
        files,
    }
}

fn control_version(bytes: &[u8]) -> Result<u8> {
    let invalid = || DiscManifestKind::Ccd.error("Choose a CloneCD version 2 or 3 control file");
    let text = std::str::from_utf8(bytes).map_err(|_| invalid())?;
    let mut lines = text
        .trim_start_matches('\u{feff}')
        .lines()
        .map(|line| line.split(';').next().unwrap_or(line).trim())
        .filter(|line| !line.is_empty())
        .peekable();
    if !lines
        .next()
        .is_some_and(|line| line.eq_ignore_ascii_case("[CloneCD]"))
    {
        return Err(invalid());
    }
    let mut version = None;
    while let Some(line) = lines.next_if(|line| !line.starts_with('[')) {
        let (key, value) = line.split_once('=').ok_or_else(invalid)?;
        let (key, value) = (key.trim(), value.trim());
        if key.is_empty()
            || value.is_empty()
            || line
                .chars()
                .any(|character| character.is_control() && character != '\t')
        {
            return Err(invalid());
        }
        if key.eq_ignore_ascii_case("Version") {
            let parsed = value.parse::<u8>().map_err(|_| invalid())?;
            if !matches!(parsed, 2 | 3) || version.replace(parsed).is_some() {
                return Err(invalid());
            }
        }
    }
    if !lines
        .next()
        .is_some_and(|line| line.eq_ignore_ascii_case("[Disc]"))
    {
        return Err(invalid());
    }
    version.ok_or_else(invalid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn rejects_a_malformed_control_header_before_a_valid_version() {
        for bytes in [
            b"[CloneCD]\nVersion 2\nVersion=3\n[Disc]\n".as_slice(),
            b"[CloneCD]\n\0\nVersion=3\n[Disc]\n".as_slice(),
        ] {
            assert!(matches!(
                control_version(bytes),
                Err(crate::Error::InvalidEmulatorContent(_))
            ));
        }
    }

    #[tokio::test]
    async fn clonecd_review_keeps_saved_and_current_sidecar_status_separate() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        let disc = games.join("disc");
        fs::create_dir_all(&disc).unwrap();
        let control = disc.join("First disc.CCD");
        let data = disc.join("First disc.ImG");
        let sub = disc.join("First disc.SUB");
        let descriptor = b"[CloneCD]\r\nVersion=3\r\n\r\n[Disc]\r\nTocEntries=4\r\n";
        fs::write(&control, descriptor).unwrap();
        fs::write(&data, [0; 2_352]).unwrap();
        fs::write(&sub, [0; 96]).unwrap();
        fs::write(games.join("First disc.img"), [0; 2_352]).unwrap();
        let invalid = disc.join("Invalid.ccd");
        fs::write(&invalid, b"[CloneCD]\nVersion=3\nVersion=2\n[Disc]\n").unwrap();
        let library = Library::open(temp.path().join("workspace.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let snapshot = library.snapshot().await.unwrap();
        let copy = |name| {
            snapshot
                .entries
                .iter()
                .find(|item| item.file_name == name)
                .unwrap()
        };
        let entry = copy("First disc.CCD");
        let first = library.inspect_disc_ccd(&entry.id, true).await.unwrap();
        assert_eq!(first.version, 3);
        assert_eq!(first.sha256, entry.sha256);
        assert_eq!(first.data.files.len(), 1);
        assert!(matches!(
            &first.data.files[0].reference,
            DiscReference::RecordedPresent { copy_id, .. } if copy_id == &copy("First disc.ImG").id
        ));
        assert!(matches!(
            first.data.files[0].verification,
            Some(DiscMemberVerification::Verified)
        ));

        fs::write(&data, [1; 2_352]).unwrap();
        fs::remove_file(&sub).unwrap();
        let checked = library.inspect_disc_ccd(&entry.id, true).await.unwrap();
        assert!(matches!(
            checked.data.files[0].verification,
            Some(DiscMemberVerification::Changed)
        ));
        assert!(matches!(
            checked.subchannel.files[0].reference,
            DiscReference::RecordedPresent { .. }
        ));
        assert!(matches!(
            checked.subchannel.files[0].verification,
            Some(DiscMemberVerification::Unavailable)
        ));
        assert_eq!(fs::read(&control).unwrap(), descriptor);
        assert_eq!(fs::read(&data).unwrap(), vec![1; 2_352]);
        assert!(!sub.exists());
        assert!(matches!(
            library
                .inspect_disc_ccd(&copy("Invalid.ccd").id, false)
                .await,
            Err(crate::Error::InvalidEmulatorContent(_))
        ));
        fs::write(
            &control,
            b"[CloneCD]\r\nVersion=2\r\n\r\n[Disc]\r\nTocEntries=4\r\n",
        )
        .unwrap();
        library.scan(&games).await.unwrap();
        assert!(matches!(
            library
                .inspect_selected_disc_ccd(&entry.id, &entry.sha256, true)
                .await,
            Err(crate::Error::InvalidEmulatorContent(message)) if message.contains("Rescan")
        ));
        assert_eq!(
            library
                .inspect_disc_ccd(&entry.id, true)
                .await
                .unwrap()
                .version,
            2
        );
    }
}

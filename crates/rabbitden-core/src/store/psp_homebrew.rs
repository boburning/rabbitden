use super::{
    pbp::pbp_section_offsets,
    ra_identity::{probe_source, read_zip_member},
};
use crate::{
    ArchiveReadError, ArchiveReadLimits, ArchiveResource, Error, Library, Result,
    scanner::{CopyObservation, observe_verified_snapshot, read_verified_copy},
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::Path;

mod android;
pub use android::{AndroidPspHomebrewCheck, PreparedAndroidPspHomebrewCheck};

const MAX_PBP_BYTES: usize = 16 * 1024 * 1024;
const ELF32_HEADER_BYTES: usize = 52;

pub(crate) struct PspHomebrewSelection {
    pub(crate) content: PspHomebrewInspection,
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    source: super::ra_identity::ProbeSource,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PspHomebrewInspection {
    pub copy_id: String,
    pub sha256: String,
    pub size_bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archive_sha256: Option<String>,
}

impl Library {
    /// Check a raw PBP or one PBP in a ZIP against its latest scan and executable header.
    pub async fn inspect_psp_homebrew(&self, copy_id: &str) -> Result<PspHomebrewInspection> {
        let (selected, _) = self.read_psp_homebrew(copy_id, None).await?;
        Ok(selected.content)
    }

    /// Inspect the selected homebrew only while its Library fingerprint is current.
    pub async fn inspect_selected_psp_homebrew(
        &self,
        copy_id: &str,
        source_sha256: &str,
    ) -> Result<PspHomebrewInspection> {
        let (selected, _) = self.read_psp_homebrew(copy_id, Some(source_sha256)).await?;
        Ok(selected.content)
    }

    pub(crate) async fn read_psp_homebrew(
        &self,
        copy_id: &str,
        expected_sha256: Option<&str>,
    ) -> Result<(PspHomebrewSelection, Vec<u8>)> {
        let mut read = self.pool.acquire().await?;
        let source = probe_source(&mut read, copy_id)
            .await?
            .filter(|source| source.availability == "present")
            .ok_or(Error::InvalidEmulatorContent(
                "Choose a present PSP homebrew copy",
            ))?;
        drop(read);
        if expected_sha256.is_some_and(|expected| expected != source.sha256) {
            return Err(Error::LibraryChanged);
        }
        let size = u64::try_from(source.size_bytes)
            .map_err(|_| Error::InvalidStoredValue("Negative homebrew size".into()))?;
        let relative = Path::new(&source.relative_path);
        let extension = relative.extension().unwrap_or_default();
        let zipped = extension.eq_ignore_ascii_case("zip");
        if !zipped && (!extension.eq_ignore_ascii_case("pbp") || size > MAX_PBP_BYTES as u64) {
            return Err(Error::InvalidEmulatorContent(
                "Choose a PSP homebrew PBP of 16 MiB or less, or a ZIP containing one such PBP",
            ));
        }
        let (source, bytes, sha256) = tokio::task::spawn_blocking(move || {
            let root = Path::new(&source.locator);
            let relative = Path::new(&source.relative_path);
            let ntfs_key = source.windows_ntfs_identity.as_deref();
            let bytes = if zipped {
                read_homebrew_zip(root, relative, size, &source.sha256, ntfs_key)?.0
            } else {
                let bytes = read_verified_copy(
                    root,
                    relative,
                    size,
                    &source.sha256,
                    MAX_PBP_BYTES,
                    ntfs_key,
                )?
                .ok_or(Error::LibraryChanged)?;
                validate_pbp(&bytes)?;
                bytes
            };
            let sha256 = if zipped {
                hex::encode(Sha256::digest(&bytes))
            } else {
                source.sha256.clone()
            };
            Ok::<_, Error>((source, bytes, sha256))
        })
        .await??;

        let mut read = self.pool.acquire().await?;
        if probe_source(&mut read, copy_id).await?.as_ref() != Some(&source) {
            return Err(Error::LibraryChanged);
        }
        Ok((
            PspHomebrewSelection {
                content: PspHomebrewInspection {
                    copy_id: copy_id.into(),
                    sha256,
                    size_bytes: bytes.len() as u64,
                    archive_sha256: zipped.then(|| source.sha256.clone()),
                },
                #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
                source,
            },
            bytes,
        ))
    }

    /// Pin the source version after emulator staging and keep the saved copy
    /// current until the native adapter hands off the staged game.
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    pub(crate) async fn guard_psp_homebrew_launch(
        &self,
        selected: &PspHomebrewSelection,
    ) -> Result<(sqlx::Transaction<'_, sqlx::Sqlite>, CopyObservation)> {
        let mut read = self.pool.acquire().await?;
        let copy_id = &selected.content.copy_id;
        if probe_source(&mut read, copy_id).await?.as_ref() != Some(&selected.source) {
            return Err(Error::LibraryChanged);
        }
        drop(read);
        let source = selected.source.clone();
        let expected_bytes = u64::try_from(source.size_bytes)
            .map_err(|_| Error::InvalidStoredValue("Negative homebrew size".into()))?;
        let observation = tokio::task::spawn_blocking(move || {
            let observed = crate::scanner::observe_launch_copy(
                Path::new(&source.locator),
                Path::new(&source.relative_path),
                expected_bytes,
                &source.sha256,
                source.windows_ntfs_identity.as_deref(),
            );
            match observed {
                Ok(Some(observation)) => Ok(observation),
                Ok(None) | Err(Error::ScanSource { .. }) => Err(Error::LibraryChanged),
                Err(error) => Err(error),
            }
        })
        .await??;
        let mut launch = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        if probe_source(&mut launch, copy_id).await?.as_ref() != Some(&selected.source) {
            return Err(Error::LibraryChanged);
        }
        Ok((launch, observation))
    }
}

pub(super) fn read_homebrew_zip(
    root: &Path,
    relative: &Path,
    size: u64,
    archive_sha256: &str,
    expected_ntfs_key: Option<&[u8]>,
) -> Result<(Vec<u8>, CopyObservation)> {
    let limits = ArchiveReadLimits {
        decoded_bytes: MAX_PBP_BYTES as u64,
        ..ArchiveReadLimits::default()
    };
    if size > limits.source_bytes {
        return Err(Error::InvalidPspHomebrewZip(
            ArchiveReadError::ResourceLimit {
                resource: ArchiveResource::SourceBytes,
                limit: limits.source_bytes,
            },
        ));
    }
    let (snapshot, observation) =
        observe_verified_snapshot(root, relative, size, archive_sha256, expected_ntfs_key)?
            .ok_or(Error::LibraryChanged)?;
    let bytes =
        read_zip_member(snapshot, &["pbp"], limits)?.map_err(Error::InvalidPspHomebrewZip)?;
    validate_pbp(&bytes)?;
    Ok((bytes, observation))
}

fn validate_pbp(bytes: &[u8]) -> Result<()> {
    let invalid = || {
        Error::InvalidEmulatorContent(
            "Choose a PBP with a PSP ELF32 header and an empty data archive",
        )
    };
    let sections = pbp_section_offsets(bytes, bytes.len() as u64).ok_or_else(invalid)?;
    // DATA.PSAR can select a different PPSSPP loader, independent of DATA.PSP.
    if sections[7] != bytes.len() as u64 {
        return Err(invalid());
    }
    let executable = bytes.get(sections[6] as usize..).ok_or_else(invalid)?;
    if executable.len() < ELF32_HEADER_BYTES
        || !executable.starts_with(b"\x7fELF\x01\x01\x01")
        || executable.get(18..24) != Some(b"\x08\0\x01\0\0\0")
        || executable.get(40..42) != Some(b"\x34\0")
    {
        return Err(invalid());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{AndroidPspHomebrewCheck, validate_pbp};
    use crate::{AndroidInventoryFile, ArchiveReadError, Error, Library, storage::DocumentTree};
    use sha2::{Digest, Sha256};
    use std::{
        fs,
        io::{Cursor, Write as _},
    };

    fn homebrew_pbp() -> [u8; 92] {
        let mut bytes = [0_u8; 92];
        bytes[..4].copy_from_slice(b"\0PBP");
        for offset in bytes[8..36].as_chunks_mut::<4>().0 {
            *offset = 40_u32.to_le_bytes();
        }
        bytes[36..40].copy_from_slice(&92_u32.to_le_bytes());
        bytes[40..47].copy_from_slice(b"\x7fELF\x01\x01\x01");
        bytes[58..64].copy_from_slice(b"\x08\0\x01\0\0\0");
        bytes[80..82].copy_from_slice(&52_u16.to_le_bytes());
        bytes
    }

    #[test]
    fn requires_a_complete_psp_elf_header_and_an_empty_data_archive() {
        let mut bytes = homebrew_pbp();
        assert!(validate_pbp(&bytes).is_ok());

        let mut with_psar = bytes.to_vec();
        with_psar.extend_from_slice(b"NPUM");
        assert!(validate_pbp(&with_psar).is_err());
        let mut short_header = bytes[..60].to_vec();
        short_header[36..40].copy_from_slice(&60_u32.to_le_bytes());
        assert!(validate_pbp(&short_header).is_err());
        bytes[40..44].copy_from_slice(b"~PSP");
        assert!(validate_pbp(&bytes).is_err());
    }

    #[tokio::test]
    async fn homebrew_zip_keeps_the_archive_and_member_fingerprints_separate() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        fs::create_dir(&games).unwrap();
        let pbp = homebrew_pbp();
        for (name, members) in [
            ("game.zip", &["game/EBOOT.PBP"][..]),
            ("multiple.zip", &["first.pbp", "second.PBP"][..]),
        ] {
            let file = fs::File::create(games.join(name)).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            for member in members {
                zip.start_file(*member, zip::write::SimpleFileOptions::default())
                    .unwrap();
                zip.write_all(&pbp).unwrap();
            }
            zip.finish().unwrap();
        }
        fs::write(games.join("mislabeled.zip"), pbp).unwrap();
        fs::write(games.join("game.pbp"), pbp).unwrap();
        let library = Library::open(temp.path().join("workspace/library.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let entries = library.snapshot().await.unwrap().entries;
        let entry = |name: &str| {
            entries
                .iter()
                .find(|entry| entry.file_name == name)
                .unwrap()
        };

        let archive = entry("game.zip");
        let archive_path = games.join("game.zip");
        let original = fs::read(&archive_path).unwrap();
        let (selection, bytes) = library
            .read_psp_homebrew(&archive.id, Some(&archive.sha256))
            .await
            .unwrap();
        let inspection = &selection.content;
        assert_eq!(bytes, pbp);
        assert_eq!(inspection.copy_id, archive.id);
        assert_eq!(
            inspection.archive_sha256.as_deref(),
            Some(archive.sha256.as_str())
        );
        assert_eq!(inspection.sha256, hex::encode(Sha256::digest(pbp)));
        assert_eq!(inspection.size_bytes, pbp.len() as u64);
        assert_eq!(fs::read(&archive_path).unwrap(), original);
        assert!(matches!(
            library
                .inspect_psp_homebrew(&entry("multiple.zip").id)
                .await,
            Err(Error::InvalidPspHomebrewZip(
                ArchiveReadError::AmbiguousMembers
            ))
        ));
        assert!(matches!(
            library
                .inspect_psp_homebrew(&entry("mislabeled.zip").id)
                .await,
            Err(Error::InvalidPspHomebrewZip(
                ArchiveReadError::UnsupportedLayout
            ))
        ));
        let raw = entry("game.pbp");
        let raw_inspection = library.inspect_psp_homebrew(&raw.id).await.unwrap();
        assert_eq!(raw_inspection.sha256, inspection.sha256);
        assert!(raw_inspection.archive_sha256.is_none());

        #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
        {
            let (launch, source) = library.guard_psp_homebrew_launch(&selection).await.unwrap();
            source.recheck_for_launch().unwrap();
            launch.rollback().await.unwrap();
        }

        #[cfg(windows)]
        {
            let mut read = library.pool.acquire().await.unwrap();
            let source = super::probe_source(&mut read, &archive.id)
                .await
                .unwrap()
                .unwrap();
            drop(read);
            if source.windows_ntfs_identity.is_some() {
                let saved = temp.path().join("registered-original");
                let replacement = temp.path().join("substitute");
                fs::rename(&games, &saved).unwrap();
                fs::create_dir(&games).unwrap();
                fs::write(&archive_path, &original).unwrap();
                fs::write(games.join("game.pbp"), pbp).unwrap();

                for selected in [archive, raw] {
                    assert!(matches!(
                        library
                            .inspect_selected_psp_homebrew(&selected.id, &selected.sha256)
                            .await,
                        Err(Error::RootBindingChanged)
                    ));
                }
                assert_eq!(
                    serde_json::to_value(library.snapshot().await.unwrap().entries).unwrap(),
                    serde_json::to_value(&entries).unwrap()
                );

                fs::rename(&games, &replacement).unwrap();
                fs::rename(&saved, &games).unwrap();
                for selected in [archive, raw] {
                    let (current, bytes) = library
                        .read_psp_homebrew(&selected.id, Some(&selected.sha256))
                        .await
                        .unwrap();
                    assert_eq!(current.content.copy_id, selected.id);
                    assert_eq!(current.content.sha256, inspection.sha256);
                    assert_eq!(bytes, pbp);
                }
                assert_eq!(fs::read(replacement.join("game.zip")).unwrap(), original);
                assert_eq!(fs::read(replacement.join("game.pbp")).unwrap(), pbp);
            }
        }

        let mut changed = original;
        *changed.last_mut().unwrap() ^= 1;
        fs::write(archive_path, changed).unwrap();
        #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
        assert!(matches!(
            library.guard_psp_homebrew_launch(&selection).await,
            Err(Error::LibraryChanged)
        ));
        assert!(matches!(
            library.inspect_psp_homebrew(&archive.id).await,
            Err(Error::LibraryChanged)
        ));
    }

    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    #[tokio::test]
    async fn staged_homebrew_refuses_a_rebound_source_with_the_same_bytes() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        fs::create_dir(&games).unwrap();
        let pbp = homebrew_pbp();
        fs::write(games.join("game.pbp"), pbp).unwrap();
        let library = Library::open(temp.path().join("workspace/library.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let inventory = library.snapshot().await.unwrap();
        let copy = &inventory.entries[0];
        let (selection, _) = library
            .read_psp_homebrew(&copy.id, Some(&copy.sha256))
            .await
            .unwrap();

        let moved = temp.path().join("moved");
        fs::rename(&games, &moved).unwrap();
        library.rebind_root(&copy.root_id, &moved).await.unwrap();
        assert!(matches!(
            library.guard_psp_homebrew_launch(&selection).await,
            Err(Error::LibraryChanged)
        ));
        let (rechecked, bytes) = library
            .read_psp_homebrew(&copy.id, Some(&copy.sha256))
            .await
            .unwrap();
        assert_eq!(bytes, pbp);
        let (launch, source) = library.guard_psp_homebrew_launch(&rechecked).await.unwrap();
        source.recheck_for_launch().unwrap();
        launch.rollback().await.unwrap();
    }

    #[tokio::test]
    async fn relink_requires_the_exact_homebrew_archive_and_keeps_the_copy() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        fs::create_dir(&games).unwrap();
        let original = games.join("homebrew.zip");
        let mut zip = zip::ZipWriter::new(fs::File::create(&original).unwrap());
        zip.start_file(
            "PSP/GAME/EBOOT.PBP",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        let pbp = homebrew_pbp();
        zip.write_all(&pbp).unwrap();
        zip.finish().unwrap();

        let library = Library::open(temp.path().join("workspace/library.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let entry = library.snapshot().await.unwrap().entries.remove(0);
        let parked = temp.path().join("homebrew.zip");
        fs::rename(&original, &parked).unwrap();
        library.scan(&games).await.unwrap();

        let destination = games.join("moved.ZIP");
        let mut changed = fs::read(&parked).unwrap();
        *changed.last_mut().unwrap() ^= 1;
        fs::write(&destination, changed).unwrap();
        assert!(matches!(
            library
                .relink_cartridge(&entry.id, &entry.sha256, destination.clone())
                .await,
            Err(Error::InvalidCopyRelink(message)) if message.contains("saved bytes")
        ));
        assert_eq!(
            library.snapshot().await.unwrap().entries[0].availability,
            crate::Availability::Missing
        );

        fs::remove_file(&destination).unwrap();
        fs::rename(parked, &destination).unwrap();
        let relink = library
            .relink_cartridge(&entry.id, &entry.sha256, destination)
            .await
            .unwrap();
        assert_eq!(relink.copy_id, entry.id);
        let (observed, bytes) = library
            .read_psp_homebrew(&entry.id, Some(&entry.sha256))
            .await
            .unwrap();
        assert_eq!(bytes, pbp);
        assert_eq!(
            observed.content.archive_sha256.as_deref(),
            Some(entry.sha256.as_str())
        );
        assert!(!original.exists());
    }

    #[tokio::test]
    async fn a_rescan_does_not_make_a_stale_homebrew_selection_current() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        fs::create_dir(&games).unwrap();
        let mut cartridge = homebrew_pbp().to_vec();
        let game = games.join("homebrew.pbp");
        fs::write(&game, &cartridge).unwrap();
        let library = Library::open(temp.path().join("workspace/library.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let selected = library.snapshot().await.unwrap().entries.remove(0);
        let inspection = library
            .inspect_selected_psp_homebrew(&selected.id, &selected.sha256)
            .await
            .unwrap();
        assert_eq!(inspection.sha256, selected.sha256);

        cartridge.extend_from_slice(&[0, 1]);
        cartridge[36..40].copy_from_slice(&94_u32.to_le_bytes());
        fs::write(&game, &cartridge).unwrap();
        library.scan(&games).await.unwrap();
        let current = library.inspect_psp_homebrew(&selected.id).await.unwrap();
        assert_ne!(current.sha256, selected.sha256);
        assert!(matches!(
            library
                .inspect_selected_psp_homebrew(&selected.id, &selected.sha256)
                .await,
            Err(Error::LibraryChanged)
        ));
        assert_eq!(fs::read(game).unwrap(), cartridge);
    }

    #[tokio::test]
    async fn an_android_psp_check_records_only_the_completed_current_package() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path().join("library.sqlite3"))
            .await
            .unwrap();
        let tree = DocumentTree::new("com.example.documents", &[1]).unwrap();
        let id = [2];
        let bytes = homebrew_pbp();
        let inventory = || {
            [AndroidInventoryFile {
                document_id: id.to_vec(),
                display_name: "Homebrew.PBP".into(),
                declared_size: Some(bytes.len() as u64),
            }]
        };
        let root = library
            .publish_android_tree_inventory(&tree, None, temp.path(), inventory().map(Ok))
            .await
            .unwrap();
        let current_revision = || async {
            library
                .android_psp_homebrew_address(&root, &id)
                .await
                .unwrap()
                .unwrap()
                .1
        };
        let verify = |revision, data| {
            library.prepare_android_psp_homebrew_check(&root, &id, revision, Cursor::new(data))
        };
        let original_revision = current_revision().await;
        let stale = verify(original_revision, bytes).await.unwrap();
        let mut changed = inventory();
        changed[0].display_name = "Renamed.PBP".into();
        library
            .publish_android_tree_inventory(&tree, None, temp.path(), changed.map(Ok))
            .await
            .unwrap();
        assert!(matches!(
            stale.complete().await.unwrap(),
            AndroidPspHomebrewCheck::CopyChanged
        ));

        let held_descriptor = verify(original_revision, bytes).await.unwrap();
        assert!(matches!(
            held_descriptor.complete().await.unwrap(),
            AndroidPspHomebrewCheck::CopyChanged
        ));

        let revision = current_revision().await;
        let mut invalid = bytes;
        invalid[40] = 0;
        let failed = verify(revision, invalid)
            .await
            .unwrap()
            .complete()
            .await
            .unwrap();
        assert!(matches!(
            failed,
            AndroidPspHomebrewCheck::UnsupportedPackage
        ));
        let selected_sha256 = hex::encode(Sha256::digest(bytes));
        let copy = verify(revision, bytes)
            .await
            .unwrap()
            .export_bytes(&selected_sha256)
            .await
            .unwrap();
        assert_eq!(copy.as_deref(), Some(bytes.as_slice()));

        let mut replacement = bytes;
        replacement[51] = 1; // Change an unused ELF identification padding byte.
        assert!(matches!(
            verify(revision, replacement)
                .await
                .unwrap()
                .export_bytes(&selected_sha256)
                .await,
            Err(Error::LibraryChanged)
        ));
        let export_before_recheck = verify(revision, bytes).await.unwrap();
        drop(verify(revision, bytes).await.unwrap());
        let count =
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM provider_document_observations")
                .fetch_one(&library.pool)
                .await
                .unwrap();
        assert_eq!(count, 0);

        let older = verify(revision, bytes).await.unwrap();
        let latest = verify(revision, replacement).await.unwrap();
        let AndroidPspHomebrewCheck::Verified {
            copy_id,
            sha256,
            size_bytes,
        } = latest.complete().await.unwrap()
        else {
            panic!("Expected a valid retained homebrew package");
        };
        assert_eq!(sha256, hex::encode(Sha256::digest(replacement)));
        assert_eq!(size_bytes, 92);
        assert!(matches!(
            older.complete().await.unwrap(),
            AndroidPspHomebrewCheck::CopyChanged
        ));
        assert!(matches!(
            export_before_recheck.export_bytes(&selected_sha256).await,
            Err(Error::LibraryChanged)
        ));
        let stored =
            sqlx::query_scalar::<_, String>("SELECT sha256 FROM provider_document_observations")
                .fetch_one(&library.pool)
                .await
                .unwrap();
        assert_eq!(stored, sha256);

        let AndroidPspHomebrewCheck::Verified {
            copy_id: repeated, ..
        } = verify(current_revision().await, replacement)
            .await
            .unwrap()
            .complete()
            .await
            .unwrap()
        else {
            panic!("Expected the same retained homebrew package");
        };
        assert_eq!(copy_id, repeated);
    }
}

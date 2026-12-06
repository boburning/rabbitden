use super::{
    RaPatchListing, RaPatchReference, RaSupportedFileSource, RaSupportedFiles, invalid,
    is_rapatches_archive, normalize_ra_hash, rapatches_archive_path, supported_files_in,
};
use crate::{
    Error, Library, Result,
    backup::{StagedOutput, available_destination, file_error},
    store::{
        ra_catalog::{RaCatalogSourceKind, source_url as public_listing_url},
        ra_identity::{MAX_BPS_PATCH_BYTES, patch_archive_format, selected_listing},
    },
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::SqliteConnection;
use std::{
    future::Future,
    io::{self, Write},
    path::{Path, PathBuf},
};
use zeroize::Zeroizing;

pub use crate::ra_web_api::RaPatchTransferFailure;

#[derive(Debug, Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RaPatchDownload {
    NoQualifiedReference,
    InvalidOutputExtension { expected: &'static str },
    OutputExists { output: PathBuf },
    UnsupportedArchive,
    DownloadFailed { reason: RaPatchTransferFailure },
    Downloaded { archive: Box<RaPatchArchiveReceipt> },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPatchArchiveReceipt {
    pub patch_format: &'static str,
    pub source: RaSupportedFileSource,
    pub target_ra_hash: String,
    pub download_url: String,
    pub output: PathBuf,
    pub archive_sha256: String,
    pub archive_bytes: usize,
    pub directory_sync_error: Option<String>,
}

pub(in crate::store) struct CatalogPatchReference {
    pub source: RaSupportedFileSource,
    pub listing: RaPatchListing,
    pub target_ra_hash: String,
    pub download_url: String,
    pub extension: &'static str,
}

struct PatchRoutes {
    source: RaSupportedFileSource,
    listing: RaPatchListing,
    archives: Vec<(String, String)>,
}

impl From<RaSupportedFiles> for PatchRoutes {
    fn from(catalog: RaSupportedFiles) -> Self {
        let archives = catalog
            .files
            .into_iter()
            .filter_map(|file| match file.patch {
                RaPatchReference::Rapatches { archive_url } => Some((file.ra_hash, archive_url)),
                _ => None,
            })
            .collect();
        Self {
            source: catalog.source,
            listing: RaPatchListing::SupportedGameFiles,
            archives,
        }
    }
}

pub(in crate::store) enum CatalogPatchSelection {
    None,
    Single(CatalogPatchReference),
    Multiple(Vec<String>),
    Unverified(Vec<String>),
}

impl Library {
    pub(in crate::store) async fn fetch_patch_archive(
        &self,
        url: String,
    ) -> std::result::Result<Zeroizing<Vec<u8>>, RaPatchTransferFailure> {
        self.ra_public_http.get(&url, MAX_BPS_PATCH_BYTES).await
    }

    /// Save a BPS or IPS archive named by one imported Supported Game Files record.
    pub async fn download_ra_patch(
        &self,
        game_id: u32,
        target_ra_hash: &str,
        output: &Path,
    ) -> Result<RaPatchDownload> {
        self.download_ra_patch_with(game_id, target_ra_hash, output, |url| {
            self.fetch_patch_archive(url)
        })
        .await
    }

    async fn catalog_patch_reference(
        &self,
        game_id: u32,
        target_ra_hash: &str,
    ) -> Result<Option<CatalogPatchReference>> {
        let mut target_ra_hash = target_ra_hash.to_owned();
        if !normalize_ra_hash(&mut target_ra_hash) {
            return Err(invalid("Expected a 32-digit RetroAchievements hash"));
        }
        Ok(self
            .ra_supported_files(game_id)
            .await?
            .and_then(|catalog| select_reference(catalog.into(), target_ra_hash)))
    }

    pub(in crate::store) async fn preparation_patch_reference(
        &self,
        system_id: u32,
        game_id: u32,
        target_ra_hash: &str,
    ) -> Result<Option<CatalogPatchReference>> {
        let mut read = self.pool.begin().await?;
        let reference =
            preparation_patch_reference_in(&mut read, system_id, game_id, target_ra_hash).await?;
        read.commit().await?;
        Ok(reference)
    }

    pub(in crate::store) async fn discover_catalog_patch(
        &self,
        system_id: u32,
        page_game_id: u32,
    ) -> Result<CatalogPatchSelection> {
        let mut read = self.pool.begin().await?;
        let selection = discover_catalog_patch_in(&mut read, system_id, page_game_id).await?;
        read.commit().await?;
        Ok(selection)
    }

    async fn download_ra_patch_with<F>(
        &self,
        game_id: u32,
        target_ra_hash: &str,
        output: &Path,
        fetch: impl FnOnce(String) -> F,
    ) -> Result<RaPatchDownload>
    where
        F: Future<Output = std::result::Result<Zeroizing<Vec<u8>>, RaPatchTransferFailure>>,
    {
        let Some(CatalogPatchReference {
            source,
            target_ra_hash,
            download_url,
            extension,
            ..
        }) = self
            .catalog_patch_reference(game_id, target_ra_hash)
            .await?
        else {
            return Ok(RaPatchDownload::NoQualifiedReference);
        };
        if !output
            .extension()
            .is_some_and(|suffix| suffix.eq_ignore_ascii_case(extension))
        {
            return Ok(RaPatchDownload::InvalidOutputExtension {
                expected: extension,
            });
        }
        let requested = output.to_owned();
        let output = match tokio::task::spawn_blocking(move || {
            receipt_path(&requested)?;
            let path = available_destination(&requested)?;
            receipt_path(&path)?;
            Ok::<_, Error>(path)
        })
        .await?
        {
            Ok(output) => output,
            Err(Error::BackupDestinationInUse(output)) => return occupied(output),
            Err(error) => return Err(error),
        };

        let bytes = match fetch(download_url.clone()).await {
            Ok(bytes) => bytes,
            Err(reason) => return Ok(RaPatchDownload::DownloadFailed { reason }),
        };
        tokio::task::spawn_blocking(move || {
            let Some(patch_format) = patch_archive_format(&bytes, extension) else {
                return Ok(RaPatchDownload::UnsupportedArchive);
            };
            let parent = output.parent().ok_or_else(|| {
                file_error(
                    &output,
                    io::Error::other("Choose a file in an existing folder"),
                )
            })?;
            let staged = StagedOutput::new(parent)?;
            staged
                .file()
                .write_all(&bytes)
                .map_err(|error| file_error(&output, error))?;
            let directory_error = match staged.publish_with_directory_sync(&output) {
                Ok(error) => error,
                Err(Error::BackupDestinationInUse(output)) => return occupied(output),
                Err(error) => return Err(error),
            };
            Ok(RaPatchDownload::Downloaded {
                archive: Box::new(RaPatchArchiveReceipt {
                    patch_format,
                    source,
                    target_ra_hash,
                    download_url,
                    output,
                    archive_sha256: hex::encode(Sha256::digest(bytes.as_slice())),
                    archive_bytes: bytes.len(),
                    directory_sync_error: directory_error.map(|error| error.to_string()),
                }),
            })
        })
        .await?
    }
}

pub(in crate::store) async fn preparation_patch_reference_in(
    read: &mut SqliteConnection,
    system_id: u32,
    game_id: u32,
    target_ra_hash: &str,
) -> Result<Option<CatalogPatchReference>> {
    let mut target_ra_hash = target_ra_hash.to_owned();
    if !normalize_ra_hash(&mut target_ra_hash) {
        return Err(invalid("Expected a 32-digit RetroAchievements hash"));
    }
    Ok(preparation_patch_routes(read, system_id, game_id)
        .await?
        .and_then(|routes| select_reference(routes, target_ra_hash)))
}

pub(in crate::store) async fn discover_catalog_patch_in(
    read: &mut SqliteConnection,
    system_id: u32,
    page_game_id: u32,
) -> Result<CatalogPatchSelection> {
    let Some(routes) = preparation_patch_routes(read, system_id, page_game_id).await? else {
        return Ok(CatalogPatchSelection::None);
    };
    let references = routes
        .archives
        .into_iter()
        .filter_map(|(ra_hash, archive_url)| {
            let mut hash = ra_hash.clone();
            if !normalize_ra_hash(&mut hash) || hash != ra_hash {
                return None;
            }
            let (url, extension) = download_reference(&archive_url)?;
            Some((hash, url, extension))
        });
    let mut matched = Vec::new();
    let mut unverified = Vec::new();
    for (hash, url, extension) in references {
        if selected_listing(read, system_id, page_game_id, &hash)
            .await?
            .is_some()
        {
            matched.push((hash, url, extension));
        } else {
            unverified.push(hash);
        }
    }
    let Some((target_ra_hash, download_url, extension)) = matched.pop() else {
        return Ok(if unverified.is_empty() {
            CatalogPatchSelection::None
        } else {
            CatalogPatchSelection::Unverified(unverified)
        });
    };
    if !matched.is_empty() {
        let mut targets: Vec<_> = matched.into_iter().map(|(hash, _, _)| hash).collect();
        targets.push(target_ra_hash);
        return Ok(CatalogPatchSelection::Multiple(targets));
    }
    Ok(CatalogPatchSelection::Single(CatalogPatchReference {
        source: routes.source,
        listing: routes.listing,
        target_ra_hash,
        download_url,
        extension,
    }))
}

async fn preparation_patch_routes(
    read: &mut SqliteConnection,
    system_id: u32,
    game_id: u32,
) -> Result<Option<PatchRoutes>> {
    if let Some(catalog) = supported_files_in(read, game_id).await? {
        return Ok(Some(catalog.into()));
    }

    let system = i64::from(system_id);
    let game = i64::from(game_id);
    let rows = sqlx::query!(
        "SELECT c.captured_at, c.capture_sha256, h.ra_hash, h.patch_url AS \"patch_url!\"
         FROM ra_catalog_hashes h JOIN ra_catalog_captures c USING (system_id, page_game_id)
         WHERE h.system_id = ? AND h.page_game_id = ? AND h.patch_url IS NOT NULL
         ORDER BY h.ra_hash LIMIT 1025",
        system,
        game,
    )
    .fetch_all(read)
    .await?;
    if rows.len() > 1024 {
        return Err(Error::InvalidStoredValue(
            "Public patch capture exceeded its hash bound".into(),
        ));
    }
    let Some(first) = rows.first() else {
        return Ok(None);
    };
    let source = RaSupportedFileSource {
        game_id,
        source_url: public_listing_url(game),
        captured_at: first.captured_at.clone(),
        capture_sha256: first.capture_sha256.clone(),
        source_kind: RaCatalogSourceKind::OfflineCapture,
    };
    let archives = rows
        .into_iter()
        .map(|row| (row.ra_hash, row.patch_url))
        .collect();
    Ok(Some(PatchRoutes {
        source,
        listing: RaPatchListing::SupportedGameHashes,
        archives,
    }))
}

pub(in crate::store) async fn catalog_patch_reference_is_current(
    read: &mut SqliteConnection,
    system_id: u32,
    game_id: u32,
    target_ra_hash: &str,
    capture_sha256: &str,
    download_url: &str,
) -> Result<bool> {
    Ok(preparation_patch_routes(read, system_id, game_id)
        .await?
        .and_then(|routes| select_reference(routes, target_ra_hash.to_owned()))
        .is_some_and(|reference| {
            reference.source.capture_sha256 == capture_sha256
                && reference.download_url == download_url
        }))
}

fn select_reference(routes: PatchRoutes, target_ra_hash: String) -> Option<CatalogPatchReference> {
    let (_, archive_url) = routes
        .archives
        .into_iter()
        .find(|(hash, _)| *hash == target_ra_hash)?;
    let (download_url, extension) = download_reference(&archive_url)?;
    Some(CatalogPatchReference {
        source: routes.source,
        listing: routes.listing,
        target_ra_hash,
        download_url,
        extension,
    })
}

fn download_reference(url: &str) -> Option<(String, &'static str)> {
    if !is_rapatches_archive(url) {
        return None;
    }
    let path = rapatches_archive_path(url)?;
    let extension = if path.ends_with(".zip") { "zip" } else { "7z" };
    Some((
        format!("https://raw.githubusercontent.com/RetroAchievements/RAPatches/main/{path}"),
        extension,
    ))
}

fn receipt_path(path: &Path) -> Result<()> {
    if path.to_str().is_none() {
        return Err(file_error(
            path,
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "The download path must be representable in its JSON receipt",
            ),
        ));
    }
    Ok(())
}

fn occupied(output: PathBuf) -> Result<RaPatchDownload> {
    receipt_path(&output)?;
    Ok(RaPatchDownload::OutputExists { output })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ra_web_api::{RaPublicClient, loopback_archive_exchange};
    use std::{fs, io::Cursor};

    const HASH: &str = "00112233445566778899aabbccddeeff";
    const PATH: &str = "/RetroAchievements/RAPatches/main/NES/Sample%20Patch.zip";
    const DOWNLOAD_URL: &str =
        "https://raw.githubusercontent.com/RetroAchievements/RAPatches/main/NES/Sample%20Patch.zip";
    // One-byte BPS target-read patch from A to B, with all three CRCs.
    const BPS: &[u8] = b"BPS1\x81\x81\x80\x81B\x8b\x9e\xd9\xd3\x31\xcf\xd0\x4a\xf4\xbb\xba\xa6";

    const IPS: &[u8] = b"PATCH\x00\x00\x01\x00\x01BEOF";

    fn zip_patches(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, bytes) in entries {
            writer
                .start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    #[tokio::test]
    async fn downloads_only_a_listed_patch_archive_and_preserves_existing_output() {
        let work = tempfile::tempdir().unwrap();
        let library = Library::open(work.path().join("library.sqlite3"))
            .await
            .unwrap();
        let listing = work.path().join("listing.json");
        let capture = serde_json::json!({
            "formatVersion": 1, "gameId": 99,
            "sourceUrl": "https://retroachievements.org/API/API_GetGameHashes.php?i=99",
            "statusCode": 200, "receivedCount": 1, "capturedAt": "2026-01-01T00:00:00Z",
            "response": { "Results": [{
                "MD5": HASH, "Name": "Synthetic fixture", "Labels": [],
                "PatchUrl": "https://github.com/RetroAchievements/RAPatches/raw/refs/heads/main/NES/Sample%20Patch.zip"
            }] },
        });
        fs::write(&listing, serde_json::to_vec(&capture).unwrap()).unwrap();
        let imported = library.import_ra_supported_files(&listing).await.unwrap();

        let output = work.path().join("archive.zip");
        for (game_id, hash) in [(100, HASH), (99, "ffffffffffffffffffffffffffffffff")] {
            assert!(matches!(
                library
                    .download_ra_patch_with(game_id, hash, &output, |_| async {
                        panic!("An unlisted reference started a request")
                    })
                    .await
                    .unwrap(),
                RaPatchDownload::NoQualifiedReference
            ));
        }
        assert!(matches!(
            library
                .download_ra_patch_with(99, HASH, &output, |_| async {
                    Ok(Zeroizing::new(b"not a ZIP".to_vec()))
                })
                .await
                .unwrap(),
            RaPatchDownload::UnsupportedArchive
        ));
        assert!(!output.exists());
        assert!(matches!(
            library
                .download_ra_patch_with(99, HASH, &output, |_| async {
                    Err(RaPatchTransferFailure::NotFound)
                })
                .await
                .unwrap(),
            RaPatchDownload::DownloadFailed {
                reason: RaPatchTransferFailure::NotFound
            }
        ));
        assert!(!output.exists());

        let bytes = zip_patches(&[("nested/fixture.bps", BPS)]);
        let headers = format!("Content-Length: {}\r\n", bytes.len());
        let client = RaPublicClient::loopback_fixture_client().unwrap();
        let downloaded = library
            .download_ra_patch_with(99, &HASH.to_uppercase(), &output, |url| {
                assert_eq!(url, DOWNLOAD_URL);
                loopback_archive_exchange(PATH, "200 OK", &headers, &bytes, |base| {
                    let url = format!("{base}{PATH}");
                    let client = &client;
                    async move { client.get(&url, MAX_BPS_PATCH_BYTES).await }
                })
            })
            .await
            .unwrap();
        let RaPatchDownload::Downloaded { archive } = downloaded else {
            panic!("Expected a downloaded archive");
        };
        assert_eq!(
            archive.source.capture_sha256,
            imported.source.capture_sha256
        );
        assert_eq!(archive.target_ra_hash, HASH);
        assert_eq!(archive.patch_format, "bps");
        assert_eq!(archive.archive_sha256, hex::encode(Sha256::digest(&bytes)));
        assert_eq!(fs::read(&output).unwrap(), bytes);
        assert!(matches!(
            library
                .download_ra_patch_with(99, HASH, &output, |_| async {
                    panic!("An occupied destination started a request")
                })
                .await
                .unwrap(),
            RaPatchDownload::OutputExists { .. }
        ));
        assert_eq!(fs::read(&output).unwrap(), bytes);

        let ips_output = work.path().join("ips.zip");
        for rejected in [
            zip_patches(&[("mislabelled.bps", IPS)]),
            zip_patches(&[("valid.IPS", IPS), ("other.bps", BPS)]),
        ] {
            assert!(matches!(
                library
                    .download_ra_patch_with(99, HASH, &ips_output, |_| async {
                        Ok(Zeroizing::new(rejected))
                    })
                    .await
                    .unwrap(),
                RaPatchDownload::UnsupportedArchive
            ));
            assert!(!ips_output.exists());
        }

        let ips_bytes = zip_patches(&[("nested/valid.IPS", IPS), ("README.txt", b"fixture")]);
        let downloaded = library
            .download_ra_patch_with(99, HASH, &ips_output, |_| async {
                Ok(Zeroizing::new(ips_bytes.clone()))
            })
            .await
            .unwrap();
        let RaPatchDownload::Downloaded { archive } = downloaded else {
            panic!("Expected a downloaded IPS archive");
        };
        assert_eq!(archive.patch_format, "ips");
        assert_eq!(fs::read(&ips_output).unwrap(), ips_bytes);
    }

    #[test]
    fn checks_that_a_7z_reference_has_a_7z_body() {
        use sevenz_rust2::{ArchiveEntry, ArchiveWriter};

        let mut archive = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
        archive
            .push_archive_entry(ArchiveEntry::new_file("fixture.bps"), Some(BPS))
            .unwrap();
        let bytes = archive.finish().unwrap().into_inner();
        assert_eq!(patch_archive_format(&bytes, "7z"), Some("bps"));
        assert_eq!(patch_archive_format(&bytes, "zip"), None);
    }

    #[tokio::test]
    async fn public_archive_transport_refuses_redirects_and_oversized_bodies() {
        let client = RaPublicClient::loopback_fixture_client().unwrap();
        for (status, headers, body, expected) in [
            (
                "302 Found",
                "Location: https://example.org/not-a-patch\r\n",
                "",
                RaPatchTransferFailure::Unavailable,
            ),
            (
                "404 Not Found",
                "Content-Length: 0\r\n",
                "",
                RaPatchTransferFailure::NotFound,
            ),
            (
                "200 OK",
                "Content-Length: 5\r\n",
                "12345",
                RaPatchTransferFailure::TooLarge,
            ),
            (
                "200 OK",
                "Transfer-Encoding: chunked\r\n",
                "3\r\n123\r\n2\r\n45\r\n0\r\n\r\n",
                RaPatchTransferFailure::TooLarge,
            ),
        ] {
            let error = loopback_archive_exchange(PATH, status, headers, body.as_bytes(), |base| {
                let url = format!("{base}{PATH}");
                let client = &client;
                async move { client.get(&url, 4).await }
            })
            .await
            .unwrap_err();
            assert_eq!(error, expected);
        }
    }
}

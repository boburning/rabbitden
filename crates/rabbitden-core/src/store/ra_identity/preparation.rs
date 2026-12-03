use super::{
    DesktopCartridge, ProbeSource, RaHashStatus, archive, probe_source, ra_catalog,
    read_cartridge_source, rejected_cartridge,
};
use crate::{
    Error, Library, RaListingMatch, Result,
    backup::{StagedOutput, available_destination, file_error},
};
use rabbitden_rcheevos::VERSION;
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::SqliteConnection;
use std::{
    io::{self, Read, Seek, Write},
    path::{Path, PathBuf},
};

#[derive(Debug, Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RaPreparation {
    CopyRejected { reason: RaHashStatus },
    ListingUnverified { ra_hash: String },
    InvalidOutputExtension { expected: &'static str },
    OutputExists { output: PathBuf },
    Prepared { copy: Box<RaPreparedCopy> },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPreparedCopy {
    pub copy_id: String,
    pub system_id: u32,
    pub source_sha256: String,
    pub output: PathBuf,
    pub output_sha256: String,
    pub output_bytes: usize,
    pub directory_sync_error: Option<String>,
    pub ra_hash: String,
    pub engine_version: &'static str,
    pub listing: RaListingMatch,
}

struct VerifiedImage {
    bytes: Vec<u8>,
    ra_hash: String,
}

impl Library {
    /// Prepare a separate raw cartridge from a locally verified, listed copy.
    pub async fn prepare_ra_copy(
        &self,
        copy_id: &str,
        system_id: u32,
        page_game_id: u32,
        output: &Path,
    ) -> Result<RaPreparation> {
        let library = self.clone();
        let copy_id = copy_id.to_owned();
        let output = output.to_owned();
        // Keep the publication guard with the operation if the caller stops waiting.
        tokio::spawn(async move {
            library
                .prepare_listed_cartridge(copy_id, system_id, page_game_id, output)
                .await
        })
        .await?
    }

    async fn prepare_listed_cartridge(
        &self,
        copy_id: String,
        system_id: u32,
        page_game_id: u32,
        output: PathBuf,
    ) -> Result<RaPreparation> {
        let mut read = self.pool.acquire().await?;
        let Some(source) = probe_source(&mut read, &copy_id).await? else {
            return Ok(rejected(RaHashStatus::CopyUnavailable));
        };
        if source.availability != "present" {
            return Ok(rejected(RaHashStatus::CopyUnavailable));
        }
        let Some(cartridge) = DesktopCartridge::for_system(system_id) else {
            return Ok(rejected(RaHashStatus::UnsupportedSystem));
        };
        let expected = cartridge.extension();
        if !output
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case(expected))
        {
            return Ok(RaPreparation::InvalidOutputExtension { expected });
        }
        require_serializable_path(&output)?;
        drop(read);

        let (source, verified) = tokio::task::spawn_blocking(move || {
            let verified = verified_image(&source, cartridge)?;
            Ok::<_, Error>((source, verified))
        })
        .await??;
        let VerifiedImage { bytes, ra_hash } = match verified {
            Ok(verified) => verified,
            Err(reason) => return Ok(rejected(reason)),
        };

        let mut read = self.pool.acquire().await?;
        if selected_listing(&mut read, system_id, page_game_id, &ra_hash)
            .await?
            .is_none()
        {
            return Ok(RaPreparation::ListingUnverified { ra_hash });
        }
        drop(read);

        let output_bytes = bytes.len();
        let staged = tokio::task::spawn_blocking(move || stage_image(&output, &bytes)).await?;
        let (staged, output, output_sha256) = match staged {
            Ok(staged) => staged,
            Err(Error::BackupDestinationInUse(output)) => {
                require_serializable_path(&output)?;
                return Ok(RaPreparation::OutputExists { output });
            }
            Err(error) => return Err(error),
        };
        let mut guard = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        if probe_source(&mut guard, &copy_id).await?.as_ref() != Some(&source) {
            return Ok(rejected(RaHashStatus::CopyChanged));
        }
        let Some(listing) = selected_listing(&mut guard, system_id, page_game_id, &ra_hash).await?
        else {
            return Ok(RaPreparation::ListingUnverified { ra_hash });
        };
        let publication = tokio::task::spawn_blocking(move || {
            let publication = staged.publish_with_directory_sync(&output);
            (output, publication)
        })
        .await?;
        drop(guard);
        let (output, publication) = publication;
        match publication {
            Ok(directory_error) => Ok(RaPreparation::Prepared {
                copy: Box::new(RaPreparedCopy {
                    copy_id,
                    system_id,
                    source_sha256: source.sha256,
                    output,
                    output_sha256,
                    output_bytes,
                    directory_sync_error: directory_error.map(|error| error.to_string()),
                    ra_hash,
                    engine_version: VERSION,
                    listing,
                }),
            }),
            Err(Error::BackupDestinationInUse(output)) => {
                Ok(RaPreparation::OutputExists { output })
            }
            Err(error) => Err(error),
        }
    }
}

fn rejected(reason: RaHashStatus) -> RaPreparation {
    RaPreparation::CopyRejected { reason }
}

fn verified_image(
    source: &ProbeSource,
    cartridge: DesktopCartridge,
) -> Result<std::result::Result<VerifiedImage, RaHashStatus>> {
    let bytes = match read_cartridge_source(source)? {
        Ok(bytes) => bytes,
        Err(reason) => return Ok(Err(reason)),
    };
    let verified = (|| {
        let image = archive::image(cartridge, &bytes)?;
        let ra_hash = cartridge.hash(&image)?;
        Ok(VerifiedImage {
            bytes: image.into_owned(),
            ra_hash,
        })
    })();
    Ok(verified.map_err(rejected_cartridge))
}

async fn selected_listing(
    read: &mut SqliteConnection,
    system_id: u32,
    page_game_id: u32,
    ra_hash: &str,
) -> Result<Option<RaListingMatch>> {
    let mut candidates = ra_catalog::matches(read, i64::from(system_id), ra_hash).await?;
    Ok(candidates
        .pop()
        .filter(|listing| candidates.is_empty() && listing.page_game_id == page_game_id))
}

fn stage_image(output: &Path, image: &[u8]) -> Result<(StagedOutput, PathBuf, String)> {
    let output = available_destination(output)?;
    require_serializable_path(&output)?;
    let parent = output.parent().ok_or_else(|| {
        file_error(
            &output,
            io::Error::other("The output needs a parent folder"),
        )
    })?;
    let staged = StagedOutput::new(parent)?;
    let mut file = staged.file();
    file.write_all(image)
        .and_then(|()| file.rewind())
        .map_err(|error| file_error(&output, error))?;
    let mut checked = Vec::with_capacity(image.len());
    file.take(image.len() as u64 + 1)
        .read_to_end(&mut checked)
        .map_err(|error| file_error(&output, error))?;
    if checked != image {
        return Err(file_error(
            &output,
            io::Error::other("The staged cartridge differs from the verified image"),
        ));
    }
    Ok((staged, output, hex::encode(Sha256::digest(checked))))
}

fn require_serializable_path(path: &Path) -> Result<()> {
    if path.to_str().is_none() {
        return Err(file_error(
            path,
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "The prepared copy path must be representable in its JSON receipt",
            ),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::GzEncoder};
    use std::fs;

    #[tokio::test]
    async fn prepares_only_a_verified_listed_image_without_replacing_output() {
        const RA_HASH: &str = "ce338fe6899778aacfc28414f2d9498b";
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        fs::create_dir(&games).unwrap();
        let mut image = vec![0_u8; 16 + 16_384];
        image[..4].copy_from_slice(b"NES\x1a");
        image[4] = 1;
        let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(&image).unwrap();
        let archive = encoder.finish().unwrap();
        let source = games.join("game.gz");
        fs::write(&source, &archive).unwrap();
        let library = Library::open(temp.path().join("workspace/library.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let copy_id = library.snapshot().await.unwrap().entries[0].id.clone();
        let output = temp.path().join("prepared.nes");
        assert!(matches!(
            library
                .prepare_ra_copy(&copy_id, 7, 99, &output)
                .await
                .unwrap(),
            RaPreparation::ListingUnverified { .. }
        ));
        assert!(!output.exists());

        let capture = temp.path().join("listing.json");
        let mut listing = serde_json::json!({
            "formatVersion": 1,
            "systemId": 7,
            "pageGameId": 99,
            "sourceUrl": "https://retroachievements.org/game/99/hashes",
            "title": "Synthetic cartridge",
            "capturedAt": "2026-01-01T00:00:00Z",
            "listedHashCount": 1,
            "hashes": [{ "md5": RA_HASH, "labels": ["synthetic"] }]
        });
        fs::write(&capture, serde_json::to_vec(&listing).unwrap()).unwrap();
        library.import_ra_capture(&capture).await.unwrap();

        let (first, second) = tokio::join!(
            library.prepare_ra_copy(&copy_id, 7, 99, &output),
            library.prepare_ra_copy(&copy_id, 7, 99, &output)
        );
        let copied = match (first.unwrap(), second.unwrap()) {
            (RaPreparation::Prepared { copy }, RaPreparation::OutputExists { .. })
            | (RaPreparation::OutputExists { .. }, RaPreparation::Prepared { copy }) => copy,
            other => panic!("Expected one publication and one refusal: {other:?}"),
        };
        assert_eq!(copied.copy_id, copy_id);
        assert_eq!(copied.listing.page_game_id, 99);
        assert_eq!(copied.source_sha256, hex::encode(Sha256::digest(&archive)));
        assert_eq!(copied.output_sha256, hex::encode(Sha256::digest(&image)));
        assert_eq!(copied.ra_hash, RA_HASH);
        assert_eq!(fs::read(&output).unwrap(), image);
        assert_eq!(fs::read(&source).unwrap(), archive);

        #[cfg(unix)]
        {
            use std::os::unix::{ffi::OsStrExt, fs::symlink};

            let undecodable = std::ffi::OsStr::from_bytes(b"\xff.nes");
            let output = temp.path().join(undecodable);
            assert!(matches!(
                library.prepare_ra_copy(&copy_id, 7, 99, &output).await,
                Err(Error::Io { source, .. }) if source.kind() == io::ErrorKind::InvalidInput
            ));
            assert!(!output.exists());

            let directory = temp.path().join(undecodable);
            let alias = temp.path().join("output");
            fs::create_dir(&directory).unwrap();
            symlink(&directory, &alias).unwrap();
            assert!(matches!(
                library.prepare_ra_copy(&copy_id, 7, 99, &alias.join("raw.nes")).await,
                Err(Error::Io { source, .. }) if source.kind() == io::ErrorKind::InvalidInput
            ));
            assert!(!directory.join("raw.nes").exists());
        }

        let other_output = temp.path().join("other.nes");
        listing["pageGameId"] = 100.into();
        listing["sourceUrl"] = "https://retroachievements.org/game/100/hashes".into();
        fs::write(&capture, serde_json::to_vec(&listing).unwrap()).unwrap();
        library.import_ra_capture(&capture).await.unwrap();
        assert!(matches!(
            library
                .prepare_ra_copy(&copy_id, 7, 99, &other_output)
                .await
                .unwrap(),
            RaPreparation::ListingUnverified { .. }
        ));

        fs::write(&source, [archive.as_slice(), b"changed"].concat()).unwrap();
        assert!(matches!(
            library
                .prepare_ra_copy(&copy_id, 7, 99, &other_output)
                .await
                .unwrap(),
            RaPreparation::CopyRejected {
                reason: RaHashStatus::CopyChanged
            }
        ));
        assert!(!other_output.exists());
        assert_eq!(fs::read(&output).unwrap(), image);
    }
}

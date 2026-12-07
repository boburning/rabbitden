use super::{
    ParsedPreparationReceipt, RaPreparedCopyRecovery, RaPreparedCopyRecoveryInput,
    RaPreparedReceiptExport, RecordedPlacement, RecordedRecipe, invalid,
    write_prepared_copy_receipt,
};
use crate::{
    Availability, Error, Library, LibraryLocation, RaPreparation, RaPreparedCopyOpen, Result,
    schema, store::ra_public_set_routes::route_database_path,
};
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use std::path::{Path, PathBuf};

const PAGE_SIZE: usize = 12;

#[derive(Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaPreparedCopyHistoryCursor {
    recorded_at: String,
    output: String,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaPreparedCopyHistoryPage {
    pub copies: Vec<RaPreparedCopyHistoryItem>,
    pub next_before: Option<RaPreparedCopyHistoryCursor>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaPreparedCopyHistoryItem {
    pub output: String,
    pub relocated_output: Option<String>,
    pub listing_title: String,
    pub recorded_at: String,
    pub source_sha256: String,
    pub recovery: Option<RaPreparedCopyRecovery>,
}

/// Stored evidence for locating the output of one saved preparation.
#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaSavedPreparedCopyStatus {
    pub recorded_output: String,
    pub receipt_sha256: String,
    pub output_sha256: String,
    pub registered_copy: Option<RaSavedPreparedCopyRegistration>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaSavedPreparedCopyRegistration {
    pub copy_id: String,
    pub path: String,
    pub last_recorded_availability: Availability,
    pub stored_fingerprint_matches_receipt: bool,
    pub locate_extension: Option<String>,
}

#[derive(Deserialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaSavedPreparedRelink {
    pub source_copy_id: String,
    pub recorded_output: String,
    pub receipt_sha256: String,
    pub copy_id: String,
    pub output_sha256: String,
    pub registered_path: PathBuf,
}

struct HistoryRow {
    output_path: String,
    relocated_output: Option<String>,
    recorded_at: String,
    receipt_sha256: String,
    receipt_json: Vec<u8>,
}

impl HistoryRow {
    fn verify(&self, source_copy_id: &str) -> Result<ParsedPreparationReceipt> {
        ParsedPreparationReceipt::from_workspace_row(
            &self.receipt_json,
            source_copy_id,
            &self.output_path,
            &self.receipt_sha256,
        )
    }
}

impl Library {
    /// Read one page of preparation records for the chosen original copy.
    pub async fn prepared_copy_history(
        &self,
        source_copy_id: &str,
        before: Option<RaPreparedCopyHistoryCursor>,
    ) -> Result<RaPreparedCopyHistoryPage> {
        let mut read = self.pool.acquire().await?;
        let rows = read_prepared_copy_history(&mut read, source_copy_id, before).await?;
        drop(read);
        prepare_history_page(rows, source_copy_id).await
    }

    /// Verify and open the existing file for one saved preparation.
    pub async fn open_saved_prepared_copy(
        &self,
        source_copy_id: &str,
        source_sha256: &str,
        output: &str,
    ) -> Result<RaPreparedCopyOpen> {
        let Some(receipt) = self
            .saved_preparation_receipt(source_copy_id, output)
            .await?
        else {
            return Ok(RaPreparedCopyOpen::ReceiptNotRecorded);
        };
        self.open_parsed_preparation_receipt(receipt, source_copy_id, source_sha256)
            .await
    }

    /// Rebuild a missing copy from its saved receipt and exact recipe.
    pub async fn rebuild_saved_prepared_copy(
        &self,
        source_copy_id: &str,
        source_sha256: &str,
        output: &str,
        input: RaPreparedCopyRecoveryInput,
    ) -> Result<RaPreparation> {
        let receipt = self
            .saved_preparation_receipt(source_copy_id, output)
            .await?
            .ok_or_else(|| invalid("This preparation is no longer recorded in this workspace"))?;
        if receipt.copy.source_sha256 != source_sha256 {
            return Err(invalid("The selected source has changed"));
        }
        self.rebuild_parsed_prepared_copy(receipt, input).await
    }

    async fn saved_preparation_receipt(
        &self,
        source_copy_id: &str,
        output: &str,
    ) -> Result<Option<ParsedPreparationReceipt>> {
        let mut read = self.pool.acquire().await?;
        let Some(row) = read_preparation_receipt(&mut read, source_copy_id, output).await? else {
            return Ok(None);
        };
        drop(read);
        let copy_id = source_copy_id.to_owned();
        tokio::task::spawn_blocking(move || row.verify(&copy_id).map(Some)).await?
    }
}

pub(in crate::store) async fn check_prepared_relink(
    read: &mut SqliteConnection,
    review: &RaSavedPreparedRelink,
) -> Result<(RecordedPlacement, super::super::ProbeSource)> {
    let changed =
        || Error::InvalidCopyRelink("The prepared copy changed. Open it again in Library.");
    let row = read_preparation_receipt(read, &review.source_copy_id, &review.recorded_output)
        .await?
        .filter(|row| row.receipt_sha256 == review.receipt_sha256)
        .ok_or_else(changed)?;
    let source_copy_id = review.source_copy_id.clone();
    let receipt = tokio::task::spawn_blocking(move || row.verify(&source_copy_id)).await??;
    if receipt.copy.recorded.output_sha256 != review.output_sha256 {
        return Err(changed());
    }
    let placement = RecordedPlacement::find(
        read,
        &review.source_copy_id,
        &receipt.copy.output,
        &review.receipt_sha256,
    )
    .await?
    .filter(|placement| {
        placement.output_copy_id() == Some(review.copy_id.as_str())
            && placement.destination() == review.registered_path
    })
    .ok_or_else(changed)?;
    let source = super::super::probe_source(read, &review.source_copy_id)
        .await?
        .filter(|source| {
            source.availability == "present" && source.sha256 == receipt.copy.source_sha256
        })
        .ok_or(Error::LibraryChanged)?;
    Ok((placement, source))
}

impl LibraryLocation {
    /// Read saved preparation history without opening a workspace for updates.
    pub async fn prepared_copy_history(
        &self,
        source_copy_id: &str,
        before: Option<RaPreparedCopyHistoryCursor>,
    ) -> Result<RaPreparedCopyHistoryPage> {
        let database = route_database_path(self)?;
        let pool = schema::open_read_only(&database).await?;
        let mut read = pool.begin().await?;
        inspect_receipt_workspace(&mut read, &database).await?;
        let rows = read_prepared_copy_history(&mut read, source_copy_id, before).await?;
        read.commit().await?;
        prepare_history_page(rows, source_copy_id).await
    }

    /// Report the saved output and its registered copy from one read-only workspace snapshot.
    pub async fn saved_prepared_copy_status(
        &self,
        source_copy_id: &str,
        output: &str,
    ) -> Result<RaSavedPreparedCopyStatus> {
        let database = route_database_path(self)?;
        let pool = schema::open_read_only(&database).await?;
        let mut read = pool.begin().await?;
        inspect_receipt_workspace(&mut read, &database).await?;
        let row = read_preparation_receipt(&mut read, source_copy_id, output)
            .await?
            .ok_or_else(|| invalid("This preparation is no longer recorded in this workspace"))?;
        let registration = sqlx::query!(
            "SELECT entry.id, entry.path, entry.sha256, entry.availability
             FROM prepared_copy_receipts AS receipt
             JOIN library_entries AS entry ON entry.id = receipt.output_copy_id
             WHERE receipt.source_copy_id = ? AND receipt.output_path = ?",
            source_copy_id,
            output,
        )
        .fetch_optional(&mut *read)
        .await?;
        read.commit().await?;

        let copy_id = source_copy_id.to_owned();
        let receipt = tokio::task::spawn_blocking(move || row.verify(&copy_id)).await??;
        let output_sha256 = receipt.copy.recorded.output_sha256;
        let registered_copy = registration
            .map(|row| {
                let last_recorded_availability = match row.availability.as_str() {
                    "present" => Availability::Present,
                    "missing" => Availability::Missing,
                    state => {
                        return Err(Error::InvalidStoredValue(format!("availability {state}")));
                    }
                };
                Ok(RaSavedPreparedCopyRegistration {
                    copy_id: row.id,
                    locate_extension: crate::store::copy_relink::relink_extension(Path::new(
                        &row.path,
                    )),
                    path: row.path,
                    last_recorded_availability,
                    stored_fingerprint_matches_receipt: row.sha256 == output_sha256,
                })
            })
            .transpose()?;
        Ok(RaSavedPreparedCopyStatus {
            recorded_output: output.to_owned(),
            receipt_sha256: receipt.fingerprint,
            output_sha256,
            registered_copy,
        })
    }

    /// Export the unchanged saved receipt for the exact original copy and recorded output.
    pub async fn export_saved_prepared_copy_receipt(
        &self,
        source_copy_id: &str,
        output: &str,
        destination: &Path,
    ) -> Result<RaPreparedReceiptExport> {
        let database = route_database_path(self)?;
        let pool = schema::open_read_only(&database).await?;
        let mut read = pool.begin().await?;
        inspect_receipt_workspace(&mut read, &database).await?;
        let row = read_preparation_receipt(&mut read, source_copy_id, output)
            .await?
            .ok_or_else(|| invalid("This preparation is no longer recorded in this workspace"))?;
        read.commit().await?;
        let source_copy_id = source_copy_id.to_owned();
        let destination = destination.to_owned();
        tokio::task::spawn_blocking(move || {
            row.verify(&source_copy_id)?;
            write_prepared_copy_receipt(&row.receipt_json, &destination, &database)
        })
        .await?
    }
}

async fn inspect_receipt_workspace(read: &mut SqliteConnection, database: &Path) -> Result<()> {
    if !schema::inspect_workspace(read, database).await? {
        return Err(Error::InvalidWorkspaceSchema(
            "Open this workspace in RAbbitDen to update it before reading saved preparations.",
        ));
    }
    Ok(())
}

async fn read_prepared_copy_history(
    read: &mut SqliteConnection,
    source_copy_id: &str,
    before: Option<RaPreparedCopyHistoryCursor>,
) -> Result<Vec<HistoryRow>> {
    let limit = (PAGE_SIZE + 1) as i64;
    Ok(if let Some(before) = before {
        sqlx::query_as!(
            HistoryRow,
            r#"SELECT receipt.output_path, receipt.recorded_at, receipt.receipt_sha256,
                          receipt.receipt_json AS "receipt_json!", entry.path AS "relocated_output?"
                   FROM prepared_copy_receipts AS receipt
                   LEFT JOIN library_entries AS entry ON entry.id = receipt.output_copy_id
                   WHERE receipt.source_copy_id = ? AND receipt.receipt_json IS NOT NULL
                     AND (receipt.recorded_at, receipt.output_path) < (?, ?)
                   ORDER BY receipt.recorded_at DESC, receipt.output_path DESC LIMIT ?"#,
            source_copy_id,
            before.recorded_at,
            before.output,
            limit,
        )
        .fetch_all(&mut *read)
        .await?
    } else {
        sqlx::query_as!(
            HistoryRow,
            r#"SELECT receipt.output_path, receipt.recorded_at, receipt.receipt_sha256,
                          receipt.receipt_json AS "receipt_json!", entry.path AS "relocated_output?"
                   FROM prepared_copy_receipts AS receipt
                   LEFT JOIN library_entries AS entry ON entry.id = receipt.output_copy_id
                   WHERE receipt.source_copy_id = ? AND receipt.receipt_json IS NOT NULL
                   ORDER BY receipt.recorded_at DESC, receipt.output_path DESC LIMIT ?"#,
            source_copy_id,
            limit,
        )
        .fetch_all(&mut *read)
        .await?
    })
}

async fn prepare_history_page(
    rows: Vec<HistoryRow>,
    source_copy_id: &str,
) -> Result<RaPreparedCopyHistoryPage> {
    let source_copy_id = source_copy_id.to_owned();
    tokio::task::spawn_blocking(move || {
        let next_before = rows.get(PAGE_SIZE).map(|_| RaPreparedCopyHistoryCursor {
            recorded_at: rows[PAGE_SIZE - 1].recorded_at.clone(),
            output: rows[PAGE_SIZE - 1].output_path.clone(),
        });
        let copies = rows
            .into_iter()
            .take(PAGE_SIZE)
            .map(|row| {
                let receipt = row.verify(&source_copy_id)?;
                let recovery = receipt
                    .recorded_recipe()
                    .as_ref()
                    .map(RecordedRecipe::route);
                let relocated_output = row.relocated_output.filter(|path| path != &row.output_path);
                Ok(RaPreparedCopyHistoryItem {
                    output: row.output_path,
                    relocated_output,
                    listing_title: receipt.copy.listing.title,
                    recorded_at: row.recorded_at,
                    source_sha256: receipt.copy.source_sha256,
                    recovery,
                })
            })
            .collect::<Result<_>>()?;
        Ok(RaPreparedCopyHistoryPage {
            copies,
            next_before,
        })
    })
    .await?
}

async fn read_preparation_receipt(
    read: &mut SqliteConnection,
    source_copy_id: &str,
    output: &str,
) -> Result<Option<HistoryRow>> {
    Ok(sqlx::query_as!(
        HistoryRow,
        r#"SELECT receipt.output_path, receipt.recorded_at, receipt.receipt_sha256,
                      receipt.receipt_json AS "receipt_json!", entry.path AS "relocated_output?"
               FROM prepared_copy_receipts AS receipt
               LEFT JOIN library_entries AS entry ON entry.id = receipt.output_copy_id
               WHERE receipt.source_copy_id = ? AND receipt.output_path = ?
                 AND receipt.receipt_json IS NOT NULL"#,
        source_copy_id,
        output,
    )
    .fetch_optional(read)
    .await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RaPreparation;
    use std::{fs, path::Path};

    #[tokio::test]
    async fn pages_saved_receipts_and_reopens_only_the_selected_verified_output() {
        let temp = tempfile::tempdir().unwrap();
        let database = temp.path().join("library.sqlite3");
        let games = temp.path().join("games");
        fs::create_dir(&games).unwrap();
        let original = games.join("original.nes");
        let mut image = vec![0_u8; 16 + 16_384];
        image[..5].copy_from_slice(b"NES\x1a\x01");
        fs::write(&original, &image).unwrap();
        let save = games.join("original.srm");
        fs::write(&save, b"original save").unwrap();
        let library = Library::open(&database).await.unwrap();
        library.scan(&games).await.unwrap();
        let source = library
            .snapshot()
            .await
            .unwrap()
            .entries
            .into_iter()
            .find(|entry| entry.file_name == "original.nes")
            .unwrap();
        let capture_path = temp.path().join("listing.json");
        let mut listing = serde_json::json!({
            "formatVersion": 1, "systemId": 7, "pageGameId": 99, "listedHashCount": 1,
            "capturedAt": "2026-01-01T00:00:00Z", "title": "Synthetic NES cartridge",
            "sourceUrl": "https://retroachievements.org/game/99/hashes",
            "hashes": [{"md5": rabbitden_rcheevos::hash_ines(&image).unwrap(), "labels": []}]
        });
        fs::write(&capture_path, listing.to_string()).unwrap();
        let capture = library.import_ra_capture(&capture_path).await.unwrap();
        let before = library.library_overview().await.unwrap().revision;
        let mut outputs = Vec::new();
        for index in 0..=PAGE_SIZE {
            let output = games.join(format!("prepared-{index:02}.nes"));
            let RaPreparation::Prepared { copy } = library
                .prepare_reviewed_nes_copy(
                    &source.id,
                    source.sha256.clone(),
                    99,
                    capture.capture_sha256.clone(),
                    &output,
                )
                .await
                .unwrap()
            else {
                panic!("expected a saved preparation");
            };
            outputs.push(copy.output.to_str().unwrap().to_owned());
        }
        assert_ne!(library.library_overview().await.unwrap().revision, before);
        drop(library);

        let library = Library::open(&database).await.unwrap();
        let first = library
            .prepared_copy_history(&source.id, None)
            .await
            .unwrap();
        assert_eq!(first.copies.len(), PAGE_SIZE);
        let next = first.next_before.expect("an older page");
        let second = library
            .prepared_copy_history(&source.id, Some(next))
            .await
            .unwrap();
        assert_eq!(second.copies.len(), 1);
        assert!(second.next_before.is_none());
        let item = &second.copies[0];
        assert!(!first.copies.iter().any(|entry| entry.output == item.output));
        assert_eq!(item.source_sha256, source.sha256);
        assert_eq!(item.recovery, Some(RaPreparedCopyRecovery::FromOriginal));
        assert!(outputs.contains(&item.output));
        assert!(
            library
                .prepared_copy_history("another-source", None)
                .await
                .unwrap()
                .copies
                .is_empty()
        );

        let output_path = Path::new(&item.output);
        let revision = library.library_overview().await.unwrap().revision;
        let mut changed = image.clone();
        changed[120] = 41;
        fs::write(output_path, &changed).unwrap();
        let open = || library.open_saved_prepared_copy(&source.id, &source.sha256, &item.output);
        assert!(matches!(
            open().await.unwrap(),
            RaPreparedCopyOpen::OutputChanged
        ));
        assert_eq!(library.library_overview().await.unwrap().revision, revision);
        assert_eq!(fs::read(output_path).unwrap(), changed);
        fs::write(output_path, &image).unwrap();
        let RaPreparedCopyOpen::Opened { entry } = open().await.unwrap() else {
            panic!("expected the exact version to open from the saved preparation");
        };
        assert_eq!(entry.path, item.output);
        assert_ne!(entry.id, source.id);

        listing["capturedAt"] = "2026-01-02T00:00:00Z".into();
        fs::write(&capture_path, listing.to_string()).unwrap();
        let current = library.import_ra_capture(&capture_path).await.unwrap();
        assert_ne!(current.capture_sha256, capture.capture_sha256);
        let RaPreparedCopyOpen::Opened { entry: refreshed } = open().await.unwrap() else {
            panic!("expected the exact version to open after recapturing the same listing");
        };
        assert_eq!(refreshed.id, entry.id);

        fs::remove_file(output_path).unwrap();
        library.scan(&games).await.unwrap();
        assert!(matches!(
            open().await.unwrap(),
            RaPreparedCopyOpen::OutputMissing
        ));
        let missing = library.library_overview().await.unwrap().revision;
        assert!(matches!(
            library
                .rebuild_saved_prepared_copy(
                    &source.id,
                    &source.sha256,
                    &item.output,
                    RaPreparedCopyRecoveryInput::FromOriginal,
                )
                .await
                .unwrap(),
            RaPreparation::Prepared { .. }
        ));
        assert_eq!(fs::read(output_path).unwrap(), image);
        assert_eq!(library.library_overview().await.unwrap().revision, missing);
        let RaPreparedCopyOpen::Opened { entry: rebuilt } = open().await.unwrap() else {
            panic!("expected to reopen the rebuilt version");
        };
        assert_eq!(rebuilt.id, entry.id);

        let legacy_receipt: Vec<u8> = sqlx::query_scalar(
            "SELECT receipt_json FROM prepared_copy_receipts
             WHERE source_copy_id = ? AND output_path = ?",
        )
        .bind(&source.id)
        .bind(&item.output)
        .fetch_one(&library.pool)
        .await
        .unwrap();
        let receipt: serde_json::Value = serde_json::from_slice(&legacy_receipt).unwrap();
        assert_eq!(
            receipt["copy"]["listing"]["captureSha256"],
            capture.capture_sha256
        );
        sqlx::query(
            "UPDATE prepared_copy_receipts SET receipt_json = NULL, recorded_at = ''
             WHERE source_copy_id = ? AND output_path = ?",
        )
        .bind(&source.id)
        .bind(&item.output)
        .execute(&library.pool)
        .await
        .unwrap();
        assert!(matches!(
            open().await.unwrap(),
            RaPreparedCopyOpen::ReceiptNotRecorded
        ));
        let exported = temp.path().join("legacy-receipt.json");
        fs::write(&exported, legacy_receipt).unwrap();
        let open_export =
            || library.open_prepared_copy_receipt(&exported, &source.id, &source.sha256);
        let RaPreparedCopyOpen::Opened { entry: reopened } = open_export().await.unwrap() else {
            panic!("expected an older exported receipt to open its copy");
        };
        assert_eq!(reopened.id, entry.id);

        listing["capturedAt"] = "2026-01-03T00:00:00Z".into();
        listing["hashes"][0]["md5"] = "f".repeat(32).into();
        fs::write(&capture_path, listing.to_string()).unwrap();
        library.import_ra_capture(&capture_path).await.unwrap();
        let no_match = library.library_overview().await.unwrap().revision;
        assert!(matches!(
            open_export().await.unwrap(),
            RaPreparedCopyOpen::ListingChanged
        ));
        assert_eq!(library.library_overview().await.unwrap().revision, no_match);
        assert_eq!(fs::read(output_path).unwrap(), image);

        assert_eq!(fs::read(original).unwrap(), image);
        assert_eq!(fs::read(save).unwrap(), b"original save");
    }
}

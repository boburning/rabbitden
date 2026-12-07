use super::{ParsedPreparationReceipt, invalid};
use crate::{Error, RaPreparedCopyOpenRequest, Result, store::copy_relink::FileLocation};
use sqlx::SqliteConnection;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

/// The immutable receipt and its verified inventory copy, once one has been opened.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::store::ra_identity) struct RecordedPlacement {
    original: PathBuf,
    fingerprint: String,
    output_copy: Option<(String, PathBuf)>,
}

impl RecordedPlacement {
    pub(in crate::store::ra_identity) async fn find(
        read: &mut SqliteConnection,
        source_copy_id: &str,
        original: &Path,
        fingerprint: &str,
    ) -> Result<Option<Self>> {
        let original_text = stored_path(original)?;
        let Some(row) = sqlx::query!(
            r#"SELECT receipt.output_copy_id, entry.path AS "current_path?"
               FROM prepared_copy_receipts AS receipt
               LEFT JOIN library_entries AS entry ON entry.id = receipt.output_copy_id
               WHERE receipt.source_copy_id = ? AND receipt.output_path = ?
                 AND receipt.receipt_sha256 = ?"#,
            source_copy_id,
            original_text,
            fingerprint,
        )
        .fetch_optional(read)
        .await?
        else {
            return Ok(None);
        };
        let output_copy = row
            .output_copy_id
            .map(|id| {
                row.current_path
                    .map(|path| (id, PathBuf::from(path)))
                    .ok_or_else(|| invalid("The relocated prepared copy is no longer in Library"))
            })
            .transpose()?;
        Ok(Some(Self {
            original: original.to_owned(),
            fingerprint: fingerprint.to_owned(),
            output_copy,
        }))
    }

    pub(in crate::store::ra_identity) fn original(&self) -> &Path {
        &self.original
    }

    pub(in crate::store::ra_identity) fn destination(&self) -> &Path {
        self.output_copy
            .as_ref()
            .map_or(self.original.as_path(), |(_, path)| path.as_path())
    }

    pub(in crate::store::ra_identity) fn output_copy_id(&self) -> Option<&str> {
        self.output_copy.as_ref().map(|(id, _)| id.as_str())
    }

    pub(in crate::store::ra_identity) async fn require_current(
        &self,
        read: &mut SqliteConnection,
        source_copy_id: &str,
    ) -> Result<()> {
        match Self::find(read, source_copy_id, &self.original, &self.fingerprint).await? {
            Some(current) if current == *self => Ok(()),
            Some(_) => Err(invalid("The prepared copy moved. Open it again in Library")),
            None => Err(invalid(
                "Choose a preparation receipt recorded in this workspace",
            )),
        }
    }
}

fn stored_path(path: &Path) -> Result<&str> {
    path.to_str()
        .ok_or_else(|| Error::UnsupportedPath(path.to_owned()))
}

/// Bind a receipt when its output is verified and opened in Library.
pub(in crate::store::ra_identity) async fn bind_prepared_output(
    write: &mut SqliteConnection,
    request: &RaPreparedCopyOpenRequest,
    placement: Option<&RecordedPlacement>,
    copy_id: &str,
) -> Result<()> {
    let (original, fingerprint) = if let Some(placement) = placement {
        if placement.output_copy_id() == Some(copy_id) {
            return Ok(());
        }
        (
            stored_path(placement.original())?,
            placement.fingerprint.clone(),
        )
    } else {
        let path = stored_path(&request.output)?;
        let Some(row) = sqlx::query!(
            r#"SELECT receipt_sha256, receipt_json AS "receipt_json!"
               FROM prepared_copy_receipts
               WHERE source_copy_id = ? AND output_path = ? AND receipt_json IS NOT NULL"#,
            request.source_copy_id,
            path,
        )
        .fetch_optional(&mut *write)
        .await?
        else {
            return Ok(());
        };
        let saved = ParsedPreparationReceipt::parse(&row.receipt_json)?;
        if saved.fingerprint != row.receipt_sha256
            || saved.copy.into_open_request().as_ref() != Some(request)
        {
            return Err(invalid(
                "The saved preparation differs from this file check",
            ));
        }
        (path, row.receipt_sha256)
    };
    let updated = sqlx::query!(
        "UPDATE prepared_copy_receipts SET output_copy_id = ?
         WHERE source_copy_id = ? AND output_path = ? AND receipt_sha256 = ?
           AND (output_copy_id IS NULL OR output_copy_id = ?)
           AND NOT EXISTS (
               SELECT 1 FROM prepared_copy_receipts
               WHERE output_copy_id = ? AND (source_copy_id != ? OR output_path != ?)
           )",
        copy_id,
        request.source_copy_id,
        original,
        fingerprint,
        copy_id,
        copy_id,
        request.source_copy_id,
        original,
    )
    .execute(write)
    .await?;
    if updated.rows_affected() != 1 {
        return Err(invalid(
            "Library already tracks that file for another preparation",
        ));
    }
    Ok(())
}

/// Check exact original and current receipt reservations in the publication transaction.
pub(in crate::store) async fn prepared_destination_recorded(
    read: &mut SqliteConnection,
    destination: &Path,
    allowed_copy_id: Option<&str>,
) -> Result<bool> {
    let path = stored_path(destination)?;
    Ok(sqlx::query_scalar!(
        r#"SELECT (
               EXISTS(SELECT 1 FROM prepared_copy_receipts
                      WHERE output_path = ? AND (? IS NULL OR output_copy_id IS NOT ?))
               OR EXISTS(SELECT 1 FROM library_entries AS entry
                         JOIN prepared_copy_receipts AS receipt ON receipt.output_copy_id = entry.id
                         WHERE entry.path = ? AND (? IS NULL OR entry.id != ?))
           ) AS "recorded!: bool""#,
        path,
        allowed_copy_id,
        allowed_copy_id,
        path,
        allowed_copy_id,
        allowed_copy_id,
    )
    .fetch_one(read)
    .await?)
}

/// Compare reservations with the physical parent, including case aliases.
pub(in crate::store) async fn prepared_destination_alias(
    read: &mut SqliteConnection,
    location: &Arc<FileLocation>,
    allowed_copy_id: Option<&str>,
) -> Result<bool> {
    if prepared_destination_recorded(read, location.path(), allowed_copy_id).await? {
        return Ok(true);
    }
    const PAGE_SIZE: i64 = 128;
    let mut after_path = String::new();
    let mut after_source = String::new();
    loop {
        let rows = sqlx::query!(
            r#"SELECT receipt.output_path, receipt.source_copy_id, entry.path AS "current_path?"
               FROM prepared_copy_receipts AS receipt
               LEFT JOIN library_entries AS entry ON entry.id = receipt.output_copy_id
               WHERE (receipt.output_path, receipt.source_copy_id) > (?, ?)
                 AND (? IS NULL OR receipt.output_copy_id IS NOT ?)
               ORDER BY receipt.output_path, receipt.source_copy_id LIMIT ?"#,
            after_path,
            after_source,
            allowed_copy_id,
            allowed_copy_id,
            PAGE_SIZE,
        )
        .fetch_all(&mut *read)
        .await?;
        let Some(last) = rows.last() else {
            return Ok(false);
        };
        after_path.clone_from(&last.output_path);
        after_source.clone_from(&last.source_copy_id);
        let location = Arc::clone(location);
        if tokio::task::spawn_blocking(move || {
            rows.iter().any(|row| {
                location.matches_entry(Path::new(&row.output_path))
                    || row
                        .current_path
                        .as_deref()
                        .is_some_and(|path| location.matches_entry(Path::new(path)))
            })
        })
        .await?
        {
            return Ok(true);
        }
    }
}

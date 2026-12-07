use super::{
    MAX_SAVE_BYTES, RetroArchSaveContext, SaveComparison, SaveRestore, capture_file, file_error,
    fingerprint_error, fingerprint_reader, invalid, open_no_follow, publish_snapshot_file,
};
#[cfg(any(test, all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
use super::{SaveFileExport, StoredSaveSnapshot, publish_save_file};
use crate::{Result, fingerprint::LocalFingerprint};
use serde::{Deserialize, Serialize};
use std::{io::Read, path::Path};

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
mod receive_cartridge;

use crate::emulators::retroarch_session::CHECKPOINT_FORMAT;

const MAX_SAVE_RECEIPT_BYTES: u64 = 64 * 1024;

#[cfg(any(test, all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
impl StoredSaveSnapshot {
    pub(super) fn publish_handoff_receipt(
        self,
        output: &Path,
        owning_game_id: Option<u32>,
    ) -> Result<SaveFileExport> {
        let verified = self.verify()?;
        let cartridge =
            self.summary
                .context
                .zip(owning_game_id)
                .map(|(context, owning_game_id)| {
                    let mut context = context.0;
                    if context.format == CHECKPOINT_FORMAT {
                        context.owner_game_id = None;
                    }
                    context.input_snapshot_id = None;
                    context.handoff = None;
                    CartridgeHandoffSource {
                        copy_sha256: self.summary.copy_sha256,
                        owning_game_id,
                        context,
                    }
                });
        let receipt = SaveHandoffReceipt {
            format: match &cartridge {
                Some(source) if source.context.format == CHECKPOINT_FORMAT => {
                    SaveHandoffFormat::Checkpoint
                }
                Some(_) => SaveHandoffFormat::VersionTwo,
                None => SaveHandoffFormat::VersionOne,
            },
            snapshot_id: self.summary.id,
            size_bytes: verified.size_bytes,
            sha256: verified.sha256,
            cartridge,
        }
        .validated()?;
        let bytes = serde_json::to_vec_pretty(&receipt)
            .map_err(|_| invalid("Could not format the save handoff receipt"))?;
        let fingerprint = fingerprint_reader(bytes.as_slice(), None, || Ok(()))
            .map_err(|error| fingerprint_error(output, error))?;
        publish_save_file(
            output,
            &bytes,
            fingerprint.size_bytes as i64,
            &fingerprint.sha256,
        )
    }
}

#[derive(Clone, Copy, Deserialize, PartialEq, Serialize)]
enum SaveHandoffFormat {
    #[serde(rename = "rabbitden-save-handoff-v1")]
    VersionOne,
    #[serde(rename = "rabbitden-save-handoff-v2")]
    VersionTwo,
    #[serde(rename = "rabbitden-save-handoff-v3")]
    Checkpoint,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CartridgeHandoffSource {
    copy_sha256: String,
    owning_game_id: u32,
    context: RetroArchSaveContext,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SaveHandoffReceipt {
    format: SaveHandoffFormat,
    snapshot_id: String,
    size_bytes: u64,
    sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cartridge: Option<CartridgeHandoffSource>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CartridgeSaveHandoffReview {
    pub source_snapshot_id: String,
    pub receipt_sha256: String,
    pub save_sha256: String,
    pub size_bytes: u32,
    pub copy_id: String,
    pub copy_sha256: String,
    pub page_game_id: u32,
    pub owning_game_id: u32,
    pub retroarch_version: String,
}

impl SaveHandoffReceipt {
    fn validated(self) -> Result<Self> {
        if !is_hex(&self.snapshot_id, 32)
            || self.size_bytes > MAX_SAVE_BYTES
            || !is_hex(&self.sha256, 64)
            || (self.format != SaveHandoffFormat::VersionOne) != self.cartridge.is_some()
        {
            return Err(invalid("The save restore receipt has invalid fields"));
        }
        if let Some(origin) = &self.cartridge {
            let context = &origin.context;
            let format_matches = match self.format {
                SaveHandoffFormat::VersionOne => false,
                SaveHandoffFormat::VersionTwo => context.format == "srm",
                SaveHandoffFormat::Checkpoint => {
                    context.format == CHECKPOINT_FORMAT
                        && context.system_id == crate::emulators::NES_FAMICOM_SYSTEM_ID
                }
            };
            if self.size_bytes == 0
                || !is_hex(&origin.copy_sha256, 64)
                || !is_hex(&context.content_sha256, 64)
                || !is_hex(&context.ra_hash, 32)
                || !is_hex(&context.listing_capture_sha256, 64)
                || !is_hex(&context.executable_sha256, 64)
                || !is_hex(&context.core_sha256, 64)
                || !format_matches
                || context.system_id == 0
                || context.page_game_id == 0
                || origin.owning_game_id == 0
                || context.owner_game_id.is_some()
                || context.account_observed.is_some()
                || context.mode_observed.is_some()
                || context.input_snapshot_id.is_some()
                || context.handoff.is_some()
            {
                return Err(invalid("The cartridge save receipt has invalid context"));
            }
        }
        Ok(self)
    }

    fn matches_fingerprint(&self, observed: &LocalFingerprint) -> bool {
        observed.size_bytes == self.size_bytes && observed.sha256.eq_ignore_ascii_case(&self.sha256)
    }
}

fn is_hex(value: &str, len: usize) -> bool {
    value.len() == len && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Compare the selected save bytes with a saved restore receipt without opening a workspace.
pub async fn verify_restored_save(receipt: &Path, save: &Path) -> Result<SaveComparison> {
    let receipt = receipt.to_owned();
    let save = save.to_owned();
    tokio::task::spawn_blocking(move || {
        let (receipt, _) = read_restore_receipt(&receipt)?;
        let observed = capture_file(&save, &[])?.fingerprint;
        Ok(SaveComparison {
            bytes_match: receipt.matches_fingerprint(&observed),
            snapshot_id: receipt.snapshot_id,
            size_bytes: observed.size_bytes,
            sha256: observed.sha256,
        })
    })
    .await?
}

/// Verify a received save against its restore receipt and publish it to a new path.
pub async fn copy_restored_save(receipt: &Path, save: &Path, output: &Path) -> Result<SaveRestore> {
    publish_restored_save(receipt, save, output, None).await
}

/// Keep a separate received save only if it still matches the reviewed receipt and bytes.
pub async fn copy_reviewed_restored_save(
    receipt: &Path,
    save: &Path,
    output: &Path,
    reviewed: SaveComparison,
) -> Result<SaveRestore> {
    publish_restored_save(receipt, save, output, Some(reviewed)).await
}

async fn publish_restored_save(
    receipt: &Path,
    save: &Path,
    output: &Path,
    reviewed: Option<SaveComparison>,
) -> Result<SaveRestore> {
    let receipt = receipt.to_owned();
    let save = save.to_owned();
    let output = output.to_owned();
    tokio::task::spawn_blocking(move || {
        let (receipt, _) = read_restore_receipt(&receipt)?;
        let received = capture_file(&save, &[])?;
        let matches = receipt.matches_fingerprint(&received.fingerprint);
        if reviewed.is_some_and(|review| {
            !review.bytes_match
                || !matches
                || review.snapshot_id != receipt.snapshot_id
                || review.size_bytes != received.fingerprint.size_bytes
                || review.sha256 != received.fingerprint.sha256
        }) {
            return Err(invalid(
                "The received save or receipt changed. Verify them again",
            ));
        }
        if !matches {
            return Err(invalid(
                "The received save does not match the restore receipt",
            ));
        }
        publish_snapshot_file(
            receipt.snapshot_id,
            &output,
            &received.content,
            receipt.size_bytes as i64,
            &received.fingerprint.sha256,
        )
    })
    .await?
}

fn read_restore_receipt(path: &Path) -> Result<(SaveHandoffReceipt, String)> {
    let input = open_no_follow(path).map_err(|error| file_error(path, error))?;
    let metadata = input.metadata().map_err(|error| file_error(path, error))?;
    if !metadata.is_file() || metadata.len() > MAX_SAVE_RECEIPT_BYTES {
        return Err(invalid(
            "Choose a regular save restore receipt of 64 KiB or less",
        ));
    }
    let mut bytes = Vec::new();
    input
        .take(MAX_SAVE_RECEIPT_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| file_error(path, error))?;
    if bytes.len() as u64 > MAX_SAVE_RECEIPT_BYTES {
        return Err(invalid(
            "Choose a regular save restore receipt of 64 KiB or less",
        ));
    }
    if bytes.iter().find(|byte| !byte.is_ascii_whitespace()) != Some(&b'{') {
        return Err(invalid(
            "Choose a RAbbitDen save handoff or restore receipt",
        ));
    }
    let invalid_receipt = || invalid("Choose a RAbbitDen save handoff or restore receipt");
    let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| invalid_receipt())?;
    let receipt = if value.get("format").is_some() {
        serde_json::from_slice(&bytes).map_err(|_| invalid_receipt())?
    } else {
        let legacy: SaveRestore = serde_json::from_slice(&bytes).map_err(|_| invalid_receipt())?;
        if legacy.output.is_empty() {
            return Err(invalid("The save restore receipt has invalid fields"));
        }
        SaveHandoffReceipt {
            format: SaveHandoffFormat::VersionOne,
            snapshot_id: legacy.snapshot_id,
            size_bytes: legacy.size_bytes,
            sha256: legacy.sha256,
            cartridge: None,
        }
    };
    let fingerprint = fingerprint_reader(bytes.as_slice(), None, || Ok(()))
        .map_err(|error| fingerprint_error(path, error))?;
    Ok((receipt.validated()?, fingerprint.sha256))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{SaveHandoffOrigin, SaveSnapshot};
    use sqlx::types::Json;

    #[tokio::test]
    async fn cartridge_receipt_preserves_match_context_and_omits_local_lineage() {
        let directory = tempfile::tempdir().unwrap();
        let receipt = directory.path().join("save.json");
        let save = directory.path().join("received.srm");
        let content = vec![19; 8192];
        std::fs::write(&save, &content).unwrap();
        let fingerprint = fingerprint_reader(content.as_slice(), None, || Ok(())).unwrap();
        let context = RetroArchSaveContext {
            system_id: 7,
            page_game_id: 42,
            owner_game_id: None,
            ra_hash: "a".repeat(32),
            listing_capture_sha256: "b".repeat(64),
            content_sha256: "c".repeat(64),
            retroarch_version: "1.20.0".into(),
            executable_sha256: "d".repeat(64),
            core_sha256: "e".repeat(64),
            format: "srm".into(),
            account_observed: None,
            mode_observed: None,
            input_snapshot_id: Some("earlier local save".into()),
            handoff: Some(SaveHandoffOrigin {
                source_snapshot_id: "another workspace".into(),
                receipt_sha256: "f".repeat(64),
                owning_game_id: 47,
            }),
        };
        let snapshot = StoredSaveSnapshot {
            summary: SaveSnapshot {
                id: "1".repeat(32),
                copy_id: "local copy identifier".into(),
                copy_sha256: "2".repeat(64),
                file_name: "local file name".into(),
                captured_at: "2026-12-07T12:00:00Z".into(),
                size_bytes: fingerprint.size_bytes as i64,
                sha256: fingerprint.sha256,
                context: Some(Json(context.clone())),
            },
            content,
        };
        snapshot
            .publish_handoff_receipt(&receipt, Some(47))
            .unwrap();
        let text = std::fs::read_to_string(&receipt).unwrap();
        let (parsed, original_receipt_hash) = read_restore_receipt(&receipt).unwrap();
        assert!(parsed.format == SaveHandoffFormat::VersionTwo);
        let cartridge = parsed.cartridge.unwrap();
        assert_eq!(cartridge.copy_sha256, "2".repeat(64));
        assert_eq!(cartridge.owning_game_id, 47);
        assert_eq!(
            cartridge.context,
            RetroArchSaveContext {
                input_snapshot_id: None,
                handoff: None,
                ..context
            }
        );
        for local in [
            "local copy identifier",
            "local file name",
            "earlier local save",
            "another workspace",
        ] {
            assert!(!text.contains(local));
        }
        assert!(
            verify_restored_save(&receipt, &save)
                .await
                .unwrap()
                .bytes_match
        );
        std::fs::write(&receipt, text + "\n").unwrap();
        let (_, changed_receipt_hash) = read_restore_receipt(&receipt).unwrap();
        assert_ne!(original_receipt_hash, changed_receipt_hash);
        assert!(
            verify_restored_save(&receipt, &save)
                .await
                .unwrap()
                .bytes_match
        );
    }

    #[test]
    fn bounds_checkpoint_receipts_to_their_version_and_nes_format() {
        let receipt = serde_json::json!({
            "format": "rabbitden-save-handoff-v3",
            "snapshotId": "1".repeat(32),
            "sizeBytes": 34864,
            "sha256": "2".repeat(64),
            "cartridge": {
                "copySha256": "3".repeat(64),
                "owningGameId": 47,
                "context": {
                    "systemId": crate::emulators::NES_FAMICOM_SYSTEM_ID,
                    "pageGameId": 42,
                    "raHash": "4".repeat(32),
                    "listingCaptureSha256": "5".repeat(64),
                    "contentSha256": "6".repeat(64),
                    "retroarchVersion": "1.20.0",
                    "executableSha256": "7".repeat(64),
                    "coreSha256": "8".repeat(64),
                    "format": CHECKPOINT_FORMAT,
                    "accountObserved": null,
                    "modeObserved": null,
                }
            }
        });
        let valid = |receipt| {
            serde_json::from_value::<SaveHandoffReceipt>(receipt)
                .is_ok_and(|typed| typed.validated().is_ok())
        };
        assert!(valid(receipt.clone()));

        let mut wrong_version = receipt.clone();
        wrong_version["format"] = "rabbitden-save-handoff-v2".into();
        assert!(!valid(wrong_version));
        let mut wrong_format = receipt.clone();
        wrong_format["cartridge"]["context"]["format"] = "srm".into();
        assert!(!valid(wrong_format));
        let mut wrong_system = receipt.clone();
        wrong_system["cartridge"]["context"]["systemId"] = 4.into();
        assert!(!valid(wrong_system));
        let mut tracked = receipt;
        tracked["cartridge"]["context"]["accountObserved"] = "example player".into();
        assert!(!valid(tracked));
    }
}

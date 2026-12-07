use super::{CartridgeSaveHandoffReview, capture_file, invalid, read_restore_receipt};
use crate::{
    Channel, Error, Library, RaOwnerState, RaPreparedCopy, Result, RetroArchPlayScope,
    RetroArchSaveContext, SaveHandoffOrigin, SaveSnapshot,
    emulators::retroarch::verify_cartridge_handoff_target,
    fingerprint::fingerprint_reader,
    paths::{require_private_save_workspace, workspace_files},
    store::{GAME_BOY_COLOR_SYSTEM_ID, LaunchOwner},
};
use std::path::Path;

use super::super::{
    RetroArchSnapshotCapture, SaveBytes, checked_retroarch_ownership, read_snapshot_summary,
    stored_snapshot,
};

struct CheckedHandoff {
    review: CartridgeSaveHandoffReview,
    copy: RaPreparedCopy,
    context: RetroArchSaveContext,
    save: SaveBytes,
}

impl Library {
    /// Verify a received managed save against a deliberately selected local cartridge.
    pub async fn review_cartridge_save_handoff(
        &self,
        channel: Channel,
        scope: &RetroArchPlayScope,
        receipt: &Path,
        save: &Path,
    ) -> Result<CartridgeSaveHandoffReview> {
        self.check_cartridge_save_handoff(channel, scope, receipt, save)
            .await
            .map(|checked| checked.review)
    }

    /// Keep the reviewed save in the selected copy's history without replacing another save.
    pub async fn keep_cartridge_save_handoff(
        &self,
        channel: Channel,
        scope: &RetroArchPlayScope,
        receipt: &Path,
        save: &Path,
        reviewed: CartridgeSaveHandoffReview,
    ) -> Result<SaveSnapshot> {
        let order = self.reserve_retroarch_play_order().await?;
        let CheckedHandoff {
            review,
            copy,
            context,
            save,
        } = self
            .check_cartridge_save_handoff(channel, scope, receipt, save)
            .await?;
        if reviewed != review {
            return Err(invalid(
                "The save or receipt changed. Review the transfer again",
            ));
        }
        let identity = format!(
            "rabbitden-cartridge-save-transfer-v1:{}:{}:{}",
            scope.copy_id, scope.source_sha256, review.receipt_sha256,
        );
        let id = fingerprint_reader(identity.as_bytes(), None, || Ok(()))
            .map_err(|_| invalid("Could not identify the received save"))?
            .sha256;
        let id = &id[..32];
        let mut write = self
            .guard_retroarch_launch(
                order,
                scope,
                &copy.ra_hash,
                None,
                Some((
                    copy.system_id,
                    LaunchOwner::Current(Some(review.owning_game_id)),
                )),
            )
            .await?;
        require_private_save_workspace(self.database_path())?;
        let raw_color = copy.system_id == GAME_BOY_COLOR_SYSTEM_ID;
        let source = Library::observe_current_retroarch_play(&mut write, &copy, raw_color).await?;
        let snapshot = if read_snapshot_summary(&mut write, id).await?.is_some() {
            let existing = stored_snapshot(&mut write, id).await?;
            existing.verify()?;
            if existing.summary.copy_id != scope.copy_id
                || existing.summary.copy_sha256 != scope.source_sha256
                || existing.summary.retroarch_context() != Some(&context)
                || existing.content != save.content
            {
                return Err(invalid(
                    "The workspace contains a different save for this receipt",
                ));
            }
            existing.summary
        } else {
            Self::insert_save_snapshot(
                &mut write,
                &scope.copy_id,
                Some(&scope.source_sha256),
                "received.srm",
                &save,
                Some(RetroArchSnapshotCapture {
                    context: &context,
                    launch_order: None,
                    recovery_id: Some(id.to_owned()),
                    captured_at: None,
                }),
            )
            .await?
        };
        source.recheck_for_launch()?;
        write.commit().await?;
        Ok(snapshot)
    }

    async fn check_cartridge_save_handoff(
        &self,
        channel: Channel,
        scope: &RetroArchPlayScope,
        receipt: &Path,
        save: &Path,
    ) -> Result<CheckedHandoff> {
        let receipt = receipt.to_owned();
        let save = save.to_owned();
        let reserved = workspace_files(self.database_path());
        let (origin, receipt_sha256, save) = tokio::task::spawn_blocking(move || {
            let (origin, receipt_sha256) = read_restore_receipt(&receipt)?;
            let save = capture_file(&save, &reserved)?;
            if !origin.matches_fingerprint(&save.fingerprint) {
                return Err(invalid("The received save does not match the receipt"));
            }
            Ok::<_, Error>((origin, receipt_sha256, save))
        })
        .await??;
        let cartridge = origin.cartridge.ok_or_else(|| {
            invalid("Choose a managed cartridge save receipt with game and emulator details")
        })?;
        if cartridge.copy_sha256 != scope.source_sha256 {
            return Err(invalid(
                "The save receipt belongs to a different copy version",
            ));
        }
        let mut context = cartridge.context;
        let copy = verify_cartridge_handoff_target(
            self,
            channel,
            scope,
            &context,
            save.fingerprint.size_bytes,
        )
        .await?;
        let mut read = self.pool.acquire().await?;
        let owner =
            checked_retroarch_ownership(&mut read, scope, &copy.ra_hash, copy.system_id).await?;
        if !matches!(owner, Some((RaOwnerState::Matched { game }, _))
            if game.game_id == cartridge.owning_game_id)
        {
            return Err(invalid(
                "Confirm the local game identity before keeping this save",
            ));
        }
        context.owner_game_id = None;
        context.handoff = Some(SaveHandoffOrigin {
            source_snapshot_id: origin.snapshot_id.clone(),
            receipt_sha256: receipt_sha256.clone(),
            owning_game_id: cartridge.owning_game_id,
        });
        let review = CartridgeSaveHandoffReview {
            source_snapshot_id: origin.snapshot_id,
            receipt_sha256,
            save_sha256: save.fingerprint.sha256.clone(),
            size_bytes: save.fingerprint.size_bytes as u32,
            copy_id: scope.copy_id.clone(),
            copy_sha256: scope.source_sha256.clone(),
            page_game_id: scope.page_game_id,
            owning_game_id: cartridge.owning_game_id,
            retroarch_version: context.retroarch_version.clone(),
        };
        Ok(CheckedHandoff {
            review,
            copy,
            context,
            save,
        })
    }
}

use crate::{
    Error, Library, LibraryEntry, LibraryLocation, PlayMode, Result,
    backup::{StagedOutput, available_destination, file_error},
    fingerprint::{FingerprintError, LocalFingerprint, fingerprint_copy, fingerprint_reader},
    inventory, jobs,
    paths::{open_no_follow, require_private_save_workspace, workspace_files},
};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, types::Json};
use std::{
    fs,
    io::Seek,
    path::{Path, PathBuf},
};

pub(crate) const MAX_SAVE_BYTES: u64 = 8 * 1024 * 1024;
mod handoff;
mod practice;

pub use practice::{
    PracticeAttempt, PracticeAttemptPage, PracticePlan, PracticePlanPage, PracticePlanSummary,
};

pub use handoff::{
    CartridgeSaveHandoffReview, copy_restored_save, copy_reviewed_restored_save,
    verify_restored_save,
};

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveSnapshot {
    pub id: String,
    pub copy_id: String,
    pub copy_sha256: String,
    pub file_name: String,
    pub captured_at: String,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub size_bytes: i64,
    pub sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "bindings", specta(type = Option<RetroArchSaveContext>))]
    context: Option<Json<RetroArchSaveContext>>,
}

#[cfg(any(test, all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
impl SaveSnapshot {
    pub(crate) fn retroarch_context(&self) -> Option<&RetroArchSaveContext> {
        self.context.as_ref().map(|context| &context.0)
    }
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RetroArchSaveContext {
    pub system_id: u32,
    pub page_game_id: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner_game_id: Option<u32>,
    pub ra_hash: String,
    pub listing_capture_sha256: String,
    pub content_sha256: String,
    pub retroarch_version: String,
    pub executable_sha256: String,
    pub core_sha256: String,
    pub format: String,
    pub account_observed: Option<String>,
    pub mode_observed: Option<PlayMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_snapshot_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub handoff: Option<SaveHandoffOrigin>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SaveHandoffOrigin {
    pub source_snapshot_id: String,
    pub receipt_sha256: String,
    pub owning_game_id: u32,
}

#[cfg(any(test, all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
impl RetroArchSaveContext {
    fn matches_session_save(&self, expected: &Self) -> bool {
        // A refreshed listing can independently confirm the same game and hash.
        self.system_id == expected.system_id
            && self.page_game_id == expected.page_game_id
            && self.owner_game_id == expected.owner_game_id
            && self.ra_hash == expected.ra_hash
            && self.content_sha256 == expected.content_sha256
            && self.retroarch_version == expected.retroarch_version
            && self.executable_sha256 == expected.executable_sha256
            && self.core_sha256 == expected.core_sha256
            && self.format == expected.format
            && self.account_observed.is_none()
            && self.mode_observed.is_none()
    }
}

#[cfg(any(test, all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
pub(crate) enum LaunchSnapshot<'a> {
    LatestCheckpoint(&'a str),
    Reviewed {
        staged: &'a SaveSnapshot,
        expected_sha256: &'a str,
    },
}

#[cfg(any(test, all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
#[derive(Clone, Copy)]
pub(crate) enum LaunchOwner {
    Current(Option<u32>),
    Unowned { raw_input: bool },
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
impl<'a> LaunchSnapshot<'a> {
    pub(crate) fn from_staged(
        snapshot: &'a SaveSnapshot,
        reviewed_sha256: Option<&'a str>,
    ) -> Self {
        match reviewed_sha256 {
            Some(expected_sha256) => Self::Reviewed {
                staged: snapshot,
                expected_sha256,
            },
            None => Self::LatestCheckpoint(&snapshot.id),
        }
    }
}

pub(crate) struct SaveBytes {
    pub(crate) fingerprint: LocalFingerprint,
    content: Vec<u8>,
}

struct RetroArchSnapshotCapture<'a> {
    context: &'a RetroArchSaveContext,
    launch_order: Option<i64>,
    recovery_id: Option<String>,
    captured_at: Option<&'a str>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveSnapshotPage {
    pub snapshots: Vec<SaveSnapshot>,
    pub next_before: Option<String>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveHistoryPage {
    pub entries: Vec<SaveHistoryEntry>,
    pub next_before: Option<String>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveHistoryEntry {
    pub snapshot: SaveSnapshot,
    pub copy_file_name: Option<String>,
    pub copy_path: Option<String>,
    pub copy_state: SaveHistoryCopyState,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveHistorySelection {
    pub entry: LibraryEntry,
    pub snapshot: SaveSnapshot,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SaveHistoryCopyState {
    Current,
    Missing,
    EarlierVersion,
    Unavailable,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveComparison {
    pub snapshot_id: String,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub size_bytes: u64,
    pub sha256: String,
    pub bytes_match: bool,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveSnapshotComparison {
    pub first: SaveSnapshot,
    pub second: SaveSnapshot,
    pub bytes_match: bool,
    pub same_copy_version: bool,
}

struct StoredSaveSnapshot {
    summary: SaveSnapshot,
    content: Vec<u8>,
}

impl StoredSaveSnapshot {
    fn verify(&self) -> Result<LocalFingerprint> {
        let saved = &self.summary;
        let size = u64::try_from(saved.size_bytes)
            .ok()
            .filter(|size| *size <= MAX_SAVE_BYTES)
            .ok_or_else(|| invalid("The snapshot has an invalid file size"))?;
        let fingerprint = fingerprint_reader(self.content.as_slice(), Some(size), || Ok(()))
            .map_err(|_| invalid("The saved bytes do not match the snapshot size"))?;
        if fingerprint.sha256 != saved.sha256 {
            return Err(invalid(
                "The saved bytes do not match the snapshot fingerprint",
            ));
        }
        Ok(fingerprint)
    }

    async fn compare(self, observed: LocalFingerprint) -> Result<SaveComparison> {
        tokio::task::spawn_blocking(move || {
            let verified = self.verify()?;
            Ok(SaveComparison {
                snapshot_id: self.summary.id,
                bytes_match: observed.size_bytes == verified.size_bytes
                    && observed.sha256 == verified.sha256,
                size_bytes: observed.size_bytes,
                sha256: observed.sha256,
            })
        })
        .await?
    }
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveRestore {
    pub snapshot_id: String,
    pub output: String,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub size_bytes: u64,
    pub sha256: String,
    pub directory_sync_error: Option<String>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveFileExport {
    pub output: String,
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub size_bytes: u64,
    pub sha256: String,
    pub directory_sync_error: Option<String>,
}

impl LibraryLocation {
    /// Save one explicitly selected file with its tracked desktop copy.
    /// Call this before opening any workspace connection in the process.
    pub async fn snapshot_save(&self, copy_id: &str, path: &Path) -> Result<SaveSnapshot> {
        let file_name = snapshot_file_name(path)?;
        let save = self.read_save(path).await?;
        self.open()
            .await?
            .publish_save_snapshot(copy_id, None, file_name, &save, None)
            .await
    }

    /// Compare a selected file with verified saved bytes.
    /// Call this before opening any workspace connection in the process.
    pub async fn compare_save_snapshot(&self, id: &str, path: &Path) -> Result<SaveComparison> {
        let observed = self.read_save(path).await?.fingerprint;
        let library = self.open().await?;
        let mut read = library.pool.acquire().await?;
        let saved = stored_snapshot(&mut read, id).await?;
        drop(read);
        saved.compare(observed).await
    }

    async fn read_save(&self, path: &Path) -> Result<SaveBytes> {
        let path = path.to_owned();
        let database = match self {
            Self::Channel(channel) => channel.checked_database_path()?,
            Self::Explicit(path) => match fs::canonicalize(path) {
                Ok(database) => database,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => path.clone(),
                Err(error) => return Err(file_error(path, error)),
            },
        };
        // Finish the external file read before this operation opens SQLite.
        tokio::task::spawn_blocking(move || capture_file(&path, &workspace_files(&database)))
            .await?
    }
}

impl Library {
    /// Keep a manually selected file for the desktop copy version shown to the player.
    pub async fn snapshot_selected_save(
        &self,
        copy_id: &str,
        copy_sha256: &str,
        path: &Path,
    ) -> Result<SaveSnapshot> {
        let file_name = snapshot_file_name(path)?;
        let path = path.to_owned();
        let reserved = workspace_files(&self.database_path);
        let save = tokio::task::spawn_blocking(move || capture_file(&path, &reserved)).await??;
        self.publish_save_snapshot(copy_id, Some(copy_sha256), file_name, &save, None)
            .await
    }

    /// Compare two stored snapshots from one view of the workspace.
    pub async fn compare_saved_snapshots(
        &self,
        first_id: &str,
        second_id: &str,
    ) -> Result<SaveSnapshotComparison> {
        let mut read = self.pool.begin().await?;
        let first = stored_snapshot(&mut read, first_id).await?;
        let second = stored_snapshot(&mut read, second_id).await?;
        read.commit().await?;
        tokio::task::spawn_blocking(move || {
            first.verify()?;
            second.verify()?;
            Ok(SaveSnapshotComparison {
                bytes_match: first.content == second.content,
                same_copy_version: first.summary.copy_id == second.summary.copy_id
                    && first.summary.copy_sha256 == second.summary.copy_sha256,
                first: first.summary,
                second: second.summary,
            })
        })
        .await?
    }

    #[cfg(any(test, all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    pub(crate) async fn stage_retroarch_snapshot(
        &self,
        id: &str,
        copy_id: &str,
        copy_sha256: &str,
        expected: &RetroArchSaveContext,
        destination: &Path,
        owning_game_id: Option<u32>,
    ) -> Result<SaveSnapshot> {
        let saved = self.retroarch_snapshot(id, copy_id, copy_sha256).await?;
        let context = saved.summary.retroarch_context();
        if context
            .and_then(|context| context.handoff.as_ref())
            .is_some_and(|handoff| Some(handoff.owning_game_id) != owning_game_id)
        {
            return Err(invalid(
                "The received save belongs to a different RetroAchievements game",
            ));
        }
        if !context.is_some_and(|context| context.matches_session_save(expected)) {
            return Err(invalid(
                "Choose a saved snapshot for this copy and RetroArch setup",
            ));
        }
        let destination = destination.to_owned();
        tokio::task::spawn_blocking(move || {
            let output = available_destination(&destination)?;
            let (staged, _) = stage_snapshot_bytes(
                &saved.content,
                saved.summary.size_bytes,
                &saved.summary.sha256,
                &output,
            )?;
            staged.publish(&output)?;
            Ok(saved.summary)
        })
        .await?
    }

    #[cfg(any(test, all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    async fn retroarch_snapshot(
        &self,
        id: &str,
        copy_id: &str,
        copy_sha256: &str,
    ) -> Result<StoredSaveSnapshot> {
        let mut read = self.pool.acquire().await?;
        let saved = stored_snapshot(&mut read, id).await?;
        if saved.summary.copy_id != copy_id
            || saved.summary.copy_sha256 != copy_sha256
            || saved.summary.size_bytes == 0
        {
            return Err(invalid(
                "Choose a saved snapshot for this copy and RetroArch setup",
            ));
        }
        Ok(saved)
    }

    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    pub(crate) async fn export_retroarch_snapshot(
        &self,
        id: &str,
        scope: &crate::RetroArchPlayScope,
        ra_hash: &str,
        requested: &Path,
    ) -> Result<SaveRestore> {
        let saved = self
            .retroarch_cartridge_snapshot(id, scope, ra_hash)
            .await?;
        publish_snapshot(
            id,
            requested,
            saved.content,
            saved.summary.size_bytes,
            saved.summary.sha256,
        )
        .await
    }

    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    pub(crate) async fn export_retroarch_snapshot_receipt(
        &self,
        id: &str,
        scope: &crate::RetroArchPlayScope,
        ra_hash: &str,
        requested: &Path,
    ) -> Result<SaveFileExport> {
        let saved = self
            .retroarch_cartridge_snapshot(id, scope, ra_hash)
            .await?;
        let context = saved.summary.retroarch_context().ok_or_else(|| {
            invalid("Choose a managed cartridge save before exporting its receipt")
        })?;
        let observed_owner = self
            .current_retroarch_owner(scope, ra_hash, context.system_id)
            .await?
            .filter(|owner| {
                context
                    .handoff
                    .as_ref()
                    .is_none_or(|origin| origin.owning_game_id == *owner)
            });
        self.publish_retroarch_handoff_receipt(saved, observed_owner, requested)
            .await
    }

    /// Export a receipt for an exact, locally identified NES checkpoint.
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    pub async fn export_retroarch_checkpoint_receipt(
        &self,
        id: &str,
        scope: &crate::RetroArchPlayScope,
        ra_hash: &str,
        requested: &Path,
    ) -> Result<SaveFileExport> {
        let saved = self
            .retroarch_snapshot(id, &scope.copy_id, &scope.source_sha256)
            .await?;
        let context = saved
            .summary
            .retroarch_context()
            .filter(|context| {
                crate::emulators::retroarch::known_checkpoint_context(
                    context,
                    scope.page_game_id,
                    ra_hash,
                    crate::RetroArchSystem::NesFamicom,
                )
            })
            .ok_or_else(|| {
                invalid("Choose an untracked NES checkpoint for this copy and RetroArch setup")
            })?;
        let owner = self
            .current_retroarch_owner(scope, ra_hash, context.system_id)
            .await?
            .filter(|owner| Some(*owner) == context.owner_game_id)
            .ok_or_else(|| {
                invalid("Confirm the saved game identity before exporting this checkpoint")
            })?;
        self.publish_retroarch_handoff_receipt(saved, Some(owner), requested)
            .await
    }

    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    async fn publish_retroarch_handoff_receipt(
        &self,
        saved: StoredSaveSnapshot,
        observed_owner: Option<u32>,
        requested: &Path,
    ) -> Result<SaveFileExport> {
        let requested = requested.to_owned();
        let reserved = workspace_files(&self.database_path);
        tokio::task::spawn_blocking(move || {
            if !requested
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
            {
                return Err(invalid("Choose a filename ending in .json"));
            }
            let output = available_destination(&requested)?;
            if reserved.contains(&output) {
                return Err(Error::BackupDestinationInUse(output));
            }
            saved.publish_handoff_receipt(&output, observed_owner)
        })
        .await?
    }

    /// Read both the managed cartridge save and the selected local file without writing either.
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    pub async fn compare_retroarch_save(
        &self,
        id: &str,
        scope: &crate::RetroArchPlayScope,
        ra_hash: &str,
        path: &Path,
    ) -> Result<SaveComparison> {
        let saved = self
            .retroarch_cartridge_snapshot(id, scope, ra_hash)
            .await?;
        let path = path.to_owned();
        let protected = workspace_files(&self.database_path);
        let observed = tokio::task::spawn_blocking(move || {
            capture_file(&path, &protected).map(|file| file.fingerprint)
        })
        .await??;
        saved.compare(observed).await
    }

    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    async fn retroarch_cartridge_snapshot(
        &self,
        id: &str,
        scope: &crate::RetroArchPlayScope,
        ra_hash: &str,
    ) -> Result<StoredSaveSnapshot> {
        let saved = self
            .retroarch_snapshot(id, &scope.copy_id, &scope.source_sha256)
            .await?;
        if !saved.summary.retroarch_context().is_some_and(|context| {
            crate::emulators::retroarch::known_save_context(context, scope.page_game_id, ra_hash)
        }) {
            return Err(invalid(
                "Choose a cartridge save for this copy and RetroArch setup",
            ));
        }
        Ok(saved)
    }

    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    pub(crate) async fn snapshot_retroarch_save(
        &self,
        channel: Option<crate::Channel>,
        copy_id: &str,
        source_sha256: &str,
        file: crate::emulators::retroarch_session::RetroArchSaveFile<'_>,
        context: RetroArchSaveContext,
        launch_order: i64,
    ) -> Result<crate::RetroArchSaveCapture> {
        use crate::{
            RetroArchSaveCapture,
            emulators::retroarch_recovery::{RecoveryRecord, RecoveryWorkspace, workspace_binding},
        };

        let file_name = snapshot_file_name(file.path)?;
        let recovery_path = file.path.to_string_lossy().into_owned();
        let path = file.path.to_owned();
        let database = self.database_path.clone();
        let save =
            tokio::task::spawn_blocking(move || capture_file(&path, &workspace_files(&database)))
                .await??;
        if save.content.is_empty() {
            return Err(invalid("RetroArch produced an empty save"));
        }
        if file
            .expected_bytes
            .is_some_and(|expected| save.fingerprint.size_bytes != expected)
        {
            return Err(invalid("The save size does not match this cartridge"));
        }
        let record = RecoveryRecord::new(
            RecoveryWorkspace {
                binding: &workspace_binding(&self.database_path, channel),
                copy_id,
                source_sha256,
            },
            file_name,
            jobs::now(),
            launch_order,
            context,
            &save.fingerprint,
        );
        let publication = self
            .publish_save_snapshot(
                copy_id,
                Some(source_sha256),
                file_name,
                &save,
                Some(RetroArchSnapshotCapture {
                    context: &record.context,
                    launch_order: Some(record.launch_order),
                    recovery_id: Some(record.snapshot_id()),
                    captured_at: Some(&record.captured_at),
                }),
            )
            .await;
        Ok(match publication {
            Ok(snapshot) => RetroArchSaveCapture::Stored {
                snapshot: Box::new(snapshot),
            },
            Err(error) => {
                let retained = crate::emulators::retroarch_recovery::retain(
                    channel,
                    &self.database_path,
                    save.content,
                    save.fingerprint,
                    record,
                )
                .await;
                let retained_file = Some(retained.unwrap_or(recovery_path));
                RetroArchSaveCapture::Failed {
                    code: error.code(),
                    message: error.to_string(),
                    retained_file,
                }
            }
        })
    }

    /// Verify an explicitly selected retained RetroArch file and retry its original publication.
    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    pub async fn keep_recovered_retroarch_file(
        &self,
        channel: Option<crate::Channel>,
        copy_id: String,
        source_sha256: String,
        kind: crate::RetroArchRecoveryKind,
        selected: PathBuf,
        record_sha256: String,
    ) -> Result<SaveSnapshot> {
        let location = match channel {
            Some(channel) => {
                let database = channel.checked_database_path()?;
                let canonical = tokio::fs::canonicalize(&database)
                    .await
                    .map_err(|error| file_error(&database, error))?;
                if canonical != self.database_path {
                    return Err(invalid("Open the workspace that kept this RetroArch file"));
                }
                crate::LibraryLocation::Channel(channel)
            }
            None => crate::LibraryLocation::Explicit(self.database_path.clone()),
        };
        let (record, save) = crate::emulators::retroarch_recovery::read_reviewed_recovery(
            location,
            copy_id,
            source_sha256,
            kind,
            selected,
            record_sha256,
        )
        .await?;
        self.publish_save_snapshot(
            &record.copy_id,
            Some(&record.source_sha256),
            &record.file_name,
            &save,
            Some(RetroArchSnapshotCapture {
                context: &record.context,
                launch_order: Some(record.launch_order),
                recovery_id: Some(record.snapshot_id()),
                captured_at: Some(&record.captured_at),
            }),
        )
        .await
    }

    #[cfg(any(test, all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    pub(crate) async fn verified_retroarch_checkpoint(
        &self,
        scope: &crate::RetroArchPlayScope,
        ra_hash: &str,
        system_id: u32,
        reviewed_id: Option<&str>,
        compatible: impl FnOnce(&SaveSnapshot) -> bool,
    ) -> Result<Option<SaveSnapshot>> {
        let mut read = self.pool.begin().await?;
        let selected = if let Some(id) = reviewed_id {
            match read_snapshot_summary(&mut read, id).await? {
                Some(snapshot)
                    if reviewed_checkpoint_matches_current(
                        &mut read, &snapshot, scope, ra_hash, system_id,
                    )
                    .await? =>
                {
                    Some(snapshot)
                }
                _ => None,
            }
        } else {
            let owner = checked_retroarch_owner(&mut read, scope, ra_hash, system_id).await?;
            latest_retroarch_checkpoint(&mut read, scope, ra_hash, system_id, owner).await?
        };
        let stored = match selected.filter(compatible) {
            Some(snapshot) => Some(stored_snapshot(&mut read, &snapshot.id).await?),
            None => None,
        };
        read.commit().await?;
        let Some(stored) = stored else {
            return Ok(None);
        };
        tokio::task::spawn_blocking(move || {
            if stored.summary.size_bytes == 0 {
                return Err(invalid("The saved checkpoint is empty"));
            }
            stored.verify()?;
            Ok(Some(stored.summary))
        })
        .await?
    }

    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    pub(crate) async fn current_retroarch_owner(
        &self,
        scope: &crate::RetroArchPlayScope,
        ra_hash: &str,
        system_id: u32,
    ) -> Result<Option<u32>> {
        let mut read = self.pool.begin().await?;
        let owner = checked_retroarch_owner(&mut read, scope, ra_hash, system_id).await?;
        read.commit().await?;
        Ok(owner)
    }

    #[cfg(any(test, all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    pub(crate) async fn guard_retroarch_launch(
        &self,
        order: i64,
        scope: &crate::RetroArchPlayScope,
        ra_hash: &str,
        expected_snapshot: Option<(LaunchSnapshot<'_>, u32)>,
        expected_owner: Option<(u32, LaunchOwner)>,
    ) -> Result<sqlx::Transaction<'_, sqlx::Sqlite>> {
        // Hold the writer slot until the child opens to keep the copy, owner and
        // selected snapshot evidence current through launch.
        let mut launch = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let allowed = sqlx::query_scalar!(
            r#"SELECT EXISTS(
                   SELECT 1 FROM library_entries WHERE id = ? AND sha256 = ?
                     AND ? > (SELECT invalid_through_order FROM retroarch_play_order WHERE singleton = 1)
               ) AS "allowed!: bool""#,
            scope.copy_id,
            scope.source_sha256,
            order,
        )
        .fetch_one(&mut *launch)
        .await?;
        if !allowed {
            return Err(invalid(
                "The workspace changed while preparing the RetroArch launch",
            ));
        }
        let mut checkpoint_owner = None;
        if let Some((system_id, expected)) = expected_owner {
            let matches = match expected {
                LaunchOwner::Current(game_id) => {
                    checkpoint_owner = game_id;
                    checked_retroarch_owner(&mut launch, scope, ra_hash, system_id).await?
                        == game_id
                }
                LaunchOwner::Unowned { raw_input } => matches!(
                    checked_retroarch_ownership(&mut launch, scope, ra_hash, system_id).await?,
                    Some((crate::RaOwnerState::Unknown, observed_raw))
                        if !raw_input || observed_raw
                ),
            };
            if !matches {
                return Err(Error::LibraryChanged);
            }
        }
        if let Some((snapshot, system_id)) = expected_snapshot {
            match snapshot {
                LaunchSnapshot::LatestCheckpoint(expected) => {
                    if latest_retroarch_checkpoint(
                        &mut launch,
                        scope,
                        ra_hash,
                        system_id,
                        checkpoint_owner,
                    )
                    .await?
                    .is_none_or(|latest| latest.id != expected)
                    {
                        return Err(invalid(
                            "The saved checkpoint changed. Open the latest checkpoint.",
                        ));
                    }
                }
                LaunchSnapshot::Reviewed {
                    staged,
                    expected_sha256,
                } => {
                    let current = read_snapshot_summary(&mut launch, &staged.id).await?;
                    if staged.sha256 != expected_sha256 || current.as_ref() != Some(staged) {
                        return Err(invalid(
                            "The selected save changed. Open it again from Save history.",
                        ));
                    }
                    if staged.context.as_ref().is_some_and(|context| {
                        context.0.format == crate::emulators::retroarch_session::CHECKPOINT_FORMAT
                    }) && !reviewed_checkpoint_matches_current(
                        &mut launch,
                        staged,
                        scope,
                        ra_hash,
                        system_id,
                    )
                    .await?
                    {
                        return Err(invalid(
                            "The selected checkpoint changed. Open it again from Save history.",
                        ));
                    }
                }
            }
        }
        Ok(launch)
    }

    async fn publish_save_snapshot(
        &self,
        copy_id: &str,
        copy_sha256: Option<&str>,
        file_name: &str,
        save: &SaveBytes,
        capture: Option<RetroArchSnapshotCapture<'_>>,
    ) -> Result<SaveSnapshot> {
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        require_private_save_workspace(&self.database_path)?;
        let snapshot =
            Self::insert_save_snapshot(&mut write, copy_id, copy_sha256, file_name, save, capture)
                .await?;
        write.commit().await?;
        Ok(snapshot)
    }

    async fn insert_save_snapshot(
        write: &mut SqliteConnection,
        copy_id: &str,
        copy_sha256: Option<&str>,
        file_name: &str,
        save: &SaveBytes,
        capture: Option<RetroArchSnapshotCapture<'_>>,
    ) -> Result<SaveSnapshot> {
        let recovery_id = capture
            .as_ref()
            .and_then(|capture| capture.recovery_id.as_deref());
        let captured_at = capture
            .as_ref()
            .and_then(|capture| capture.captured_at)
            .map_or_else(jobs::now, str::to_owned);
        let size_bytes = save.fingerprint.size_bytes as i64;
        let manual_fingerprint = copy_sha256.filter(|_| capture.is_none());
        let launch_order = capture.as_ref().and_then(|capture| capture.launch_order);
        let context = capture.as_ref().map(|capture| Json(capture.context));
        if let Some(order) = launch_order
            && !sqlx::query_scalar!(
                r#"SELECT EXISTS(
                       SELECT 1 FROM library_entries CROSS JOIN retroarch_play_order
                       WHERE library_entries.id = ? AND library_entries.sha256 = ?
                       AND retroarch_play_order.singleton = 1
                       AND ? > invalid_through_order AND ? <= last_order
                   ) AS "current!: bool""#,
                copy_id,
                copy_sha256,
                order,
                order,
            )
            .fetch_one(&mut *write)
            .await?
        {
            return Err(invalid(
                "The workspace changed before it could store the RetroArch save",
            ));
        }
        if let Some(id) = recovery_id
            && let Some(existing) = read_snapshot_summary(write, id).await?
        {
            if existing.copy_id == copy_id
                && Some(existing.copy_sha256.as_str()) == copy_sha256
                && existing.file_name == file_name
                && existing.captured_at == captured_at
                && existing.size_bytes == size_bytes
                && existing.sha256 == save.fingerprint.sha256
                && existing.context.as_ref().map(|context| &context.0)
                    == context.as_ref().map(|context| context.0)
                && sqlx::query_scalar!(
                    r#"SELECT EXISTS(
                           SELECT 1 FROM save_snapshots WHERE id = ? AND content = ?
                           AND json_type(context, '$.launchOrder') = 'integer'
                           AND json_extract(context, '$.launchOrder') = ?
                       ) AS "matches_capture!: bool""#,
                    id,
                    save.content,
                    launch_order,
                )
                .fetch_one(&mut *write)
                .await?
            {
                return Ok(existing);
            }
            return Err(invalid(
                "The workspace contains a different save for this recovery record",
            ));
        }
        sqlx::query_as!(
            SaveSnapshot,
            r#"INSERT INTO save_snapshots
                (id, copy_id, copy_sha256, file_name, captured_at, size_bytes, sha256, content, context)
               SELECT coalesce(?, lower(hex(randomblob(16)))), id, coalesce(?, sha256), ?, ?, ?, ?, ?,
                      CASE WHEN ? IS NULL THEN ? ELSE json_set(?, '$.launchOrder', ?) END
               FROM library_entries WHERE id = ?
               AND (? IS NULL OR (
                   sha256 = ?
                   AND EXISTS (
                       SELECT 1 FROM library_roots
                       WHERE library_roots.id = library_entries.root_id
                         AND library_roots.storage_kind = 'desktop_directory'
                   )
               ))
               RETURNING id, copy_id, copy_sha256, file_name, captured_at, size_bytes, sha256,
                         context as "context: Json<RetroArchSaveContext>""#,
            recovery_id, copy_sha256, file_name, captured_at, size_bytes, save.fingerprint.sha256, save.content,
            launch_order, context as _, context as _, launch_order, copy_id,
            manual_fingerprint, manual_fingerprint
        )
        .fetch_optional(&mut *write)
        .await?
        .ok_or_else(|| {
            if launch_order.is_some() {
                invalid("The workspace changed before it could store the RetroArch save")
            } else if manual_fingerprint.is_some() {
                Error::LibraryChanged
            } else {
                invalid("Choose a desktop copy from the library")
            }
        })
    }

    /// Read workspace save history without reading or modifying the saved file contents.
    pub async fn save_history(&self, before: Option<&str>) -> Result<SaveHistoryPage> {
        const PAGE_SIZE: usize = 50;

        let mut read = self.pool.begin().await?;
        let before = match before {
            Some(id) => Some(
                sqlx::query_scalar!("SELECT sequence FROM save_snapshots WHERE id = ?", id)
                    .fetch_optional(&mut *read)
                    .await?
                    .ok_or_else(|| invalid("Choose a snapshot from the current save history"))?,
            ),
            None => None,
        };
        let limit = (PAGE_SIZE + 1) as i64;
        let rows = sqlx::query!(
            r#"SELECT snapshot.id, snapshot.copy_id, snapshot.copy_sha256, snapshot.file_name,
                      snapshot.captured_at, snapshot.size_bytes, snapshot.sha256,
                      snapshot.context AS "context: Json<RetroArchSaveContext>",
                      copy.file_name AS "copy_file_name?", copy.path AS "copy_path?",
                      copy.sha256 AS "current_sha256?",
                      (copy.availability = 'present') AS "copy_available?: bool"
               FROM save_snapshots AS snapshot
               LEFT JOIN library_entries AS copy ON copy.id = snapshot.copy_id
               WHERE snapshot.sequence <= coalesce(? - 1, 9223372036854775807)
               ORDER BY snapshot.sequence DESC LIMIT ?"#,
            before,
            limit,
        )
        .fetch_all(&mut *read)
        .await?;
        read.commit().await?;
        let next_before = (rows.len() > PAGE_SIZE).then(|| rows[PAGE_SIZE - 1].id.clone());
        let entries = rows
            .into_iter()
            .take(PAGE_SIZE)
            .map(|row| {
                let copy_state = match row.current_sha256.as_deref() {
                    None => SaveHistoryCopyState::Unavailable,
                    Some(sha256) if sha256 != row.copy_sha256 => {
                        SaveHistoryCopyState::EarlierVersion
                    }
                    Some(_) if row.copy_available == Some(true) => SaveHistoryCopyState::Current,
                    Some(_) => SaveHistoryCopyState::Missing,
                };
                SaveHistoryEntry {
                    snapshot: SaveSnapshot {
                        id: row.id,
                        copy_id: row.copy_id,
                        copy_sha256: row.copy_sha256,
                        file_name: row.file_name,
                        captured_at: row.captured_at,
                        size_bytes: row.size_bytes,
                        sha256: row.sha256,
                        context: row.context,
                    },
                    copy_file_name: row.copy_file_name,
                    copy_path: row.copy_path,
                    copy_state,
                }
            })
            .collect();
        Ok(SaveHistoryPage {
            entries,
            next_before,
        })
    }

    /// Read the chosen save and its exact tracked copy for a history review.
    pub async fn save_history_selection(&self, id: &str) -> Result<Option<SaveHistorySelection>> {
        let mut read = self.pool.begin().await?;
        let snapshot = read_snapshot_summary(&mut read, id)
            .await?
            .ok_or_else(missing_snapshot)?;
        let entry =
            inventory::entry_at_version(&mut read, &snapshot.copy_id, &snapshot.copy_sha256)
                .await?;
        read.commit().await?;
        Ok(entry.map(|entry| SaveHistorySelection { entry, snapshot }))
    }

    /// List up to 50 saved records without loading their file contents.
    pub async fn save_snapshots(
        &self,
        copy_id: &str,
        before: Option<&str>,
    ) -> Result<SaveSnapshotPage> {
        self.read_save_snapshots(copy_id, before, false).await
    }

    /// Read manual snapshots for this copy, including snapshots for earlier file versions.
    pub async fn manual_save_snapshots(
        &self,
        copy_id: &str,
        before: Option<&str>,
    ) -> Result<SaveSnapshotPage> {
        self.read_save_snapshots(copy_id, before, true).await
    }

    async fn read_save_snapshots(
        &self,
        copy_id: &str,
        before: Option<&str>,
        manual_only: bool,
    ) -> Result<SaveSnapshotPage> {
        let mut read = self.pool.begin().await?;
        let before = match before {
            Some(id) => Some(
                sqlx::query_scalar!(
                    "SELECT sequence FROM save_snapshots
                     WHERE copy_id = ? AND id = ? AND (NOT ? OR context IS NULL)",
                    copy_id,
                    id,
                    manual_only,
                )
                .fetch_optional(&mut *read)
                .await?
                .ok_or_else(|| invalid("Choose a snapshot ID from this copy's history"))?,
            ),
            None => None,
        };
        let mut snapshots = sqlx::query_as!(
            SaveSnapshot,
            r#"SELECT id, copy_id, copy_sha256, file_name, captured_at, size_bytes, sha256,
                      context as "context: Json<RetroArchSaveContext>"
             FROM save_snapshots WHERE copy_id = ? AND (NOT ? OR context IS NULL)
               AND sequence <= coalesce(? - 1, 9223372036854775807)
             ORDER BY sequence DESC LIMIT 51"#,
            copy_id,
            manual_only,
            before
        )
        .fetch_all(&mut *read)
        .await?;
        read.commit().await?;
        let has_more = snapshots.len() > 50;
        snapshots.truncate(50);
        let next_before = snapshots
            .last()
            .filter(|_| has_more)
            .map(|item| item.id.clone());
        Ok(SaveSnapshotPage {
            snapshots,
            next_before,
        })
    }

    /// Export one manual snapshot from this copy to a separate file.
    pub async fn restore_manual_save_snapshot(
        &self,
        copy_id: &str,
        id: &str,
        requested: &Path,
    ) -> Result<SaveRestore> {
        let mut read = self.pool.acquire().await?;
        let saved = stored_snapshot(&mut read, id).await?;
        drop(read);
        if saved.summary.copy_id != copy_id || saved.summary.context.is_some() {
            return Err(missing_snapshot());
        }
        let requested = requested.to_owned();
        let reserved = workspace_files(&self.database_path);
        let id = id.to_owned();
        tokio::task::spawn_blocking(move || {
            let output = available_destination(&requested)?;
            if reserved.contains(&output) {
                return Err(Error::BackupDestinationInUse(output));
            }
            publish_snapshot_file(
                id,
                &output,
                &saved.content,
                saved.summary.size_bytes,
                &saved.summary.sha256,
            )
        })
        .await?
    }

    /// Restore verified snapshot bytes to a new file.
    pub async fn restore_save_snapshot(&self, id: &str, requested: &Path) -> Result<SaveRestore> {
        let saved = sqlx::query!(
            "SELECT size_bytes, sha256, content FROM save_snapshots WHERE id = ?",
            id
        )
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(missing_snapshot)?;
        publish_snapshot(id, requested, saved.content, saved.size_bytes, saved.sha256).await
    }
}

#[cfg(any(test, all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
async fn checked_retroarch_owner(
    connection: &mut SqliteConnection,
    scope: &crate::RetroArchPlayScope,
    ra_hash: &str,
    system_id: u32,
) -> Result<Option<u32>> {
    match checked_retroarch_ownership(connection, scope, ra_hash, system_id).await? {
        Some((crate::RaOwnerState::Matched { game }, _)) => Ok(Some(game.game_id)),
        _ => Ok(None),
    }
}

#[cfg(any(test, all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
async fn checked_retroarch_ownership(
    connection: &mut SqliteConnection,
    scope: &crate::RetroArchPlayScope,
    ra_hash: &str,
    system_id: u32,
) -> Result<Option<(crate::RaOwnerState, bool)>> {
    let current =
        super::ra_game_index::read_game_ownership(connection, &scope.copy_id, system_id).await?;
    let Some(observation) = current.identity.observation else {
        return Ok(None);
    };
    let matches = observation.file_sha256 == scope.source_sha256
        && observation.ra_hash == ra_hash
        && matches!(
            current.identity.state,
            crate::RaIdentityState::ListedCompatible { listing }
                if listing.page_game_id == scope.page_game_id
        );
    Ok(matches.then_some((current.ownership, observation.raw_input)))
}

#[cfg(any(test, all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
async fn latest_retroarch_checkpoint(
    connection: &mut SqliteConnection,
    scope: &crate::RetroArchPlayScope,
    ra_hash: &str,
    system_id: u32,
    owner_game_id: Option<u32>,
) -> Result<Option<SaveSnapshot>> {
    let format = crate::emulators::retroarch_session::CHECKPOINT_FORMAT;
    Ok(sqlx::query_as!(
        SaveSnapshot,
        r#"SELECT id, copy_id, copy_sha256, file_name, captured_at, size_bytes, sha256,
                  context as "context: Json<RetroArchSaveContext>"
           FROM save_snapshots
           WHERE copy_id = ? AND copy_sha256 = ?
             AND json_extract(context, '$.format') = ?
             AND json_extract(context, '$.systemId') = ?
             AND json_extract(context, '$.pageGameId') = ?
             AND json_extract(context, '$.raHash') = ?
             AND json_extract(context, '$.ownerGameId') IS ?
             AND json_extract(context, '$.handoff') IS NULL
           ORDER BY json_extract(context, '$.launchOrder') DESC, id DESC
           LIMIT 1"#,
        scope.copy_id,
        scope.source_sha256,
        format,
        system_id,
        scope.page_game_id,
        ra_hash,
        owner_game_id,
    )
    .fetch_optional(connection)
    .await?)
}

async fn read_snapshot_summary(
    connection: &mut SqliteConnection,
    id: &str,
) -> Result<Option<SaveSnapshot>> {
    Ok(sqlx::query_as!(
        SaveSnapshot,
        r#"SELECT id, copy_id, copy_sha256, file_name, captured_at, size_bytes, sha256,
                      context AS "context: Json<RetroArchSaveContext>"
               FROM save_snapshots WHERE id = ?"#,
        id,
    )
    .fetch_optional(connection)
    .await?)
}

#[cfg(any(test, all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
async fn reviewed_checkpoint_matches_current(
    connection: &mut SqliteConnection,
    snapshot: &SaveSnapshot,
    scope: &crate::RetroArchPlayScope,
    ra_hash: &str,
    system_id: u32,
) -> Result<bool> {
    let owner_game_id =
        match checked_retroarch_ownership(connection, scope, ra_hash, system_id).await? {
            Some((crate::RaOwnerState::Matched { game }, _)) => Some(game.game_id),
            Some((crate::RaOwnerState::Unknown, _)) => None,
            _ => return Ok(false),
        };
    Ok(snapshot.copy_id == scope.copy_id
        && snapshot.copy_sha256 == scope.source_sha256
        && snapshot.context.as_ref().is_some_and(|context| {
            context.format == crate::emulators::retroarch_session::CHECKPOINT_FORMAT
                && context.system_id == system_id
                && context.page_game_id == scope.page_game_id
                && context.ra_hash == ra_hash
                && context.owner_game_id == owner_game_id
        }))
}

async fn stored_snapshot(
    connection: &mut SqliteConnection,
    id: &str,
) -> Result<StoredSaveSnapshot> {
    let max_bytes = MAX_SAVE_BYTES as i64;
    let row = sqlx::query!(
        r#"SELECT id, copy_id, copy_sha256, file_name, captured_at, size_bytes, sha256,
                  context as "context: Json<RetroArchSaveContext>",
                  CASE WHEN size_bytes BETWEEN 0 AND ? AND length(content) = size_bytes
                       THEN content END AS "content?: Vec<u8>"
           FROM save_snapshots WHERE id = ?"#,
        max_bytes,
        id
    )
    .fetch_optional(connection)
    .await?
    .ok_or_else(missing_snapshot)?;
    Ok(StoredSaveSnapshot {
        summary: SaveSnapshot {
            id: row.id,
            copy_id: row.copy_id,
            copy_sha256: row.copy_sha256,
            file_name: row.file_name,
            captured_at: row.captured_at,
            size_bytes: row.size_bytes,
            sha256: row.sha256,
            context: row.context,
        },
        content: row
            .content
            .ok_or_else(|| invalid("The saved bytes do not match the snapshot size"))?,
    })
}

async fn publish_snapshot(
    id: &str,
    requested: &Path,
    content: Vec<u8>,
    size_bytes: i64,
    sha256: String,
) -> Result<SaveRestore> {
    let snapshot_id = id.to_owned();
    let requested = requested.to_owned();
    tokio::task::spawn_blocking(move || {
        publish_snapshot_file(snapshot_id, &requested, &content, size_bytes, &sha256)
    })
    .await?
}

fn publish_snapshot_file(
    snapshot_id: String,
    requested: &Path,
    content: &[u8],
    size_bytes: i64,
    sha256: &str,
) -> Result<SaveRestore> {
    let exported = publish_save_file(requested, content, size_bytes, sha256)?;
    Ok(SaveRestore {
        snapshot_id,
        output: exported.output,
        size_bytes: exported.size_bytes,
        sha256: exported.sha256,
        directory_sync_error: exported.directory_sync_error,
    })
}

#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) fn export_verified_recovery_save(
    source: &Path,
    reserved: &[PathBuf],
    sha256: &str,
    requested: &Path,
) -> Result<SaveFileExport> {
    let recovered = verified_recovery(capture_file(source, reserved)?, sha256)?;
    publish_save_file(
        requested,
        &recovered.content,
        recovered.fingerprint.size_bytes as i64,
        sha256,
    )
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub(crate) fn export_verified_linux_recovery_file(
    source: &Path,
    reserved: &[PathBuf],
    sha256: &str,
    requested: &Path,
    open_private: impl Fn() -> std::io::Result<fs::File>,
) -> Result<SaveFileExport> {
    let (recovered, handle) =
        capture_verified_recovery_file(source, reserved, sha256, &open_private)?;
    publish_save_file_with_check(
        requested,
        &recovered.content,
        recovered.fingerprint.size_bytes as i64,
        sha256,
        || {
            let current = open_private()
                .and_then(same_file::Handle::from_file)
                .map_err(|error| file_error(source, error))?;
            if current == handle {
                Ok(current)
            } else {
                Err(source_changed())
            }
        },
    )
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub(crate) fn capture_verified_recovery_file(
    source: &Path,
    reserved: &[PathBuf],
    sha256: &str,
    open_private: impl FnOnce() -> std::io::Result<fs::File>,
) -> Result<(SaveBytes, same_file::Handle)> {
    let selected = fs::symlink_metadata(source).map_err(|error| file_error(source, error))?;
    let handle = open_private()
        .and_then(same_file::Handle::from_file)
        .map_err(|error| file_error(source, error))?;
    let recovered = verified_recovery(
        capture_opened_file(source, reserved, &handle, &selected)?,
        sha256,
    )?;
    Ok((recovered, handle))
}

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
fn verified_recovery(recovered: SaveBytes, sha256: &str) -> Result<SaveBytes> {
    if recovered.content.is_empty() || recovered.fingerprint.sha256 != sha256 {
        return Err(invalid(
            "The recovery file does not match its saved fingerprint",
        ));
    }
    Ok(recovered)
}

fn publish_save_file(
    requested: &Path,
    content: &[u8],
    size_bytes: i64,
    sha256: &str,
) -> Result<SaveFileExport> {
    publish_save_file_with_check(requested, content, size_bytes, sha256, || Ok(()))
}

fn publish_save_file_with_check<T>(
    requested: &Path,
    content: &[u8],
    size_bytes: i64,
    sha256: &str,
    check: impl FnOnce() -> Result<T>,
) -> Result<SaveFileExport> {
    let output = available_destination(requested)?;
    let output_name = output
        .to_str()
        .ok_or_else(|| Error::UnsupportedPath(output.clone()))?
        .to_owned();
    let (staged, verified) = stage_snapshot_bytes(content, size_bytes, sha256, &output)?;
    let directory_sync_error = staged
        .publish_with_check(&output, check)?
        .map(|error| error.to_string());
    Ok(SaveFileExport {
        output: output_name,
        size_bytes: verified.size_bytes,
        sha256: verified.sha256,
        directory_sync_error,
    })
}

pub(crate) fn stage_snapshot_bytes(
    content: &[u8],
    size_bytes: i64,
    sha256: &str,
    output: &Path,
) -> Result<(StagedOutput, LocalFingerprint)> {
    let directory = output
        .parent()
        .ok_or_else(|| invalid("Choose an existing output folder"))?;
    let size_bytes = u64::try_from(size_bytes)
        .ok()
        .filter(|size| *size <= MAX_SAVE_BYTES)
        .ok_or_else(|| invalid("The snapshot has an invalid file size"))?;
    let staged = StagedOutput::new(directory)?;
    let fingerprint = fingerprint_copy(content, staged.file(), size_bytes, || Ok(()))
        .map_err(|error| fingerprint_error(staged.path(), error))?;
    if fingerprint.sha256 != sha256 {
        return Err(invalid(
            "The saved bytes do not match the snapshot fingerprint",
        ));
    }
    let staged_read =
        open_no_follow(staged.path()).map_err(|error| file_error(staged.path(), error))?;
    let verified = fingerprint_reader(staged_read, Some(size_bytes), || Ok(()))
        .map_err(|error| fingerprint_error(staged.path(), error))?;
    if verified.sha256 != fingerprint.sha256 {
        return Err(invalid(
            "The staged file does not match the snapshot fingerprint",
        ));
    }
    Ok((staged, verified))
}

fn snapshot_file_name(path: &Path) -> Result<&str> {
    path.file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.chars().any(char::is_control))
        .ok_or_else(|| invalid("Choose a save file with a readable name"))
}

fn capture_file(path: &Path, reserved: &[PathBuf]) -> Result<SaveBytes> {
    let selected = fs::symlink_metadata(path).map_err(|error| file_error(path, error))?;
    if !selected.is_file() {
        return Err(invalid("Choose a regular save file"));
    }
    #[cfg(unix)]
    if reserved
        .iter()
        .any(|workspace| unix_workspace_alias(&selected, workspace))
    {
        return Err(workspace_source());
    }
    let handle = open_no_follow(path)
        .and_then(same_file::Handle::from_file)
        .map_err(|error| file_error(path, error))?;
    capture_opened_file(path, reserved, &handle, &selected)
}

fn capture_opened_file(
    path: &Path,
    reserved: &[PathBuf],
    handle: &same_file::Handle,
    selected: &fs::Metadata,
) -> Result<SaveBytes> {
    let mut file = handle.as_file();
    let metadata = file.metadata().map_err(|error| file_error(path, error))?;
    let size = metadata.len();
    if !selected.is_file() || !metadata.is_file() || size > MAX_SAVE_BYTES {
        return Err(invalid("Choose a regular save file of 8 MiB or less"));
    }
    if reserved
        .iter()
        .any(|workspace| opened_workspace_alias(handle, &metadata, workspace))
    {
        return Err(workspace_source());
    }
    #[cfg(unix)]
    if !same_inode(selected, &metadata) {
        return Err(source_changed());
    }
    if !still_selected(path, handle, &metadata)? {
        return Err(source_changed());
    }
    let mut content = Vec::with_capacity(size as usize);
    let observed = fingerprint_copy(&mut file, &mut content, size, || Ok(()))
        .map_err(|error| fingerprint_error(path, error))?;
    file.rewind().map_err(|error| file_error(path, error))?;
    let checked = fingerprint_reader(file, Some(size), || Ok(()))
        .map_err(|error| fingerprint_error(path, error))?;
    if observed.sha256 != checked.sha256 || !still_selected(path, handle, &metadata)? {
        return Err(source_changed());
    }
    Ok(SaveBytes {
        fingerprint: observed,
        content,
    })
}

#[cfg(unix)]
fn same_inode(first: &fs::Metadata, second: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    first.dev() == second.dev() && first.ino() == second.ino()
}

#[cfg(unix)]
fn opened_workspace_alias(_: &same_file::Handle, source: &fs::Metadata, workspace: &Path) -> bool {
    unix_workspace_alias(source, workspace)
}

#[cfg(unix)]
fn unix_workspace_alias(source: &fs::Metadata, workspace: &Path) -> bool {
    fs::metadata(workspace).is_ok_and(|other| same_inode(source, &other))
}

#[cfg(windows)]
fn opened_workspace_alias(source: &same_file::Handle, _: &fs::Metadata, workspace: &Path) -> bool {
    same_file::Handle::from_path(workspace).is_ok_and(|other| source == &other)
}

#[cfg(unix)]
fn still_selected(path: &Path, _: &same_file::Handle, opened: &fs::Metadata) -> Result<bool> {
    let current = fs::symlink_metadata(path).map_err(|error| file_error(path, error))?;
    Ok(current.is_file() && same_inode(opened, &current))
}

#[cfg(windows)]
fn still_selected(path: &Path, opened: &same_file::Handle, _: &fs::Metadata) -> Result<bool> {
    let current = open_no_follow(path)
        .and_then(same_file::Handle::from_file)
        .map_err(|error| file_error(path, error))?;
    Ok(opened == &current)
}

fn fingerprint_error(path: &Path, error: FingerprintError) -> Error {
    match error {
        FingerprintError::LengthChanged { .. } => {
            invalid("The file size changed while RADen read it")
        }
        FingerprintError::Io(error) | FingerprintError::Cancelled(error) => file_error(path, error),
    }
}

fn missing_snapshot() -> Error {
    invalid("Choose a saved snapshot ID from this workspace")
}

fn source_changed() -> Error {
    invalid("The save file changed while RADen read it. Try again after saving finishes")
}

fn workspace_source() -> Error {
    invalid("The selected file belongs to the workspace database. Choose a save file")
}

fn invalid(message: &'static str) -> Error {
    Error::InvalidSaveSnapshot(message)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "fixture errors must fail the test")]

    use super::*;

    #[tokio::test]
    async fn save_history_pages_across_copies_and_keeps_earlier_versions_visible() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        fs::create_dir(&games).unwrap();
        let original = games.join("original.nes");
        let second = games.join("separate.nes");
        fs::write(&original, b"synthetic cartridge").unwrap();
        fs::write(&second, b"separate playable bytes").unwrap();
        let library = Library::open(temp.path().join("library.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let copies = library.snapshot().await.unwrap().entries;
        let original_copy = copies
            .iter()
            .find(|entry| entry.file_name == "original.nes")
            .unwrap();
        let separate_copy = copies
            .iter()
            .find(|entry| entry.file_name == "separate.nes")
            .unwrap();
        let file = temp.path().join("local.srm");
        fs::write(&file, b"local save").unwrap();
        let empty = library.save_history(None).await.unwrap();
        assert!(empty.entries.is_empty());
        assert!(empty.next_before.is_none());

        let old = library
            .snapshot_selected_save(&original_copy.id, &original_copy.sha256, &file)
            .await
            .unwrap();
        let second_old = library
            .snapshot_selected_save(&separate_copy.id, &separate_copy.sha256, &file)
            .await
            .unwrap();
        let more = sqlx::query(
            "WITH RECURSIVE extra(i) AS (
                 VALUES (1) UNION ALL SELECT i + 1 FROM extra WHERE i < 50
             )
             INSERT INTO save_snapshots
                 (id, copy_id, copy_sha256, file_name, captured_at, size_bytes, sha256, content)
             SELECT printf('%032x', extra.i), saved.copy_id, saved.copy_sha256, saved.file_name,
                    saved.captured_at, saved.size_bytes, saved.sha256, saved.content
             FROM save_snapshots AS saved CROSS JOIN extra WHERE saved.id = ?",
        )
        .bind(&second_old.id)
        .execute(&library.pool)
        .await
        .unwrap();
        assert_eq!(more.rows_affected(), 50);
        let newest_page = library.save_history(None).await.unwrap();
        assert_eq!(newest_page.entries.len(), 50);
        let first_visible = &newest_page.entries[0];
        assert_eq!(first_visible.copy_state, SaveHistoryCopyState::Current);
        assert_eq!(
            first_visible.copy_path.as_deref(),
            Some(separate_copy.path.as_str())
        );
        let selected = library
            .save_history_selection(&first_visible.snapshot.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(selected.entry.id, separate_copy.id);
        assert_eq!(selected.entry.sha256, separate_copy.sha256);
        assert_eq!(selected.snapshot.id, first_visible.snapshot.id);

        fs::write(&original, b"same location, new cartridge bytes").unwrap();
        fs::remove_file(&second).unwrap();
        library.scan(&games).await.unwrap();
        let earlier_page = library
            .save_history(newest_page.next_before.as_deref())
            .await
            .unwrap();
        assert!(earlier_page.next_before.is_none());
        assert_eq!(earlier_page.entries.len(), 2);
        assert_eq!(earlier_page.entries[0].snapshot.id, second_old.id);
        assert_eq!(
            earlier_page.entries[0].copy_state,
            SaveHistoryCopyState::Missing
        );
        assert_eq!(earlier_page.entries[1].snapshot.id, old.id);
        assert_eq!(
            earlier_page.entries[1].snapshot.copy_sha256,
            original_copy.sha256
        );
        assert_eq!(
            earlier_page.entries[1].copy_state,
            SaveHistoryCopyState::EarlierVersion
        );
        assert!(
            library
                .save_history_selection(&old.id)
                .await
                .unwrap()
                .is_none()
        );
        assert_eq!(
            library
                .save_history_selection(&second_old.id)
                .await
                .unwrap()
                .unwrap()
                .entry
                .availability,
            crate::Availability::Missing,
        );
        assert!(matches!(
            library.save_history(Some("unknown")).await,
            Err(Error::InvalidSaveSnapshot(_))
        ));
    }

    #[tokio::test]
    async fn manual_save_keeps_the_selected_copy_version_and_exports_without_overwriting() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        fs::create_dir(&games).unwrap();
        let cartridge = games.join("cartridge.nes");
        fs::write(&cartridge, b"synthetic cartridge").unwrap();
        let source = temp.path().join("original.srm");
        fs::write(&source, b"local save").unwrap();
        let database = temp.path().join("library.sqlite3");
        let library = Library::open(&database).await.unwrap();
        library.scan(&games).await.unwrap();
        let copy = library.snapshot().await.unwrap().entries.remove(0);
        assert!(matches!(
            library
                .snapshot_selected_save(&copy.id, &copy.sha256, &database)
                .await,
            Err(Error::InvalidSaveSnapshot(_))
        ));
        let snapshot = library
            .snapshot_selected_save(&copy.id, &copy.sha256, &source)
            .await
            .unwrap();
        assert!(snapshot.context.is_none());
        assert_eq!(snapshot.copy_sha256, copy.sha256);

        fs::write(&cartridge, b"changed cartridge bytes").unwrap();
        library.scan(&games).await.unwrap();
        assert!(matches!(
            library
                .snapshot_selected_save(&copy.id, &copy.sha256, &source)
                .await,
            Err(Error::LibraryChanged)
        ));
        drop(library);
        let library = Library::open(&database).await.unwrap();
        let snapshots = library
            .manual_save_snapshots(&copy.id, None)
            .await
            .unwrap()
            .snapshots;
        assert_eq!(snapshots.len(), 1);
        assert_eq!(snapshots[0].id, snapshot.id);
        assert_eq!(snapshots[0].copy_sha256, copy.sha256);
        assert!(matches!(
            library
                .restore_manual_save_snapshot(&copy.id, &snapshot.id, &source)
                .await,
            Err(Error::BackupDestinationInUse(_))
        ));
        let output = temp.path().join("export.srm");
        assert!(
            library
                .restore_manual_save_snapshot("other-copy", &snapshot.id, &output)
                .await
                .is_err()
        );
        assert!(!output.exists());
        library
            .restore_manual_save_snapshot(&copy.id, &snapshot.id, &output)
            .await
            .unwrap();
        assert_eq!(fs::read(&output).unwrap(), b"local save");
        assert_eq!(fs::read(&source).unwrap(), b"local save");
    }

    #[tokio::test]
    async fn recovery_retry_refuses_an_existing_snapshot_with_changed_bytes_or_order() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        fs::create_dir(&games).unwrap();
        fs::write(games.join("original.nes"), b"synthetic cartridge").unwrap();
        let library = LibraryLocation::Explicit(temp.path().join("library.sqlite3"))
            .open()
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let inventory = library.snapshot().await.unwrap();
        let copy = &inventory.entries[0];
        let bytes = b"captured SRAM";
        let save = SaveBytes {
            fingerprint: fingerprint_reader(bytes.as_slice(), None, || Ok(())).unwrap(),
            content: bytes.to_vec(),
        };
        let context = RetroArchSaveContext {
            system_id: 7,
            page_game_id: 42,
            owner_game_id: None,
            ra_hash: "a".repeat(32),
            listing_capture_sha256: "b".repeat(64),
            content_sha256: copy.sha256.clone(),
            retroarch_version: "1.22.2".into(),
            executable_sha256: "c".repeat(64),
            core_sha256: "d".repeat(64),
            format: "srm".into(),
            account_observed: None,
            mode_observed: None,
            input_snapshot_id: None,
            handoff: None,
        };
        let order = library.reserve_retroarch_play_order().await.unwrap();
        let id = "a".repeat(32);
        let publish = || {
            library.publish_save_snapshot(
                &copy.id,
                Some(&copy.sha256),
                "cartridge.srm",
                &save,
                Some(RetroArchSnapshotCapture {
                    context: &context,
                    launch_order: Some(order),
                    recovery_id: Some(id.clone()),
                    captured_at: Some("2026-12-01T00:00:00Z"),
                }),
            )
        };
        assert_eq!(publish().await.unwrap().id, id);
        assert_eq!(publish().await.unwrap().id, id);

        sqlx::query("UPDATE save_snapshots SET content = zeroblob(size_bytes) WHERE id = ?")
            .bind(&id)
            .execute(&library.pool)
            .await
            .unwrap();
        let changed_bytes = publish().await;

        sqlx::query("UPDATE save_snapshots SET content = ?, context = json_remove(context, '$.launchOrder') WHERE id = ?")
            .bind(bytes.as_slice())
            .bind(&id)
            .execute(&library.pool)
            .await
            .unwrap();
        let missing_order = publish().await;

        assert!(matches!(changed_bytes, Err(Error::InvalidSaveSnapshot(_))));
        assert!(matches!(missing_order, Err(Error::InvalidSaveSnapshot(_))));
        assert_eq!(
            library
                .save_snapshots(&copy.id, None)
                .await
                .unwrap()
                .snapshots
                .len(),
            1
        );
    }

    #[tokio::test]
    async fn retroarch_input_requires_verified_bytes_and_matching_copy_revision() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        tokio::fs::create_dir(&games).await.unwrap();
        let mut cartridge = vec![0_u8; 16 + 16_384];
        cartridge[..5].copy_from_slice(b"NES\x1a\x01");
        tokio::fs::write(games.join("sample.nes"), cartridge)
            .await
            .unwrap();
        let library = LibraryLocation::Explicit(temp.path().join("library.sqlite3"))
            .open()
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let inventory = library.snapshot().await.unwrap();
        let copy = &inventory.entries[0];
        let ra_hash = library
            .identify_ra_copy(&copy.id, 7)
            .await
            .unwrap()
            .identity
            .unwrap()
            .observation
            .unwrap()
            .ra_hash;
        let listing_path = temp.path().join("listing.json");
        let listing = |game_id: u32| {
            serde_json::json!({
                "formatVersion": 1, "systemId": 7, "pageGameId": game_id,
                "sourceUrl": format!("https://retroachievements.org/game/{game_id}/hashes"),
                "title": "Synthetic public listing", "listedHashCount": 1,
                "capturedAt": jiff::Timestamp::now().to_string(),
                "hashes": [{"md5": ra_hash, "labels": []}]
            })
            .to_string()
        };
        let save = SaveBytes {
            fingerprint: fingerprint_reader(b"original SRAM".as_slice(), None, || Ok(())).unwrap(),
            content: b"original SRAM".to_vec(),
        };
        let context = || RetroArchSaveContext {
            system_id: 7,
            page_game_id: 5,
            owner_game_id: None,
            ra_hash: ra_hash.clone(),
            listing_capture_sha256: "initial listing".into(),
            content_sha256: "content hash".into(),
            retroarch_version: "1.22.2".into(),
            executable_sha256: "emulator hash".into(),
            core_sha256: "core hash".into(),
            format: "srm".into(),
            account_observed: None,
            mode_observed: None,
            input_snapshot_id: None,
            handoff: None,
        };
        #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
        {
            let truncated = temp.path().join("truncated.srm");
            tokio::fs::write(&truncated, vec![0_u8; 8192])
                .await
                .unwrap();
            let order = library.reserve_retroarch_play_order().await.unwrap();
            let result = library
                .snapshot_retroarch_save(
                    None,
                    &copy.id,
                    &copy.sha256,
                    crate::emulators::retroarch_session::RetroArchSaveFile {
                        path: &truncated,
                        expected_bytes: Some(128 * 1024),
                    },
                    context(),
                    order,
                )
                .await;
            assert!(matches!(result, Err(Error::InvalidSaveSnapshot(_))));
            let recovered = library
                .snapshot_retroarch_save(
                    None,
                    &copy.id,
                    &"0".repeat(64),
                    crate::emulators::retroarch_session::RetroArchSaveFile {
                        path: &truncated,
                        expected_bytes: Some(8192),
                    },
                    context(),
                    order,
                )
                .await
                .unwrap();
            let crate::RetroArchSaveCapture::Failed {
                code,
                retained_file: Some(retained),
                ..
            } = recovered
            else {
                panic!("Expected the unrecorded RetroArch save to be retained");
            };
            assert_eq!(code, Error::InvalidSaveSnapshot("").code());
            let retained = Path::new(&retained);
            let (base, key) =
                crate::channel::explicit_workspace_cache(library.database_path()).unwrap();
            // Windows package redirection can differ between the namespace and the workspace.
            let cache = fs::canonicalize(
                base.join(crate::channel::RETROARCH_WORKSPACE_NAMESPACE)
                    .join(key),
            )
            .unwrap();
            assert!(fs::canonicalize(retained).unwrap().starts_with(&cache));
            assert_eq!(fs::read(retained).unwrap(), fs::read(&truncated).unwrap());
            assert!(!temp.path().join("cache").exists());
            fs::remove_dir_all(cache).unwrap();
            assert!(
                library
                    .save_snapshots(&copy.id, None)
                    .await
                    .unwrap()
                    .snapshots
                    .is_empty()
            );
        }
        let snapshot = library
            .publish_save_snapshot(
                &copy.id,
                None,
                "cartridge.srm",
                &save,
                Some(RetroArchSnapshotCapture {
                    context: &context(),
                    launch_order: None,
                    recovery_id: None,
                    captured_at: None,
                }),
            )
            .await
            .unwrap();
        assert!(
            library
                .manual_save_snapshots(&copy.id, None)
                .await
                .unwrap()
                .snapshots
                .is_empty()
        );
        assert!(
            library
                .restore_manual_save_snapshot(
                    &copy.id,
                    &snapshot.id,
                    &temp.path().join("managed.srm")
                )
                .await
                .is_err()
        );
        let reviewed = library
            .compare_saved_snapshots(&snapshot.id, &snapshot.id)
            .await
            .unwrap();
        assert_eq!(
            reviewed.first.context.unwrap().0.listing_capture_sha256,
            "initial listing"
        );
        let mut expected = snapshot.context.unwrap().0;
        expected.listing_capture_sha256 = "new listing".into();
        expected.input_snapshot_id = Some(snapshot.id.clone());
        let output = temp.path().join("cartridge.srm");
        let stage = |revision| {
            library.stage_retroarch_snapshot(
                &snapshot.id,
                &copy.id,
                revision,
                &expected,
                &output,
                None,
            )
        };
        assert!(matches!(
            stage("different revision").await,
            Err(Error::InvalidSaveSnapshot(_))
        ));
        assert!(!output.exists());

        let staged = stage(&copy.sha256).await.unwrap();
        assert_eq!(tokio::fs::read(&output).await.unwrap(), save.content);
        let scope = crate::RetroArchPlayScope {
            copy_id: copy.id.clone(),
            source_sha256: copy.sha256.clone(),
            page_game_id: 5,
        };
        let order = library.reserve_retroarch_play_order().await.unwrap();
        let guard_reviewed = |fingerprint| {
            library.guard_retroarch_launch(
                order,
                &scope,
                &ra_hash,
                Some((
                    LaunchSnapshot::Reviewed {
                        staged: &staged,
                        expected_sha256: fingerprint,
                    },
                    7,
                )),
                None,
            )
        };
        guard_reviewed(&staged.sha256)
            .await
            .unwrap()
            .rollback()
            .await
            .unwrap();
        assert!(matches!(
            guard_reviewed("different reviewed bytes").await,
            Err(Error::InvalidSaveSnapshot(_))
        ));
        sqlx::query("UPDATE save_snapshots SET file_name = ? WHERE id = ?")
            .bind("changed.srm")
            .bind(&snapshot.id)
            .execute(&library.pool)
            .await
            .unwrap();
        assert!(matches!(
            guard_reviewed(&staged.sha256).await,
            Err(Error::InvalidSaveSnapshot(_))
        ));
        tokio::fs::remove_file(&output).await.unwrap();
        sqlx::query("UPDATE save_snapshots SET content = ? WHERE id = ?")
            .bind(b"changed SRAM!".as_slice())
            .bind(&snapshot.id)
            .execute(&library.pool)
            .await
            .unwrap();
        assert!(matches!(
            stage(&copy.sha256).await,
            Err(Error::InvalidSaveSnapshot(_))
        ));
        assert!(!output.exists());

        let received_context = RetroArchSaveContext {
            handoff: Some(SaveHandoffOrigin {
                source_snapshot_id: "a".repeat(32),
                receipt_sha256: "b".repeat(64),
                owning_game_id: 13,
            }),
            ..context()
        };
        let received = library
            .publish_save_snapshot(
                &copy.id,
                Some(&copy.sha256),
                "received.srm",
                &save,
                Some(RetroArchSnapshotCapture {
                    context: &received_context,
                    launch_order: None,
                    recovery_id: None,
                    captured_at: None,
                }),
            )
            .await
            .unwrap();
        let stage_received = |owner| {
            library.stage_retroarch_snapshot(
                &received.id,
                &copy.id,
                &copy.sha256,
                &expected,
                &output,
                owner,
            )
        };
        assert!(matches!(
            stage_received(Some(15)).await,
            Err(Error::InvalidSaveSnapshot(
                "The received save belongs to a different RetroAchievements game"
            ))
        ));
        assert!(!output.exists());
        assert_eq!(stage_received(Some(13)).await.unwrap().id, received.id);
        assert_eq!(tokio::fs::read(&output).await.unwrap(), save.content);

        assert!(
            library
                .verified_retroarch_checkpoint(&scope, &ra_hash, 7, None, |_| true)
                .await
                .unwrap()
                .is_none()
        );
        expected.format = crate::emulators::retroarch_session::CHECKPOINT_FORMAT.into();
        let received_checkpoint_context = RetroArchSaveContext {
            format: expected.format.clone(),
            owner_game_id: Some(13),
            ..received_context
        };
        library
            .publish_save_snapshot(
                &copy.id,
                Some(&copy.sha256),
                "received.state.auto",
                &save,
                Some(RetroArchSnapshotCapture {
                    context: &received_checkpoint_context,
                    launch_order: None,
                    recovery_id: None,
                    captured_at: None,
                }),
            )
            .await
            .unwrap();
        {
            let mut read = library.pool.acquire().await.unwrap();
            // Even without another checkpoint, a transfer must be explicitly selected.
            assert!(
                latest_retroarch_checkpoint(&mut read, &scope, &ra_hash, 7, Some(13))
                    .await
                    .unwrap()
                    .is_none()
            );
        }
        let order = library.reserve_retroarch_play_order().await.unwrap();
        let checkpoint = library
            .publish_save_snapshot(
                &copy.id,
                Some(&copy.sha256),
                "cartridge.state.auto",
                &save,
                Some(RetroArchSnapshotCapture {
                    context: &expected,
                    launch_order: Some(order),
                    recovery_id: None,
                    captured_at: None,
                }),
            )
            .await
            .unwrap();
        let latest = library
            .verified_retroarch_checkpoint(&scope, &ra_hash, 7, None, |_| true)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(latest.id, checkpoint.id);
        let mut other_system = context();
        other_system.system_id = crate::store::GAME_BOY_COLOR_SYSTEM_ID;
        other_system.format = crate::emulators::retroarch_session::CHECKPOINT_FORMAT.into();
        let other_order = library.reserve_retroarch_play_order().await.unwrap();
        let other = library
            .publish_save_snapshot(
                &copy.id,
                Some(&copy.sha256),
                "cartridge.state.auto",
                &save,
                Some(RetroArchSnapshotCapture {
                    context: &other_system,
                    launch_order: Some(other_order),
                    recovery_id: None,
                    captured_at: None,
                }),
            )
            .await
            .unwrap();
        assert_eq!(
            library
                .verified_retroarch_checkpoint(&scope, &ra_hash, 7, None, |_| true)
                .await
                .unwrap()
                .unwrap()
                .id,
            checkpoint.id,
        );
        assert_eq!(
            library
                .verified_retroarch_checkpoint(
                    &scope,
                    &ra_hash,
                    crate::store::GAME_BOY_COLOR_SYSTEM_ID,
                    None,
                    |_| true,
                )
                .await
                .unwrap()
                .unwrap()
                .id,
            other.id,
        );
        library
            .guard_retroarch_launch(
                other_order,
                &scope,
                &ra_hash,
                Some((LaunchSnapshot::LatestCheckpoint(&checkpoint.id), 7)),
                Some((7, LaunchOwner::Current(None))),
            )
            .await
            .unwrap()
            .rollback()
            .await
            .unwrap();
        assert!(
            library
                .verified_retroarch_checkpoint(&scope, "another hash", 7, None, |_| true)
                .await
                .unwrap()
                .is_none()
        );
        let next_order = library.reserve_retroarch_play_order().await.unwrap();
        let older_id = latest.id;
        let matching_context = latest.context.unwrap().0;
        let next = library
            .publish_save_snapshot(
                &copy.id,
                Some(&copy.sha256),
                "cartridge.state.auto",
                &save,
                Some(RetroArchSnapshotCapture {
                    context: &matching_context,
                    launch_order: Some(next_order),
                    recovery_id: None,
                    captured_at: None,
                }),
            )
            .await
            .unwrap();
        assert!(
            library
                .verified_retroarch_checkpoint(&scope, &ra_hash, 7, Some(&older_id), |_| true)
                .await
                .unwrap()
                .is_none()
        );
        tokio::fs::write(&listing_path, listing(5)).await.unwrap();
        library.import_ra_capture(&listing_path).await.unwrap();
        let verified_unowned = LaunchOwner::Unowned { raw_input: false };
        library
            .guard_retroarch_launch(
                next_order,
                &scope,
                &ra_hash,
                None,
                Some((7, verified_unowned)),
            )
            .await
            .unwrap()
            .rollback()
            .await
            .unwrap();
        let earlier = library
            .verified_retroarch_checkpoint(&scope, &ra_hash, 7, Some(&older_id), |_| true)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(earlier.id, older_id);
        assert_ne!(earlier.id, next.id);
        assert!(
            library
                .verified_retroarch_checkpoint(&scope, &ra_hash, 7, Some(&other.id), |_| true)
                .await
                .unwrap()
                .is_none()
        );
        library
            .guard_retroarch_launch(
                next_order,
                &scope,
                &ra_hash,
                Some((
                    LaunchSnapshot::Reviewed {
                        staged: &earlier,
                        expected_sha256: &earlier.sha256,
                    },
                    7,
                )),
                None,
            )
            .await
            .unwrap()
            .rollback()
            .await
            .unwrap();
        assert!(matches!(
            library
                .guard_retroarch_launch(
                    next_order,
                    &scope,
                    &ra_hash,
                    Some((
                        LaunchSnapshot::Reviewed {
                            staged: &earlier,
                            expected_sha256: "different verified bytes",
                        },
                        7,
                    )),
                    None,
                )
                .await,
            Err(Error::InvalidSaveSnapshot(
                "The selected save changed. Open it again from Save history."
            ))
        ));
        assert!(matches!(
            library
                .guard_retroarch_launch(
                    next_order,
                    &scope,
                    &ra_hash,
                    Some((LaunchSnapshot::LatestCheckpoint(&older_id), 7)),
                    None,
                )
                .await,
            Err(Error::InvalidSaveSnapshot(
                "The saved checkpoint changed. Open the latest checkpoint."
            ))
        ));
        library
            .guard_retroarch_launch(
                next_order,
                &scope,
                &ra_hash,
                Some((LaunchSnapshot::LatestCheckpoint(&next.id), 7)),
                None,
            )
            .await
            .unwrap()
            .rollback()
            .await
            .unwrap();
        tokio::fs::write(&listing_path, listing(6)).await.unwrap();
        library.import_ra_capture(&listing_path).await.unwrap();
        assert!(matches!(
            library
                .guard_retroarch_launch(
                    next_order,
                    &scope,
                    &ra_hash,
                    None,
                    Some((7, verified_unowned))
                )
                .await,
            Err(Error::LibraryChanged)
        ));
        assert!(matches!(
            library
                .guard_retroarch_launch(
                    next_order,
                    &scope,
                    &ra_hash,
                    Some((
                        LaunchSnapshot::Reviewed {
                            staged: &earlier,
                            expected_sha256: &earlier.sha256,
                        },
                        7,
                    )),
                    None,
                )
                .await,
            Err(Error::InvalidSaveSnapshot(
                "The selected checkpoint changed. Open it again from Save history."
            ))
        ));
        let matching_context = next.context.unwrap().0;
        sqlx::query(
            "UPDATE retroarch_play_order SET invalid_through_order = ? WHERE singleton = 1",
        )
        .bind(next_order)
        .execute(&library.pool)
        .await
        .unwrap();
        assert!(matches!(
            library
                .guard_retroarch_launch(
                    next_order,
                    &scope,
                    &ra_hash,
                    Some((LaunchSnapshot::LatestCheckpoint(&next.id), 7)),
                    None,
                )
                .await,
            Err(Error::InvalidSaveSnapshot(
                "The workspace changed while preparing the RetroArch launch"
            ))
        ));
        assert!(matches!(
            library
                .publish_save_snapshot(
                    &copy.id,
                    Some(&copy.sha256),
                    "cartridge.state.auto",
                    &save,
                    Some(RetroArchSnapshotCapture {
                        context: &matching_context,
                        launch_order: Some(order),
                        recovery_id: None,
                        captured_at: None,
                    }),
                )
                .await,
            Err(Error::InvalidSaveSnapshot(_))
        ));
        assert_eq!(
            library
                .verified_retroarch_checkpoint(&scope, &ra_hash, 7, None, |_| true)
                .await
                .unwrap()
                .unwrap()
                .id,
            next.id
        );
        sqlx::query("UPDATE save_snapshots SET content = zeroblob(size_bytes) WHERE id = ?")
            .bind(&next.id)
            .execute(&library.pool)
            .await
            .unwrap();
        assert!(matches!(
            library
                .verified_retroarch_checkpoint(&scope, &ra_hash, 7, None, |_| true)
                .await,
            Err(Error::InvalidSaveSnapshot(
                "The saved bytes do not match the snapshot fingerprint"
            ))
        ));
        sqlx::query("UPDATE save_snapshots SET content = X'', size_bytes = 0 WHERE id = ?")
            .bind(&next.id)
            .execute(&library.pool)
            .await
            .unwrap();
        assert!(matches!(
            library
                .verified_retroarch_checkpoint(&scope, &ra_hash, 7, None, |_| true)
                .await,
            Err(Error::InvalidSaveSnapshot("The saved checkpoint is empty"))
        ));
        let later_order = library.reserve_retroarch_play_order().await.unwrap();
        assert!(matches!(
            library
                .guard_retroarch_launch(
                    later_order,
                    &scope,
                    &ra_hash,
                    Some((LaunchSnapshot::LatestCheckpoint(&older_id), 7)),
                    None,
                )
                .await,
            Err(Error::InvalidSaveSnapshot(
                "The saved checkpoint changed. Open the latest checkpoint."
            ))
        ));
        assert!(
            library
                .verified_retroarch_checkpoint(&scope, &ra_hash, 7, None, |_| false)
                .await
                .unwrap()
                .is_none()
        );
        library
            .retroarch_snapshot(&older_id, &scope.copy_id, &scope.source_sha256)
            .await
            .unwrap()
            .verify()
            .unwrap();

        // A managed cartridge save without a launch-order fence keeps the
        // version the emulator actually played, even after a rescan.
        fs::write(games.join("sample.nes"), b"replacement cartridge").unwrap();
        library.scan(&games).await.unwrap();
        let current = library.snapshot().await.unwrap().entries.remove(0);
        assert_eq!(current.id, copy.id);
        assert_ne!(current.sha256, copy.sha256);
        let completed_save = library
            .publish_save_snapshot(
                &copy.id,
                Some(&copy.sha256),
                "cartridge.srm",
                &save,
                Some(RetroArchSnapshotCapture {
                    context: &context(),
                    launch_order: None,
                    recovery_id: None,
                    captured_at: None,
                }),
            )
            .await
            .unwrap();
        assert_eq!(completed_save.copy_sha256, copy.sha256);
        assert!(completed_save.context.is_some());
    }

    #[tokio::test]
    async fn handoff_receipt_refuses_malformed_snapshot_ids_accepted_by_sqlite() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        tokio::fs::create_dir(&games).await.unwrap();
        tokio::fs::write(games.join("sample.nes"), b"synthetic game")
            .await
            .unwrap();
        let library = LibraryLocation::Explicit(temp.path().join("library.sqlite3"))
            .open()
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let copy = &library.snapshot().await.unwrap().entries[0];
        let bytes = b"verified save";
        let snapshot = library
            .publish_save_snapshot(
                &copy.id,
                None,
                "cartridge.srm",
                &SaveBytes {
                    fingerprint: fingerprint_reader(bytes.as_slice(), None, || Ok(())).unwrap(),
                    content: bytes.to_vec(),
                },
                None,
            )
            .await
            .unwrap();
        let output = temp.path().join("handoff.json");
        let mut current_id = snapshot.id;
        for malformed in [
            "z".repeat(32),
            format!("{}\0{}", "a".repeat(32), "a".repeat(65_537)),
        ] {
            sqlx::query("UPDATE save_snapshots SET id = ? WHERE id = ?")
                .bind(&malformed)
                .bind(&current_id)
                .execute(&library.pool)
                .await
                .unwrap();
            let mut connection = library.pool.acquire().await.unwrap();
            let damaged = stored_snapshot(&mut connection, &malformed).await.unwrap();
            assert!(matches!(
                damaged.publish_handoff_receipt(&output, None),
                Err(Error::InvalidSaveSnapshot(_))
            ));
            assert!(!output.exists());
            current_id = malformed;
        }
    }

    #[tokio::test]
    async fn reviewed_save_handoff_refuses_a_different_matching_pair() {
        let directory = tempfile::tempdir().unwrap();
        let receipt = directory.path().join("save.json");
        let candidate = directory.path().join("received.srm");
        let output = directory.path().join("kept.srm");
        let write_pair = |id, bytes: &[u8]| {
            let measured = fingerprint_reader(bytes, None, || Ok(())).unwrap();
            std::fs::write(&candidate, bytes).unwrap();
            std::fs::write(
                &receipt,
                serde_json::to_vec(&SaveRestore {
                    snapshot_id: id,
                    output: "exported.srm".into(),
                    size_bytes: measured.size_bytes,
                    sha256: measured.sha256,
                    directory_sync_error: None,
                })
                .unwrap(),
            )
            .unwrap();
        };
        write_pair("a".repeat(32), b"earlier save");
        let original = verify_restored_save(&receipt, &candidate).await.unwrap();
        assert!(original.bytes_match);
        write_pair("b".repeat(32), b"changed save");
        let changed = verify_restored_save(&receipt, &candidate).await.unwrap();
        assert!(changed.bytes_match);
        assert!(matches!(
            copy_reviewed_restored_save(&receipt, &candidate, &output, original).await,
            Err(Error::InvalidSaveSnapshot(_))
        ));
        assert!(!output.exists());
        let kept = copy_reviewed_restored_save(&receipt, &candidate, &output, changed)
            .await
            .unwrap();
        assert_eq!(kept.snapshot_id, "b".repeat(32));
        assert_eq!(std::fs::read(&output).unwrap(), b"changed save");
        assert_eq!(std::fs::read(&candidate).unwrap(), b"changed save");
    }

    #[tokio::test]
    async fn restore_refuses_saved_bytes_that_do_not_match_their_fingerprint() {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        tokio::fs::create_dir(&games).await.unwrap();
        tokio::fs::write(games.join("sample.nes"), b"synthetic game")
            .await
            .unwrap();
        let save = temp.path().join("sample.srm");
        let output = temp.path().join("restored.srm");
        tokio::fs::write(&save, b"earlier save").await.unwrap();
        let location = LibraryLocation::Explicit(temp.path().join("library.sqlite3"));
        let library = location.open().await.unwrap();
        library.scan(&games).await.unwrap();
        let inventory = library.snapshot().await.unwrap();
        let copy_id = &inventory.entries[0].id;
        library.pool.close().await;
        let snapshot = location.snapshot_save(copy_id, &save).await.unwrap();
        let library = location.open().await.unwrap();
        let valid_output = temp.path().join("verified.srm");
        library
            .restore_save_snapshot(&snapshot.id, &valid_output)
            .await
            .unwrap();
        assert_eq!(
            tokio::fs::read(&valid_output).await.unwrap(),
            b"earlier save"
        );
        assert!(matches!(
            library
                .restore_save_snapshot(&snapshot.id, &valid_output)
                .await,
            Err(Error::BackupDestinationInUse(_))
        ));
        sqlx::query("UPDATE save_snapshots SET content = ? WHERE id = ?")
            .bind(b"damaged save".as_slice())
            .bind(&snapshot.id)
            .execute(&library.pool)
            .await
            .unwrap();
        let failure = library
            .restore_save_snapshot(&snapshot.id, &output)
            .await
            .unwrap_err();
        assert!(matches!(failure, Error::InvalidSaveSnapshot(_)));
        let comparison = library
            .compare_saved_snapshots(&snapshot.id, &snapshot.id)
            .await
            .unwrap_err();
        assert!(matches!(
            comparison,
            Error::InvalidSaveSnapshot("The saved bytes do not match the snapshot fingerprint")
        ));
        library.pool.close().await;
        assert!(matches!(
            location.compare_save_snapshot(&snapshot.id, &save).await,
            Err(Error::InvalidSaveSnapshot(
                "The saved bytes do not match the snapshot fingerprint"
            ))
        ));
        assert!(!output.exists());
        assert_eq!(tokio::fs::read(save).await.unwrap(), b"earlier save");
    }
}

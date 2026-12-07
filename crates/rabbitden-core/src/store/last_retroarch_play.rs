use super::ra_identity::{GAME_BOY_ADVANCE_SYSTEM_ID, GAME_BOY_COLOR_SYSTEM_ID, SNES_SYSTEM_ID};
use crate::{Error, Library, Result, RetroArchSystem};
use serde::Serialize;
use sqlx::SqliteConnection;

mod report_draft;
mod support_context;

pub use report_draft::{RetroArchFrontendReport, RetroArchFrontendReportInput};
pub use support_context::{RetroArchSupportContext, RetroArchSupportListing};

#[cfg(any(windows, test, all(target_os = "linux", target_arch = "x86_64")))]
use crate::RetroArchPlayScope;
#[cfg(any(windows, test, all(target_os = "linux", target_arch = "x86_64")))]
use jiff::Timestamp;

/// The last verified local RetroArch play of the currently inventoried copy.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LastRetroArchPlay {
    pub copy_id: String,
    pub session_id: String,
    pub source_sha256: String,
    pub system_id: u32,
    pub page_game_id: u32,
    pub ra_hash: String,
    pub started_at: String,
}

/// A system represented by a checked desktop play target.
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RetroArchPlayTargetSystem {
    NesFamicom,
    GameBoy,
    SuperNintendo,
    GameBoyAdvance,
}

impl From<RetroArchSystem> for RetroArchPlayTargetSystem {
    fn from(system: RetroArchSystem) -> Self {
        match system {
            RetroArchSystem::NesFamicom => Self::NesFamicom,
            RetroArchSystem::GameBoy => Self::GameBoy,
        }
    }
}

/// A copy and listing that can be passed to the checked RetroArch launch.
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RetroArchPlayTarget {
    pub copy_id: String,
    pub source_sha256: String,
    pub file_name: String,
    pub system: RetroArchPlayTargetSystem,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub listing_capture_sha256: Option<String>,
    /// The saved game owner observed at the start of the most recent play, if known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recent_owner_game_id: Option<u32>,
    pub page_game_id: u32,
    pub ra_hash: String,
}

async fn read_last_retroarch_play(
    read: &mut SqliteConnection,
    copy_id: &str,
) -> Result<Option<LastRetroArchPlay>> {
    let row = sqlx::query!(
        "SELECT play.copy_id, play.session_id, play.source_sha256,
                    play.system_id, play.page_game_id, play.ra_hash, play.started_at
             FROM last_retroarch_play AS play
             JOIN library_entries AS entry
               ON entry.id = play.copy_id AND entry.sha256 = play.source_sha256
             WHERE play.copy_id = ?",
        copy_id,
    )
    .fetch_optional(read)
    .await?;
    row.map(|play| {
        Ok(LastRetroArchPlay {
            copy_id: play.copy_id,
            session_id: play.session_id,
            source_sha256: play.source_sha256,
            system_id: u32::try_from(play.system_id)
                .map_err(|_| Error::InvalidStoredValue("Invalid RetroArch system ID".into()))?,
            page_game_id: u32::try_from(play.page_game_id)
                .map_err(|_| Error::InvalidStoredValue("Invalid RetroArch listing ID".into()))?,
            ra_hash: play.ra_hash,
            started_at: play.started_at,
        })
    })
    .transpose()
}

impl Library {
    /// Read the last verified play for the same inventory bytes. No emulator
    /// observation, save state, or network access takes place during this read.
    pub async fn last_retroarch_play(&self, copy_id: &str) -> Result<Option<LastRetroArchPlay>> {
        let mut read = self.pool.acquire().await?;
        read_last_retroarch_play(&mut read, copy_id).await
    }

    pub async fn recent_retroarch_play(
        &self,
        system: Option<RetroArchSystem>,
    ) -> Result<Option<RetroArchPlayTarget>> {
        self.recent_retroarch_target(system, false, false, false)
            .await
    }

    /// Read the most recent current copy for the supported desktop profiles.
    pub async fn recent_retroarch_target(
        &self,
        system: Option<RetroArchSystem>,
        game_boy_color: bool,
        super_nintendo: bool,
        game_boy_advance: bool,
    ) -> Result<Option<RetroArchPlayTarget>> {
        // Use the indexed play order and require a current, unique listing
        // for the raw cartridge profiles.
        let system_id = system.map(|system| i64::from(system.system_id()));
        let color_id = i64::from(GAME_BOY_COLOR_SYSTEM_ID);
        let snes_id = i64::from(SNES_SYSTEM_ID);
        let gba_id = i64::from(GAME_BOY_ADVANCE_SYSTEM_ID);
        let row = sqlx::query!(
            r#"SELECT play.copy_id, play.source_sha256, entry.file_name,
                      play.system_id, play.page_game_id, play.ra_hash, play.owner_game_id,
                      capture.capture_sha256 AS "raw_listing_sha256?"
               FROM last_retroarch_play AS play
               CROSS JOIN library_entries AS entry
                 ON entry.id = play.copy_id AND entry.sha256 = play.source_sha256
               LEFT JOIN ra_catalog_captures AS capture
                 ON ((? AND play.system_id = ?) OR (? AND play.system_id = ?)
                      OR (? AND play.system_id = ?))
                 AND capture.system_id = play.system_id AND capture.page_game_id = play.page_game_id
               WHERE entry.availability = 'present'
                 AND (
                     (play.system_id NOT IN (?, ?, ?) AND (? IS NULL OR play.system_id = ?))
                     OR (
                         capture.capture_sha256 IS NOT NULL
                         AND (
                             (play.system_id = ? AND entry.extension = 'gbc')
                             OR (play.system_id = ? AND entry.extension IN ('sfc', 'smc'))
                             OR (play.system_id = ? AND entry.extension = 'gba')
                         )
                         AND EXISTS (
                             SELECT 1 FROM library_roots AS root
                             WHERE root.id = entry.root_id AND root.storage_kind = 'desktop_directory'
                         )
                         AND EXISTS (
                             SELECT 1 FROM ra_catalog_hashes AS listed
                             WHERE listed.system_id = play.system_id
                               AND listed.page_game_id = play.page_game_id
                               AND listed.ra_hash = play.ra_hash
                         )
                         AND NOT EXISTS (
                             SELECT 1 FROM ra_catalog_hashes AS other
                             WHERE other.system_id = play.system_id
                               AND other.ra_hash = play.ra_hash
                               AND other.page_game_id <> play.page_game_id
                         )
                     )
                 )
               ORDER BY play.launch_order DESC, play.copy_id
               LIMIT 1"#,
            game_boy_color,
            color_id,
            super_nintendo,
            snes_id,
            game_boy_advance,
            gba_id,
            color_id,
            snes_id,
            gba_id,
            system_id,
            system_id,
            color_id,
            snes_id,
            gba_id,
        )
        .fetch_optional(&self.pool)
        .await?;
        row.map(|play| {
            let system = match play.system_id {
                id if id == snes_id => RetroArchPlayTargetSystem::SuperNintendo,
                id if id == gba_id => RetroArchPlayTargetSystem::GameBoyAdvance,
                id if id == color_id => RetroArchPlayTargetSystem::GameBoy,
                id => RetroArchSystem::from_system_id(id)?.into(),
            };
            Ok(RetroArchPlayTarget {
                copy_id: play.copy_id,
                source_sha256: play.source_sha256,
                file_name: play.file_name,
                system,
                listing_capture_sha256: play.raw_listing_sha256,
                recent_owner_game_id: play.owner_game_id.map(u32::try_from).transpose().map_err(
                    |_| Error::InvalidStoredValue("Invalid RetroArch game owner ID".into()),
                )?,
                page_game_id: u32::try_from(play.page_game_id).map_err(|_| {
                    Error::InvalidStoredValue("Invalid RetroArch listing ID".into())
                })?,
                ra_hash: play.ra_hash,
            })
        })
        .transpose()
    }

    #[cfg(any(windows, test, all(target_os = "linux", target_arch = "x86_64")))]
    pub(crate) async fn reserve_retroarch_play_order(&self) -> Result<i64> {
        self.reserve_retroarch_play_order_if_current(None)
            .await?
            .ok_or_else(|| sqlx::Error::RowNotFound.into())
    }

    #[cfg(any(windows, test, all(target_os = "linux", target_arch = "x86_64")))]
    pub(crate) async fn reserve_retroarch_play_order_if_current(
        &self,
        preparation_order: Option<i64>,
    ) -> Result<Option<i64>> {
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let order = sqlx::query_scalar!(
            "UPDATE retroarch_play_order SET last_order = last_order + 1
             WHERE singleton = 1
               AND (? IS NULL OR ? > invalid_through_order)
             RETURNING last_order",
            preparation_order,
            preparation_order,
        )
        .fetch_optional(&mut *write)
        .await?;
        write.commit().await?;
        Ok(order)
    }

    #[cfg(any(windows, test, all(target_os = "linux", target_arch = "x86_64")))]
    pub(crate) async fn record_last_retroarch_play(
        &self,
        scope: &RetroArchPlayScope,
        system_id: u32,
        ra_hash: &str,
        started_at: Timestamp,
        launch_order: i64,
        owner_game_id: Option<u32>,
    ) -> Result<()> {
        let system_id = i64::from(system_id);
        let page_game_id = i64::from(scope.page_game_id);
        let started_at = started_at.to_string();
        // An older session can close after a newer session. Only the current
        // source bytes and most recent start can replace the saved evidence.
        sqlx::query!(
            "INSERT INTO last_retroarch_play
                (copy_id, session_id, source_sha256, system_id, page_game_id, ra_hash, started_at, launch_order, owner_game_id)
             SELECT id, lower(hex(randomblob(16))), sha256, ?, ?, ?, ?, ?, ?
             FROM library_entries WHERE id = ? AND sha256 = ?
               AND ? > (SELECT invalid_through_order FROM retroarch_play_order WHERE singleton = 1)
             ON CONFLICT(copy_id) DO UPDATE SET
                session_id = excluded.session_id,
                source_sha256 = excluded.source_sha256,
                system_id = excluded.system_id,
                page_game_id = excluded.page_game_id,
                ra_hash = excluded.ra_hash,
                started_at = excluded.started_at,
                launch_order = excluded.launch_order,
                owner_game_id = excluded.owner_game_id
             WHERE excluded.launch_order > last_retroarch_play.launch_order",
            system_id,
            page_game_id,
            ra_hash,
            started_at,
            launch_order,
            owner_game_id,
            scope.copy_id,
            scope.source_sha256,
            launch_order,
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn play_scope(copy_id: &str, source_sha256: &str, page_game_id: u32) -> RetroArchPlayScope {
        RetroArchPlayScope {
            copy_id: copy_id.into(),
            source_sha256: source_sha256.into(),
            page_game_id,
        }
    }

    #[tokio::test]
    async fn reopening_keeps_the_latest_play_bound_to_the_inventoried_bytes() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("games");
        let database = directory.path().join("workspace/library.sqlite3");
        let file = root.join("game.gb");
        fs::create_dir(&root).unwrap();
        fs::write(&file, b"first-party synthetic bytes").unwrap();

        let library = Library::open(&database).await.unwrap();
        library.scan(&root).await.unwrap();
        let copy = library.snapshot().await.unwrap().entries.remove(0);
        let earlier_order = library.reserve_retroarch_play_order().await.unwrap();
        let later_order = library.reserve_retroarch_play_order().await.unwrap();
        // A backward wall-clock adjustment must not reverse the actual launch order.
        let earlier = "2026-01-01T00:00:00.0000009Z".parse().unwrap();
        let later = "2026-01-01T00:00:00.0000001Z".parse().unwrap();
        let hash = "a".repeat(32);
        library
            .record_last_retroarch_play(
                &play_scope(&copy.id, &copy.sha256, 91),
                4,
                &hash,
                later,
                later_order,
                None,
            )
            .await
            .unwrap();
        let first_record = library
            .last_retroarch_play(&copy.id)
            .await
            .unwrap()
            .unwrap();
        library
            .record_last_retroarch_play(
                &play_scope(&copy.id, &copy.sha256, 90),
                4,
                &hash,
                earlier,
                earlier_order,
                None,
            )
            .await
            .unwrap();
        drop(library);

        let library = Library::open(&database).await.unwrap();
        let saved = library
            .last_retroarch_play(&copy.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(saved.session_id, first_record.session_id);
        assert_eq!(saved.source_sha256, copy.sha256);
        assert_eq!(saved.system_id, 4);
        assert_eq!(saved.page_game_id, 91);
        assert_eq!(saved.started_at, later.to_string());

        fs::write(&file, b"other first-party synthetic bytes").unwrap();
        library.scan(&root).await.unwrap();
        assert!(
            library
                .last_retroarch_play(&copy.id)
                .await
                .unwrap()
                .is_none()
        );
    }

    #[tokio::test]
    async fn recent_play_skips_changed_and_missing_copies() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("games");
        let first = root.join("first.nes");
        let second = root.join("second.gb");
        fs::create_dir(&root).unwrap();
        fs::write(&first, b"first synthetic cartridge").unwrap();
        fs::write(&second, b"second synthetic cartridge").unwrap();

        let library = Library::open(&directory.path().join("library.sqlite3"))
            .await
            .unwrap();
        library.scan(&root).await.unwrap();
        assert!(library.recent_retroarch_play(None).await.unwrap().is_none());

        let entries = library.snapshot().await.unwrap().entries;
        let earlier = entries
            .iter()
            .find(|row| row.file_name == "first.nes")
            .unwrap();
        let later = entries
            .iter()
            .find(|row| row.file_name == "second.gb")
            .unwrap();
        let time = "2026-01-01T00:00:00Z".parse().unwrap();
        let hash = "a".repeat(32);
        for (copy, system, page) in [(earlier, 7, 90), (later, 4, 91)] {
            let order = library.reserve_retroarch_play_order().await.unwrap();
            library
                .record_last_retroarch_play(
                    &play_scope(&copy.id, &copy.sha256, page),
                    system,
                    &hash,
                    time,
                    order,
                    None,
                )
                .await
                .unwrap();
        }
        let recent = library.recent_retroarch_play(None).await.unwrap().unwrap();
        assert_eq!(recent.copy_id, later.id);
        assert_eq!(recent.source_sha256, later.sha256);
        assert_eq!(recent.file_name, "second.gb");
        assert!(matches!(recent.system, RetroArchPlayTargetSystem::GameBoy));
        assert_eq!(recent.page_game_id, 91);
        let recent_nes = library
            .recent_retroarch_play(Some(RetroArchSystem::NesFamicom))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(recent_nes.copy_id, earlier.id);

        fs::write(&second, b"a newer cartridge revision").unwrap();
        library.scan(&root).await.unwrap();
        let recent = library.recent_retroarch_play(None).await.unwrap().unwrap();
        assert_eq!(recent.copy_id, earlier.id);
        assert!(matches!(
            recent.system,
            RetroArchPlayTargetSystem::NesFamicom
        ));
        assert!(
            library
                .recent_retroarch_play(Some(RetroArchSystem::GameBoy))
                .await
                .unwrap()
                .is_none()
        );

        fs::remove_file(&first).unwrap();
        library.scan(&root).await.unwrap();
        assert!(library.recent_retroarch_play(None).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn recent_color_play_requires_a_current_unique_listing_and_present_copy() {
        assert_recent_raw_play(GAME_BOY_COLOR_SYSTEM_ID, "Cart.GBC").await;
    }

    #[tokio::test]
    async fn recent_super_nintendo_play_requires_a_current_unique_listing_and_present_copy() {
        assert_recent_raw_play(SNES_SYSTEM_ID, "Cart.SMC").await;
    }

    #[tokio::test]
    async fn recent_game_boy_advance_play_requires_a_current_unique_listing_and_present_copy() {
        assert_recent_raw_play(GAME_BOY_ADVANCE_SYSTEM_ID, "Cart.GBA").await;
    }

    async fn assert_recent_raw_play(system_id: u32, file_name: &str) {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("games");
        let raw_file = root.join(file_name);
        fs::create_dir(&root).unwrap();
        fs::write(root.join("first.nes"), b"synthetic NES cartridge").unwrap();
        fs::write(&raw_file, b"synthetic raw cartridge").unwrap();
        let library = Library::open(&directory.path().join("library.sqlite3"))
            .await
            .unwrap();
        library.scan(&root).await.unwrap();
        let entries = library.snapshot().await.unwrap().entries;
        let nes = entries
            .iter()
            .find(|entry| entry.file_name == "first.nes")
            .unwrap();
        let raw = entries
            .iter()
            .find(|entry| entry.file_name == file_name)
            .unwrap();
        let hash = "a".repeat(32);
        let time = "2026-01-01T00:00:00Z".parse().unwrap();
        for (copy, system, page) in [(nes, 7, 90), (raw, system_id, 91)] {
            let order = library.reserve_retroarch_play_order().await.unwrap();
            library
                .record_last_retroarch_play(
                    &play_scope(&copy.id, &copy.sha256, page),
                    system,
                    &hash,
                    time,
                    order,
                    None,
                )
                .await
                .unwrap();
        }
        let capture_path = directory.path().join("listing.json");
        let write_capture = |page, day, listed_hash: &str| {
            fs::write(
                &capture_path,
                serde_json::to_vec(&serde_json::json!({
                    "formatVersion": 2, "systemId": system_id, "pageGameId": page,
                    "sourceUrl": format!("https://retroachievements.org/game/{page}/hashes"),
                    "capturedAt": format!("2026-01-{day:02}T00:00:00Z"),
                    "title": "Synthetic cartridge",
                    "listedHashCount": 1, "hashes": [{"md5": listed_hash, "labels": []}]
                }))
                .unwrap(),
            )
            .unwrap();
        };
        let read = || async {
            library
                .recent_retroarch_target(
                    None,
                    system_id == GAME_BOY_COLOR_SYSTEM_ID,
                    system_id == SNES_SYSTEM_ID,
                    system_id == GAME_BOY_ADVANCE_SYSTEM_ID,
                )
                .await
                .unwrap()
                .unwrap()
        };
        assert_eq!(read().await.copy_id, nes.id);
        for day in [1, 2] {
            write_capture(91, day, &hash);
            let capture = library.import_ra_capture(&capture_path).await.unwrap();
            let recent = read().await;
            assert_eq!(recent.copy_id, raw.id);
            assert_eq!(recent.source_sha256, raw.sha256);
            assert_eq!(recent.page_game_id, 91);
            assert_eq!(
                recent.system,
                match system_id {
                    SNES_SYSTEM_ID => RetroArchPlayTargetSystem::SuperNintendo,
                    GAME_BOY_ADVANCE_SYSTEM_ID => RetroArchPlayTargetSystem::GameBoyAdvance,
                    GAME_BOY_COLOR_SYSTEM_ID => RetroArchPlayTargetSystem::GameBoy,
                    _ => unreachable!("Unexpected raw cartridge system"),
                }
            );
            assert_eq!(recent.listing_capture_sha256, Some(capture.capture_sha256));
        }
        assert_eq!(
            library
                .recent_retroarch_play(None)
                .await
                .unwrap()
                .unwrap()
                .copy_id,
            nes.id
        );

        if system_id != GAME_BOY_COLOR_SYSTEM_ID {
            let game_target = library
                .recent_retroarch_target(None, true, false, false)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(game_target.copy_id, nes.id);
        }

        write_capture(92, 2, &hash);
        library.import_ra_capture(&capture_path).await.unwrap();
        assert_eq!(read().await.copy_id, nes.id);
        write_capture(92, 3, &"b".repeat(32));
        library.import_ra_capture(&capture_path).await.unwrap();
        assert_eq!(read().await.copy_id, raw.id);

        fs::remove_file(&raw_file).unwrap();
        library.scan(&root).await.unwrap();
        assert_eq!(read().await.copy_id, nes.id);
    }

    #[tokio::test]
    async fn occupied_replacement_and_undo_keep_records_without_rewinding_launch_order() {
        use crate::{
            LibraryLocation, WorkspaceRestoreTarget, preview_workspace_replacement,
            preview_workspace_replacement_undo, replace_workspace, undo_workspace_replacement,
        };

        let temporary = tempfile::tempdir().unwrap();
        let workspace = temporary.path().join("workspace");
        let root = temporary.path().join("games");
        let location = LibraryLocation::Explicit(workspace.join("library.sqlite3"));
        let incoming = temporary.path().join("incoming.sqlite3");
        let previous = temporary.path().join("previous.sqlite3");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("game.nes"), b"synthetic cartridge").unwrap();
        let library = location.open().await.unwrap();
        library.scan(&root).await.unwrap();
        let copy = library.snapshot().await.unwrap().entries.remove(0);
        let hash = "a".repeat(32);
        let time = "2026-01-01T00:00:00Z".parse().unwrap();

        let first_order = library.reserve_retroarch_play_order().await.unwrap();
        library
            .record_last_retroarch_play(
                &play_scope(&copy.id, &copy.sha256, 91),
                7,
                &hash,
                time,
                first_order,
                None,
            )
            .await
            .unwrap();
        location.backup_workspace(&incoming).await.unwrap();

        let second_order = library.reserve_retroarch_play_order().await.unwrap();
        library
            .record_last_retroarch_play(
                &play_scope(&copy.id, &copy.sha256, 92),
                7,
                &hash,
                time,
                second_order,
                None,
            )
            .await
            .unwrap();
        location.backup_workspace(&previous).await.unwrap();
        let open_before_replacement = library.reserve_retroarch_play_order().await.unwrap();
        let preparing_before_replacement = library.reserve_retroarch_play_order().await.unwrap();

        let target = WorkspaceRestoreTarget::Directory(&workspace);
        let review = preview_workspace_replacement(&incoming, &previous, target)
            .await
            .unwrap();
        replace_workspace(&incoming, &previous, target, &review.fingerprint)
            .await
            .unwrap();
        // This session was still open when the earlier archive was installed.
        library
            .record_last_retroarch_play(
                &play_scope(&copy.id, &copy.sha256, 93),
                7,
                &hash,
                time,
                open_before_replacement,
                None,
            )
            .await
            .unwrap();
        let installed = library
            .last_retroarch_play(&copy.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(installed.page_game_id, 91);
        // The incoming backup has the same copy ID and digest. An older
        // preparation still cannot acquire an order for a new play record.
        assert!(
            library
                .reserve_retroarch_play_order_if_current(Some(preparing_before_replacement))
                .await
                .unwrap()
                .is_none()
        );

        let new_preparation = library.reserve_retroarch_play_order().await.unwrap();
        assert!(new_preparation > preparing_before_replacement);
        let next_order = library
            .reserve_retroarch_play_order_if_current(Some(new_preparation))
            .await
            .unwrap()
            .unwrap();
        assert!(next_order > new_preparation);
        let review = preview_workspace_replacement_undo(&previous, &incoming, target)
            .await
            .unwrap();
        undo_workspace_replacement(&previous, &incoming, target, &review.fingerprint)
            .await
            .unwrap();
        library
            .record_last_retroarch_play(
                &play_scope(&copy.id, &copy.sha256, 94),
                7,
                &hash,
                time,
                next_order,
                None,
            )
            .await
            .unwrap();
        let restored = library
            .last_retroarch_play(&copy.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(restored.page_game_id, 92);
        assert!(library.reserve_retroarch_play_order().await.unwrap() > next_order);
    }
}

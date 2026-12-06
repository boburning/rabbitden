use super::ra_identity::{
    CartridgeSystem, GAME_BOY_ADVANCE_SYSTEM_ID, GAME_BOY_COLOR_SYSTEM_ID, SNES_SYSTEM_ID,
};
use crate::{
    Error, Library, Result, RetroArchPlayTarget, RetroArchPlayTargetSystem, RetroArchSystem,
};
use rabbitden_rcheevos::{VALIDATOR_REVISION, VERSION};
use sqlx::SqliteConnection;

impl Library {
    /// Prefer the last checked copy played for this Game. Otherwise find up
    /// to two checked copies so the player can choose when there is more than one.
    pub async fn game_retroarch_play_targets(
        &self,
        game_id: u32,
        systems: &[RetroArchSystem],
        game_boy_color: bool,
        super_nintendo: bool,
        game_boy_advance: bool,
    ) -> Result<Vec<RetroArchPlayTarget>> {
        if game_id == 0 {
            return Err(Error::InvalidLibraryPage(
                "Choose a positive RetroAchievements game ID",
            ));
        }
        let mut read = self.pool.begin().await?;
        let mut targets = Vec::new();
        for &system in systems {
            let cartridge = CartridgeSystem::for_system(system.system_id()).ok_or(
                Error::InvalidLibraryPage("Choose a RetroArch cartridge system"),
            )?;
            checked_raw_targets(
                &mut read,
                game_id,
                system.system_id(),
                cartridge,
                system.into(),
                &mut targets,
            )
            .await?;
        }
        if game_boy_color {
            checked_raw_targets(
                &mut read,
                game_id,
                GAME_BOY_COLOR_SYSTEM_ID,
                CartridgeSystem::GameBoyColor,
                RetroArchPlayTargetSystem::GameBoy,
                &mut targets,
            )
            .await?;
        }
        if super_nintendo {
            checked_raw_targets(
                &mut read,
                game_id,
                SNES_SYSTEM_ID,
                CartridgeSystem::Snes,
                RetroArchPlayTargetSystem::SuperNintendo,
                &mut targets,
            )
            .await?;
        }
        if game_boy_advance {
            checked_raw_targets(
                &mut read,
                game_id,
                GAME_BOY_ADVANCE_SYSTEM_ID,
                CartridgeSystem::GameBoyAdvance,
                RetroArchPlayTargetSystem::GameBoyAdvance,
                &mut targets,
            )
            .await?;
        }
        read.commit().await?;
        targets.sort_by_key(|(order, _)| std::cmp::Reverse(*order));
        let limit = if targets.first().is_some_and(|(order, _)| order.is_some()) {
            1
        } else {
            2
        };
        Ok(targets
            .into_iter()
            .take(limit)
            .map(|(_, target)| target)
            .collect())
    }
}

async fn checked_raw_targets(
    read: &mut SqliteConnection,
    game_id: u32,
    system_id: u32,
    cartridge: CartridgeSystem,
    system: RetroArchPlayTargetSystem,
    targets: &mut Vec<(Option<i64>, RetroArchPlayTarget)>,
) -> Result<()> {
    let listing_required = matches!(
        cartridge,
        CartridgeSystem::GameBoyColor | CartridgeSystem::Snes | CartridgeSystem::GameBoyAdvance
    );
    let system_id = i64::from(system_id);
    let game_id = i64::from(game_id);
    let extension = cartridge.extension();
    let alternate_extension = matches!(cartridge, CartridgeSystem::Snes).then_some("smc");
    let reader_version = cartridge.reader_version();
    // Start with the owner's indexed hashes, then seek saved local observations.
    // The uniqueness predicates use the same scoped owner and listing indexes as identification.
    let rows = sqlx::query!(
        r#"SELECT e.id AS copy_id, e.file_name, o.file_sha256, o.ra_hash, l.page_game_id,
                  c.capture_sha256, p.launch_order AS "launch_order?"
         FROM ra_game_index_hashes AS h
         CROSS JOIN ra_copy_hash_observations AS o
           ON o.system_id = h.system_id AND o.ra_hash = h.ra_hash
         CROSS JOIN library_entries AS e ON e.id = o.copy_id AND e.sha256 = o.file_sha256
         CROSS JOIN library_roots AS r ON r.id = e.root_id
         CROSS JOIN ra_catalog_hashes AS l ON l.system_id = h.system_id AND l.ra_hash = h.ra_hash
         CROSS JOIN ra_catalog_captures AS c
           ON c.system_id = l.system_id AND c.page_game_id = l.page_game_id
         LEFT JOIN last_retroarch_play AS p
           ON p.copy_id = e.id AND p.source_sha256 = o.file_sha256 AND p.system_id = h.system_id
           AND p.page_game_id = l.page_game_id AND p.ra_hash = h.ra_hash AND p.owner_game_id = h.game_id
         WHERE h.system_id = ? AND h.game_id = ? AND o.raw_input = 1
           AND o.engine_version = ? AND o.reader_version = ? AND o.validator_version = ?
           AND e.extension IN (?, ?) AND e.availability = 'present' AND r.storage_kind = 'desktop_directory'
           AND NOT EXISTS (
               SELECT 1 FROM ra_game_index_hashes AS other
               WHERE other.system_id = h.system_id AND other.ra_hash = h.ra_hash
                 AND other.game_id <> h.game_id
           )
           AND NOT EXISTS (
               SELECT 1 FROM ra_catalog_hashes AS other
               WHERE other.system_id = l.system_id AND other.ra_hash = l.ra_hash
                 AND other.page_game_id <> l.page_game_id
           )
         ORDER BY p.launch_order DESC
         LIMIT 2"#,
        system_id,
        game_id,
        VERSION,
        reader_version,
        VALIDATOR_REVISION,
        extension,
        alternate_extension,
    )
    .fetch_all(read)
    .await?;
    for row in rows {
        targets.push((
            row.launch_order,
            RetroArchPlayTarget {
                copy_id: row.copy_id,
                file_name: row.file_name,
                source_sha256: row.file_sha256,
                system,
                listing_capture_sha256: listing_required.then_some(row.capture_sha256),
                recent_owner_game_id: None,
                page_game_id: u32::try_from(row.page_game_id)
                    .ok()
                    .filter(|id| *id > 0)
                    .ok_or_else(|| {
                        Error::InvalidStoredValue("Invalid RetroArch listing ID".into())
                    })?,
                ra_hash: row.ra_hash,
            },
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "fixture failures must fail the test")]

    use super::*;
    use serde_json::json;
    use std::fs;

    #[tokio::test]
    async fn checked_game_boy_advance_targets_keep_listing_and_copy_identity() {
        let mut cartridge = vec![0; 256];
        cartridge[0xb2] = 0x96;
        checked_targets_keep_listing_and_copy_identity(
            &cartridge,
            ["original.gba", "separate.gba"],
            GAME_BOY_ADVANCE_SYSTEM_ID,
            RetroArchPlayTargetSystem::GameBoyAdvance,
        )
        .await;
    }

    #[tokio::test]
    async fn checked_super_nintendo_targets_keep_listing_and_copy_identity() {
        let mut cartridge = vec![0; 0x8000];
        cartridge[0x7fd5] = 0x20; // LoROM map mode.
        cartridge[0x7ffd] = 0x80; // Reset vector points into ROM.
        checked_targets_keep_listing_and_copy_identity(
            &cartridge,
            ["original.sfc", "separate.smc"],
            SNES_SYSTEM_ID,
            RetroArchPlayTargetSystem::SuperNintendo,
        )
        .await;
    }

    async fn checked_targets_keep_listing_and_copy_identity(
        cartridge: &[u8],
        [original_name, separate_name]: [&str; 2],
        system_id: u32,
        system: RetroArchPlayTargetSystem,
    ) {
        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        fs::create_dir(&games).unwrap();
        fs::write(games.join(original_name), cartridge).unwrap();
        fs::write(games.join(separate_name), cartridge).unwrap();
        fs::write(games.join("unrelated.nes"), b"fixture").unwrap();
        let library = Library::open(temp.path().join("library.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let entries = library.snapshot().await.unwrap().entries;
        let original = entries
            .iter()
            .find(|entry| entry.file_name == original_name)
            .unwrap();
        let separate = entries
            .iter()
            .find(|entry| entry.file_name == separate_name)
            .unwrap();
        let observation = library
            .identify_ra_copy(&original.id, system_id)
            .await
            .unwrap()
            .identity
            .unwrap()
            .observation
            .unwrap();
        let listing = temp.path().join("listing.json");
        fs::write(
            &listing,
            json!({
                "formatVersion": 1, "systemId": system_id, "pageGameId": 90, "listedHashCount": 1,
                "capturedAt": "2026-01-01T00:00:00Z", "title": "Synthetic public listing",
                "sourceUrl": "https://retroachievements.org/game/90/hashes",
                "hashes": [{"md5": observation.ra_hash, "labels": []}]
            })
            .to_string(),
        )
        .unwrap();
        let listing_capture = library
            .import_ra_capture(listing)
            .await
            .unwrap()
            .capture_sha256;
        let index = temp.path().join("index.json");
        let mut capture = json!({
            "formatVersion": 1, "systemId": system_id, "offset": 0, "requestedCount": 1,
            "receivedCount": 1, "statusCode": 200, "capturedAt": "2026-01-01T00:00:00Z",
            "sourceUrl": format!("https://retroachievements.org/API/API_GetGameList.php?i={system_id}&h=1&o=0&c=1"),
            "response": [{
                "ID": 101, "ConsoleID": system_id, "Title": "Synthetic owner",
                "NumAchievements": 0, "DateModified": null, "ImageIcon": null,
                "Hashes": [observation.ra_hash]
            }]
        });
        fs::write(&index, capture.to_string()).unwrap();
        library.import_ra_game_index(&index).await.unwrap();

        let snes = system == RetroArchPlayTargetSystem::SuperNintendo;
        let gba = system == RetroArchPlayTargetSystem::GameBoyAdvance;
        let targets = || library.game_retroarch_play_targets(101, &[], false, snes, gba);
        let ready = targets().await.unwrap();
        assert_eq!(ready.len(), 1);
        assert_eq!(ready[0].copy_id, original.id);
        assert_eq!(ready[0].source_sha256, original.sha256);
        assert_eq!(ready[0].system, system);
        assert_eq!(ready[0].page_game_id, 90);
        assert_eq!(
            ready[0].listing_capture_sha256.as_deref(),
            Some(listing_capture.as_str())
        );
        assert!(
            library
                .game_retroarch_play_targets(90, &[], false, snes, gba)
                .await
                .unwrap()
                .is_empty()
        );

        library
            .identify_ra_copy(&separate.id, system_id)
            .await
            .unwrap();
        let two = targets().await.unwrap();
        let mut ids: Vec<_> = two.into_iter().map(|target| target.copy_id).collect();
        ids.sort();
        let mut expected = [original.id.as_str(), separate.id.as_str()];
        expected.sort();
        assert_eq!(ids, expected);

        let unrelated = entries
            .iter()
            .find(|entry| entry.file_name == "unrelated.nes")
            .unwrap();
        let started_at = "2026-01-02T00:00:00Z".parse().unwrap();
        for (entry, system_id, page_game_id, hash, owner) in [
            (
                original,
                system_id,
                90,
                observation.ra_hash.as_str(),
                Some(101),
            ),
            (
                unrelated,
                RetroArchSystem::NesFamicom.system_id(),
                92,
                "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                None,
            ),
        ] {
            let scope = crate::RetroArchPlayScope {
                copy_id: entry.id.clone(),
                source_sha256: entry.sha256.clone(),
                page_game_id,
            };
            let order = library.reserve_retroarch_play_order().await.unwrap();
            library
                .record_last_retroarch_play(&scope, system_id, hash, started_at, order, owner)
                .await
                .unwrap();
            let recorded = library
                .recent_retroarch_target(None, false, snes, gba)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(recorded.copy_id, entry.id);
            assert_eq!(recorded.recent_owner_game_id, owner);
        }
        let workspace_recent = library
            .recent_retroarch_target(None, false, snes, gba)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(workspace_recent.copy_id, unrelated.id);
        let game_recent = targets().await.unwrap();
        assert_eq!(game_recent.len(), 1);
        assert_eq!(game_recent[0].copy_id, original.id);

        let mut new_owner = capture["response"][0].clone();
        new_owner["ID"] = json!(102);
        capture["capturedAt"] = json!("2026-01-03T00:00:00Z");
        capture["requestedCount"] = json!(2);
        capture["receivedCount"] = json!(2);
        capture["sourceUrl"] = json!(format!(
            "https://retroachievements.org/API/API_GetGameList.php?i={system_id}&h=1&o=0&c=2"
        ));
        capture["response"][0]["Hashes"] = json!([]);
        capture["response"].as_array_mut().unwrap().push(new_owner);
        fs::write(&index, capture.to_string()).unwrap();
        library.import_ra_game_index(index).await.unwrap();
        assert!(targets().await.unwrap().is_empty());
        let reassigned = library
            .game_retroarch_play_targets(102, &[], false, snes, gba)
            .await
            .unwrap();
        assert_eq!(reassigned.len(), 2);
    }
}

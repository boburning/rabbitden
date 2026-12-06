use super::ra_identity::{CartridgeSystem, GAME_BOY_COLOR_SYSTEM_ID};
use crate::{Error, Library, Result, RetroArchPlayTarget, RetroArchSystem};
use rabbitden_rcheevos::{VALIDATOR_REVISION, VERSION};
use sqlx::SqliteConnection;

impl Library {
    /// Find up to two checked raw copies for Game. Two results require a
    /// deliberate choice. The launcher still verifies the bytes before use.
    pub async fn game_retroarch_play_targets(
        &self,
        game_id: u32,
        systems: &[RetroArchSystem],
        game_boy_color: bool,
    ) -> Result<Vec<RetroArchPlayTarget>> {
        if game_id == 0 {
            return Err(Error::InvalidLibraryPage(
                "Choose a positive RetroAchievements game ID",
            ));
        }
        let mut read = self.pool.begin().await?;
        let mut targets = Vec::with_capacity(2);
        for &system in systems {
            let cartridge = CartridgeSystem::for_system(system.system_id()).ok_or(
                Error::InvalidLibraryPage("Choose a RetroArch cartridge system"),
            )?;
            checked_raw_targets(&mut read, game_id, system, cartridge, &mut targets).await?;
            if targets.len() == 2 {
                break;
            }
        }
        if game_boy_color && targets.len() < 2 {
            checked_raw_targets(
                &mut read,
                game_id,
                RetroArchSystem::GameBoy,
                CartridgeSystem::GameBoyColor,
                &mut targets,
            )
            .await?;
        }
        read.commit().await?;
        Ok(targets)
    }
}

async fn checked_raw_targets(
    read: &mut SqliteConnection,
    game_id: u32,
    system: RetroArchSystem,
    cartridge: CartridgeSystem,
    targets: &mut Vec<RetroArchPlayTarget>,
) -> Result<()> {
    let game_boy_color = matches!(cartridge, CartridgeSystem::GameBoyColor);
    let system_id = i64::from(if game_boy_color {
        GAME_BOY_COLOR_SYSTEM_ID
    } else {
        system.system_id()
    });
    let game_id = i64::from(game_id);
    let extension = cartridge.extension();
    let reader_version = cartridge.reader_version();
    let limit = 2 - targets.len() as i64;
    // Start with the owner's indexed hashes, then seek saved local observations.
    // The uniqueness predicates use the same scoped owner and listing indexes as identification.
    let rows = sqlx::query!(
        "SELECT e.id AS copy_id, e.file_name, o.file_sha256, o.ra_hash, l.page_game_id, c.capture_sha256
         FROM ra_game_index_hashes AS h
         CROSS JOIN ra_copy_hash_observations AS o
           ON o.system_id = h.system_id AND o.ra_hash = h.ra_hash
         CROSS JOIN library_entries AS e ON e.id = o.copy_id AND e.sha256 = o.file_sha256
         CROSS JOIN library_roots AS r ON r.id = e.root_id
         CROSS JOIN ra_catalog_hashes AS l ON l.system_id = h.system_id AND l.ra_hash = h.ra_hash
         CROSS JOIN ra_catalog_captures AS c
           ON c.system_id = l.system_id AND c.page_game_id = l.page_game_id
         WHERE h.system_id = ? AND h.game_id = ? AND o.raw_input = 1
           AND o.engine_version = ? AND o.reader_version = ? AND o.validator_version = ?
           AND e.extension = ? AND e.availability = 'present' AND r.storage_kind = 'desktop_directory'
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
         LIMIT ?",
        system_id,
        game_id,
        VERSION,
        reader_version,
        VALIDATOR_REVISION,
        extension,
        limit,
    )
    .fetch_all(read)
    .await?;
    for row in rows {
        targets.push(RetroArchPlayTarget {
            copy_id: row.copy_id,
            file_name: row.file_name,
            source_sha256: row.file_sha256,
            system: system.into(),
            game_boy_color_listing_sha256: game_boy_color.then_some(row.capture_sha256),
            super_nintendo_listing_sha256: None,
            page_game_id: u32::try_from(row.page_game_id)
                .ok()
                .filter(|id| *id > 0)
                .ok_or_else(|| Error::InvalidStoredValue("Invalid RetroArch listing ID".into()))?,
            ra_hash: row.ra_hash,
        });
    }
    Ok(())
}

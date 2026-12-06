use super::CartridgeProfile;
use crate::emulators::retroarch_session::CHECKPOINT_FORMAT;
use crate::{RetroArchSaveContext, RetroArchSystem};

pub(crate) fn known_checkpoint_context(
    context: &RetroArchSaveContext,
    page_game_id: u32,
    ra_hash: &str,
    system: RetroArchSystem,
) -> bool {
    context.system_id == system.system_id()
        && super::known_session_context(
            context,
            page_game_id,
            ra_hash,
            CartridgeProfile::Standard(system),
        )
        && context.format == CHECKPOINT_FORMAT
}

pub(crate) fn known_game_boy_color_checkpoint_context(
    context: &RetroArchSaveContext,
    page_game_id: u32,
    ra_hash: &str,
) -> bool {
    context.system_id == crate::store::GAME_BOY_COLOR_SYSTEM_ID
        && context.format == CHECKPOINT_FORMAT
        && super::known_session_context(
            context,
            page_game_id,
            ra_hash,
            CartridgeProfile::Standard(RetroArchSystem::GameBoy),
        )
}

pub(crate) fn known_game_boy_advance_checkpoint_context(
    context: &RetroArchSaveContext,
    page_game_id: u32,
    ra_hash: &str,
) -> bool {
    context.system_id == crate::store::GAME_BOY_ADVANCE_SYSTEM_ID
        && context.format == CHECKPOINT_FORMAT
        && super::known_session_context(
            context,
            page_game_id,
            ra_hash,
            CartridgeProfile::GameBoyAdvance,
        )
}

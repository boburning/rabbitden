use crate::emulators::retroarch_session::CHECKPOINT_FORMAT;
use crate::{RetroArchSaveContext, RetroArchSystem};

pub(crate) fn known_checkpoint_context(
    context: &RetroArchSaveContext,
    page_game_id: u32,
    ra_hash: &str,
    system: RetroArchSystem,
) -> bool {
    context.system_id == system.system_id()
        && super::known_session_context(context, page_game_id, ra_hash, system)
        && context.format == CHECKPOINT_FORMAT
}

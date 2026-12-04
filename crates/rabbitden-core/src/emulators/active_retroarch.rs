#[cfg(all(windows, target_arch = "x86_64"))]
use crate::Error;
use crate::Result;
use serde::Serialize;

#[cfg(all(windows, target_arch = "x86_64"))]
use {
    rabbitden_windows_process::{ProcessWindow, WindowActivation},
    std::sync::{Mutex, MutexGuard, PoisonError},
};

#[derive(Clone, PartialEq, Eq)]
pub struct RetroArchPlayScope {
    pub copy_id: String,
    pub source_sha256: String,
    pub page_game_id: u32,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RetroArchWindowReturn {
    Unavailable,
    Activated,
    Denied,
}

/// Owns the active launch for one running desktop app.
#[derive(Default)]
pub struct ActiveRetroArchPlay {
    #[cfg(all(windows, target_arch = "x86_64"))]
    state: Mutex<PlayState>,
}

impl ActiveRetroArchPlay {
    pub fn active_window(&self, scope: &RetroArchPlayScope) -> Result<Option<u32>> {
        #[cfg(all(windows, target_arch = "x86_64"))]
        if let Some((id, window)) = self.matching_window(scope, None) {
            return Ok(window
                .is_open()
                .map_err(Error::EmulatorWindowUnavailable)?
                .then_some(id));
        }
        let _ = scope;
        Ok(None)
    }

    pub fn return_to_window(
        &self,
        scope: &RetroArchPlayScope,
        id: u32,
    ) -> Result<RetroArchWindowReturn> {
        #[cfg(all(windows, target_arch = "x86_64"))]
        if let Some((_, window)) = self.matching_window(scope, Some(id)) {
            return Ok(
                match window
                    .activate()
                    .map_err(Error::EmulatorWindowUnavailable)?
                {
                    WindowActivation::Unavailable => RetroArchWindowReturn::Unavailable,
                    WindowActivation::Activated => RetroArchWindowReturn::Activated,
                    WindowActivation::Denied => RetroArchWindowReturn::Denied,
                },
            );
        }
        let _ = (scope, id);
        Ok(RetroArchWindowReturn::Unavailable)
    }
}

#[cfg(all(windows, target_arch = "x86_64"))]
#[derive(Default)]
struct PlayState {
    next_id: u32,
    session: Option<Session>,
}

#[cfg(all(windows, target_arch = "x86_64"))]
struct Session {
    id: u32,
    scope: RetroArchPlayScope,
    window: Option<ProcessWindow>,
}

#[cfg(all(windows, target_arch = "x86_64"))]
impl ActiveRetroArchPlay {
    pub(super) fn reserve(&self, scope: &RetroArchPlayScope) -> Option<PlayReservation<'_>> {
        let mut state = self.state();
        if state.session.is_some() {
            return None;
        }
        state.next_id = state.next_id.wrapping_add(1);
        state.session = Some(Session {
            id: state.next_id,
            scope: scope.clone(),
            window: None,
        });
        Some(PlayReservation(self))
    }

    pub(super) fn attach_window(&self, window: ProcessWindow) {
        if let Some(session) = &mut self.state().session {
            session.window = Some(window);
        }
    }

    fn matching_window(
        &self,
        scope: &RetroArchPlayScope,
        id: Option<u32>,
    ) -> Option<(u32, ProcessWindow)> {
        let state = self.state();
        let session = state.session.as_ref()?;
        if &session.scope != scope || id.is_some_and(|id| session.id != id) {
            return None;
        }
        Some((session.id, session.window.clone()?))
    }

    fn state(&self) -> MutexGuard<'_, PlayState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(all(windows, target_arch = "x86_64"))]
pub(super) struct PlayReservation<'a>(&'a ActiveRetroArchPlay);

#[cfg(all(windows, target_arch = "x86_64"))]
impl Drop for PlayReservation<'_> {
    fn drop(&mut self) {
        self.0.state().session = None;
    }
}

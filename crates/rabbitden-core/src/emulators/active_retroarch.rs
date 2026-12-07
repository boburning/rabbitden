use super::{RetroArchFiles, RetroArchSetupSystem};
#[cfg(all(windows, target_arch = "x86_64"))]
use crate::Error;
use crate::{Result, RetroArchSession};
use serde::{Deserialize, Serialize};

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
use {
    super::active_linux_play::{ActiveLinuxPlay, LinuxPlayReservation},
    std::future::Future,
};
#[cfg(all(windows, target_arch = "x86_64"))]
use {
    rabbitden_windows_process::{ProcessWindow, WindowActivation},
    std::sync::{Mutex, MutexGuard, PoisonError},
};

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RetroArchPlayScope {
    pub copy_id: String,
    pub source_sha256: String,
    pub page_game_id: u32,
}

/// The checked request for a managed launch whose process started.
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveRetroArchRequest {
    pub scope: RetroArchPlayScope,
    pub file_name: Option<String>,
    pub system: RetroArchSetupSystem,
    pub ra_hash: String,
    pub listing_capture_sha256: Option<String>,
    pub owner_game_id: Option<u32>,
    pub setup: RetroArchFiles,
    pub session: RetroArchSession,
    pub input_snapshot_id: Option<String>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RetroArchActivity {
    Idle,
    Preparing,
    Running {
        request: Box<ActiveRetroArchRequest>,
    },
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
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    linux_play: ActiveLinuxPlay,
}

impl ActiveRetroArchPlay {
    pub fn activity(&self) -> RetroArchActivity {
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        {
            self.linux_play.activity()
        }
        #[cfg(all(windows, target_arch = "x86_64"))]
        {
            match self.state().session.as_ref() {
                Some(session) => match session.request.clone() {
                    Some(request) => RetroArchActivity::Running {
                        request: Box::new(request),
                    },
                    None => RetroArchActivity::Preparing,
                },
                None => RetroArchActivity::Idle,
            }
        }
        #[cfg(not(all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
        RetroArchActivity::Idle
    }

    #[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
    pub(super) fn publish_request(&self, request: ActiveRetroArchRequest) {
        #[cfg(target_os = "linux")]
        self.linux_play.publish_request(request);
        #[cfg(windows)]
        if let Some(session) = &mut self.state().session {
            session.request = Some(request);
        }
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    pub(super) fn reserve(&self, _scope: &RetroArchPlayScope) -> Option<LinuxPlayReservation<'_>> {
        self.linux_play.reserve()
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    pub(super) fn cancelled(&self) -> impl Future<Output = ()> + Send + use<> {
        self.linux_play.cancelled()
    }

    /// Stop accepting launches and wait for the running session to release its private files.
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    pub fn shutdown(&self) -> Option<impl Future<Output = ()> + Send + use<>> {
        self.linux_play.shutdown()
    }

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
    request: Option<ActiveRetroArchRequest>,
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
            request: None,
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

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
mod tests {
    use super::{ActiveRetroArchPlay, RetroArchPlayScope};

    #[test]
    fn linux_launch_reservation_blocks_other_copies_until_released() {
        let active = ActiveRetroArchPlay::default();
        let first = RetroArchPlayScope {
            copy_id: "first".into(),
            source_sha256: "a".repeat(64),
            page_game_id: 1,
        };
        let second = RetroArchPlayScope {
            copy_id: "second".into(),
            ..first.clone()
        };

        let reservation = active.reserve(&first).expect("initial reservation");
        assert!(active.reserve(&second).is_none());
        drop(reservation);
        assert!(active.reserve(&second).is_some());
    }

    #[tokio::test]
    async fn linux_shutdown_cancels_and_waits_for_session_release() {
        let active = ActiveRetroArchPlay::default();
        let scope = RetroArchPlayScope {
            copy_id: "first".into(),
            source_sha256: "a".repeat(64),
            page_game_id: 1,
        };
        let reservation = active.reserve(&scope).expect("initial reservation");
        let cancelled = active.cancelled();
        let stopped = active.shutdown().expect("cleanup wait");
        tokio::pin!(stopped);

        tokio::select! {
            biased;
            () = &mut stopped => panic!("shutdown finished while the launch owned its files"),
            () = std::future::ready(()) => {},
        }
        cancelled.await;
        assert!(active.reserve(&scope).is_none());
        drop(reservation);
        stopped.await;
        assert!(active.shutdown().is_none());
        assert!(active.reserve(&scope).is_none());
    }
}

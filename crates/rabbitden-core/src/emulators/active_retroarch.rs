#[cfg(all(windows, target_arch = "x86_64"))]
use crate::Error;
use crate::Result;
use serde::Serialize;

#[cfg(all(windows, target_arch = "x86_64"))]
use {
    rabbitden_windows_process::{ProcessWindow, WindowActivation},
    std::sync::{Mutex, MutexGuard, PoisonError},
};
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
use {std::future::Future, tokio::sync::watch};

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
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    linux_state: watch::Sender<LinuxPlayState>,
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum LinuxPlayState {
    #[default]
    Idle,
    Running,
    Stopping,
    Stopped,
}

impl ActiveRetroArchPlay {
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    pub(super) fn reserve(&self, _scope: &RetroArchPlayScope) -> Option<PlayReservation<'_>> {
        self.linux_state
            .send_if_modified(|state| {
                if *state != LinuxPlayState::Idle {
                    return false;
                }
                *state = LinuxPlayState::Running;
                true
            })
            .then(|| PlayReservation(self))
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    pub(super) fn cancelled(&self) -> impl Future<Output = ()> + Send + use<> {
        let mut state = self.linux_state.subscribe();
        async move {
            let _ = state
                .wait_for(|state| *state == LinuxPlayState::Stopping)
                .await;
        }
    }

    /// Stop accepting launches and wait for the running session to release its private files.
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    pub fn shutdown(&self) -> Option<impl Future<Output = ()> + Send + use<>> {
        let mut updates = self.linux_state.subscribe();
        let mut wait = false;
        self.linux_state.send_if_modified(|state| match *state {
            LinuxPlayState::Idle => {
                *state = LinuxPlayState::Stopped;
                true
            }
            LinuxPlayState::Running => {
                *state = LinuxPlayState::Stopping;
                wait = true;
                true
            }
            LinuxPlayState::Stopping => {
                wait = true;
                false
            }
            LinuxPlayState::Stopped => false,
        });
        wait.then_some(async move {
            let _ = updates
                .wait_for(|state| *state == LinuxPlayState::Stopped)
                .await;
        })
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

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
pub(super) struct PlayReservation<'a>(&'a ActiveRetroArchPlay);

#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
impl Drop for PlayReservation<'_> {
    fn drop(&mut self) {
        #[cfg(windows)]
        {
            self.0.state().session = None;
        }
        #[cfg(target_os = "linux")]
        self.0.linux_state.send_modify(|state| {
            *state = if *state == LinuxPlayState::Stopping {
                LinuxPlayState::Stopped
            } else {
                LinuxPlayState::Idle
            };
        });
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

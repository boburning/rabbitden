use super::active_retroarch::{ActiveRetroArchRequest, RetroArchActivity};
use {std::future::Future, tokio::sync::watch};

/// Owns one launch and its cleanup during Linux desktop shutdown.
#[derive(Default)]
pub struct ActiveLinuxPlay {
    state: watch::Sender<LinuxPlayState>,
}

#[derive(Default)]
enum LinuxPlayState {
    #[default]
    Idle,
    Running(Option<Box<ActiveRetroArchRequest>>),
    Stopping,
    Stopped,
}

impl ActiveLinuxPlay {
    pub(super) fn activity(&self) -> RetroArchActivity {
        match &*self.state.borrow() {
            LinuxPlayState::Running(Some(request)) => RetroArchActivity::Running {
                request: request.clone(),
            },
            LinuxPlayState::Running(None) => RetroArchActivity::Preparing,
            _ => RetroArchActivity::Idle,
        }
    }

    pub(super) fn publish_request(&self, request: ActiveRetroArchRequest) {
        self.state.send_if_modified(|state| {
            let LinuxPlayState::Running(active) = state else {
                return false;
            };
            *active = Some(Box::new(request));
            true
        });
    }

    pub(super) fn reserve(&self) -> Option<LinuxPlayReservation<'_>> {
        self.state
            .send_if_modified(|state| {
                if !matches!(state, LinuxPlayState::Idle) {
                    return false;
                }
                *state = LinuxPlayState::Running(None);
                true
            })
            .then(|| LinuxPlayReservation(self))
    }

    pub(super) fn cancelled(&self) -> impl Future<Output = ()> + Send + use<> {
        let mut state = self.state.subscribe();
        async move {
            let _ = state
                .wait_for(|state| matches!(state, LinuxPlayState::Stopping))
                .await;
        }
    }

    /// Stop accepting launches and wait for the running session to release its private files.
    pub fn shutdown(&self) -> Option<impl Future<Output = ()> + Send + use<>> {
        let mut updates = self.state.subscribe();
        let mut wait = false;
        self.state.send_if_modified(|state| match *state {
            LinuxPlayState::Idle => {
                *state = LinuxPlayState::Stopped;
                true
            }
            LinuxPlayState::Running(_) => {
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
                .wait_for(|state| matches!(state, LinuxPlayState::Stopped))
                .await;
        })
    }
}

pub(super) struct LinuxPlayReservation<'a>(&'a ActiveLinuxPlay);

impl Drop for LinuxPlayReservation<'_> {
    fn drop(&mut self) {
        self.0.state.send_modify(|state| {
            *state = if matches!(state, LinuxPlayState::Stopping) {
                LinuxPlayState::Stopped
            } else {
                LinuxPlayState::Idle
            };
        });
    }
}

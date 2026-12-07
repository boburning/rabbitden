use super::trigger::read_trigger;
use crate::{Error, Result, store::private_notes::read_notes_file};
use rabbitden_rcheevos::{
    VERSION,
    trigger::{
        MAX_REPLAY_FRAME_BYTES, MAX_REPLAY_FRAMES, TriggerReplay, TriggerReplayError,
        replay_trigger,
    },
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{num::NonZeroU32, path::Path};

const ENGINE_REVISION: &str = "1433173220a7eaede6a9ed7a18e94117be1821e0";

#[derive(Deserialize, Serialize)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
pub enum StudioFixtureExpectation {
    NoTrigger,
    TriggerOnFrame { frame: NonZeroU32 },
}

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum StudioFixtureObservation {
    NoTrigger,
    Triggered {
        frame: usize,
    },
    MissingMemory {
        frame: usize,
        address: u32,
        width: u32,
    },
    SyntaxError {
        message: String,
    },
    EngineUnavailable,
    UnsupportedFunction,
}

#[derive(PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StudioFixtureStatus {
    Pass,
    Fail,
    NotRun,
    Unsupported,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioTriggerFixtureReplay {
    pub evidence_kind: &'static str,
    pub engine_version: &'static str,
    pub engine_revision: &'static str,
    pub trigger: String,
    pub trigger_sha256: String,
    pub fixture_sha256: String,
    pub memory_start: u32,
    pub frame_length: usize,
    pub frame_count: usize,
    pub expectation: StudioFixtureExpectation,
    pub observation: StudioFixtureObservation,
    pub status: StudioFixtureStatus,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Fixture {
    version: u32,
    memory_start: u32,
    frames_hex: Vec<String>,
    expectation: StudioFixtureExpectation,
}

/// Run one synthetic memory fixture without opening a workspace or attaching to an emulator.
pub async fn replay_studio_trigger_fixture(
    trigger_path: &Path,
    fixture_path: &Path,
) -> Result<StudioTriggerFixtureReplay> {
    let trigger_path = trigger_path.to_owned();
    let fixture_path = fixture_path.to_owned();
    tokio::task::spawn_blocking(move || {
        let trigger = read_trigger(&trigger_path)?;
        let source = read_notes_file(&fixture_path, "Choose a fixture of at most 64 KiB", invalid)?;
        let fixture: Fixture = serde_json::from_str(&source).map_err(|_| {
            invalid("Choose a fixture with the version, memory bytes and expectation")
        })?;
        let (frame_length, frames) = fixture.decode()?;
        let (status, observation) = evaluate(&trigger, &fixture, frame_length, &frames)?;
        let trigger_sha256 = hex::encode(Sha256::digest(trigger.as_bytes()));
        Ok(StudioTriggerFixtureReplay {
            evidence_kind: "synthetic_fixture",
            engine_version: VERSION,
            engine_revision: ENGINE_REVISION,
            trigger,
            trigger_sha256,
            fixture_sha256: hex::encode(Sha256::digest(source.as_bytes())),
            memory_start: fixture.memory_start,
            frame_count: fixture.frames_hex.len(),
            frame_length,
            expectation: fixture.expectation,
            observation,
            status,
        })
    })
    .await?
}

impl Fixture {
    fn decode(&self) -> Result<(usize, Vec<u8>)> {
        if self.version != 1 {
            return Err(invalid("Use version 1 of the trigger fixture"));
        }
        if self.frames_hex.is_empty() || self.frames_hex.len() > MAX_REPLAY_FRAMES {
            return Err(invalid("Use between 1 and 32 memory frames"));
        }
        let hex_length = self.frames_hex[0].len();
        if hex_length == 0
            || hex_length > 2 * MAX_REPLAY_FRAME_BYTES
            || !hex_length.is_multiple_of(2)
            || self
                .frames_hex
                .iter()
                .any(|frame| frame.len() != hex_length)
        {
            return Err(invalid("Use equally sized hex frames of 1 to 4096 bytes"));
        }
        let frame_length = hex_length / 2;
        if self
            .memory_start
            .checked_add((frame_length - 1) as u32)
            .is_none()
        {
            return Err(invalid(
                "The memory window extends beyond the address range",
            ));
        }
        if let StudioFixtureExpectation::TriggerOnFrame { frame } = self.expectation
            && frame.get() as usize > self.frames_hex.len()
        {
            return Err(invalid("The expected trigger frame is outside the fixture"));
        }
        let mut frames = vec![0; frame_length * self.frames_hex.len()];
        for (source, target) in self
            .frames_hex
            .iter()
            .zip(frames.chunks_exact_mut(frame_length))
        {
            hex::decode_to_slice(source, target)
                .map_err(|_| invalid("Use two hexadecimal digits per memory byte"))?;
        }
        Ok((frame_length, frames))
    }
}

fn evaluate(
    trigger: &str,
    fixture: &Fixture,
    frame_length: usize,
    frames: &[u8],
) -> Result<(StudioFixtureStatus, StudioFixtureObservation)> {
    use StudioFixtureObservation as Observation;
    use StudioFixtureStatus as Status;
    match replay_trigger(trigger, fixture.memory_start, frame_length, frames) {
        Ok(TriggerReplay::NoTrigger) => {
            let status = if matches!(fixture.expectation, StudioFixtureExpectation::NoTrigger) {
                Status::Pass
            } else {
                Status::Fail
            };
            Ok((status, Observation::NoTrigger))
        }
        Ok(TriggerReplay::Triggered { frame }) => {
            let status = if matches!(
                fixture.expectation,
                StudioFixtureExpectation::TriggerOnFrame { frame: expected }
                    if expected.get() as usize == frame
            ) {
                Status::Pass
            } else {
                Status::Fail
            };
            Ok((status, Observation::Triggered { frame }))
        }
        Ok(TriggerReplay::MissingMemory {
            frame,
            address,
            width,
        }) => Ok((
            Status::Unsupported,
            Observation::MissingMemory {
                frame,
                address,
                width,
            },
        )),
        Ok(TriggerReplay::UnsupportedFunction) => {
            Ok((Status::Unsupported, Observation::UnsupportedFunction))
        }
        Err(TriggerReplayError::SyntaxError(message)) => {
            Ok((Status::NotRun, Observation::SyntaxError { message }))
        }
        Err(TriggerReplayError::Unavailable) => {
            Ok((Status::NotRun, Observation::EngineUnavailable))
        }
        Err(TriggerReplayError::InvalidInput) => Err(invalid(
            "Use one nonempty ASCII line of serialized trigger text",
        )),
    }
}

fn invalid(message: &'static str) -> Error {
    Error::InvalidStudioProject(message)
}

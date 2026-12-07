//! Canonical diagnostics and fixture replay without a console memory map.

use std::ffi::{CStr, c_char, c_int};

pub const MAX_TRIGGER_BYTES: usize = 4 * 1024;
pub const MAX_REPLAY_FRAMES: usize = 32;
pub const MAX_REPLAY_FRAME_BYTES: usize = 4096;
const MESSAGE_CAPACITY: usize = 512;

#[allow(
    unsafe_code,
    reason = "Bounded calls to the pinned C trigger parser, validator and evaluator"
)]
unsafe extern "C" {
    fn rabbitden_validate_trigger(
        definition: *const c_char,
        message: *mut c_char,
        capacity: usize,
    ) -> c_int;
    fn rabbitden_replay_trigger(
        definition: *const c_char,
        message: *mut c_char,
        capacity: usize,
        frames: *const u8,
        frame_length: usize,
        frame_count: usize,
        start: u32,
        result: *mut FixtureResult,
    ) -> c_int;
}

#[repr(C)]
#[derive(Default)]
struct FixtureResult {
    trigger_frame: usize,
    missing_frame: usize,
    address: u32,
    width: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub enum TriggerCheck {
    Valid,
    SyntaxError(String),
    ValidationFinding(String),
}

#[derive(Debug, PartialEq, Eq)]
pub enum TriggerCheckError {
    InvalidInput,
    Unavailable,
}

/// Parse the complete expression, then run the upstream validator.
pub fn validate_trigger(definition: &str) -> Result<TriggerCheck, TriggerCheckError> {
    let input = trigger_input(definition)?;
    if definition.contains('@') {
        return Ok(TriggerCheck::ValidationFinding(
            "Legacy function operands are unsupported".to_owned(),
        ));
    }
    let mut message = [0u8; MESSAGE_CAPACITY];
    let status = {
        // The input is NUL-terminated and lives through the call. The C
        // adapter receives the length of the separate writable message buffer.
        #[allow(unsafe_code, reason = "Validated input and sized diagnostic buffer")]
        unsafe {
            rabbitden_validate_trigger(
                input.as_ptr().cast(),
                message.as_mut_ptr().cast(),
                message.len(),
            )
        }
    };
    if status == 0 {
        return Ok(TriggerCheck::Valid);
    }
    let message = diagnostic(&message).ok_or(TriggerCheckError::Unavailable)?;
    match status {
        1 => Ok(TriggerCheck::SyntaxError(message)),
        2 => Ok(TriggerCheck::ValidationFinding(message)),
        _ => Err(TriggerCheckError::Unavailable),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum TriggerReplay {
    NoTrigger,
    UnsupportedFunction,
    Triggered {
        frame: usize,
    },
    MissingMemory {
        frame: usize,
        address: u32,
        width: u32,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub enum TriggerReplayError {
    InvalidInput,
    SyntaxError(String),
    Unavailable,
}

/// Evaluate a fresh trigger over equally sized, contiguous fixture frames.
pub fn replay_trigger(
    definition: &str,
    start: u32,
    frame_length: usize,
    frames: &[u8],
) -> Result<TriggerReplay, TriggerReplayError> {
    if frame_length == 0
        || frame_length > MAX_REPLAY_FRAME_BYTES
        || frames.is_empty()
        || !frames.len().is_multiple_of(frame_length)
        || frames.len() / frame_length > MAX_REPLAY_FRAMES
        || start.checked_add((frame_length - 1) as u32).is_none()
    {
        return Err(TriggerReplayError::InvalidInput);
    }
    let input = trigger_input(definition).map_err(|_| TriggerReplayError::InvalidInput)?;
    if definition.contains('@') {
        return Ok(TriggerReplay::UnsupportedFunction);
    }
    let mut message = [0u8; MESSAGE_CAPACITY];
    let mut result = FixtureResult::default();
    let status = {
        // The validated flat buffer contains exactly frame_length * frame_count bytes.
        // All pointers remain live during the call and C returns no borrowed data.
        #[allow(
            unsafe_code,
            reason = "Checked fixture bounds and sized output buffers"
        )]
        unsafe {
            rabbitden_replay_trigger(
                input.as_ptr().cast(),
                message.as_mut_ptr().cast(),
                message.len(),
                frames.as_ptr(),
                frame_length,
                frames.len() / frame_length,
                start,
                &mut result,
            )
        }
    };
    match status {
        0 if result.trigger_frame == 0 => Ok(TriggerReplay::NoTrigger),
        0 => Ok(TriggerReplay::Triggered {
            frame: result.trigger_frame,
        }),
        1 => Err(diagnostic(&message)
            .map(TriggerReplayError::SyntaxError)
            .unwrap_or(TriggerReplayError::Unavailable)),
        4 => Ok(TriggerReplay::MissingMemory {
            frame: result.missing_frame,
            address: result.address,
            width: result.width,
        }),
        _ => Err(TriggerReplayError::Unavailable),
    }
}

// Both entry points reject the legacy @ marker before calling the parser.
// A function operand may supply uninitialized data to modified-reference
// comparison, and the evaluator substitutes zero for functions it cannot run.
fn trigger_input(definition: &str) -> Result<Vec<u8>, TriggerCheckError> {
    if definition.is_empty()
        || definition.len() > MAX_TRIGGER_BYTES
        || !definition.is_ascii()
        || definition.bytes().any(|byte| byte.is_ascii_control())
    {
        return Err(TriggerCheckError::InvalidInput);
    }
    // The pinned parser looks as far as two bytes beyond a final H/h prefix.
    // Pass the same C string with both bytes inside the owned buffer.
    let mut input = Vec::with_capacity(definition.len() + 2);
    input.extend_from_slice(definition.as_bytes());
    input.extend_from_slice(&[0, 0]);
    Ok(input)
}

fn diagnostic(message: &[u8]) -> Option<String> {
    CStr::from_bytes_until_nul(message)
        .ok()
        .and_then(|text| text.to_str().ok())
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

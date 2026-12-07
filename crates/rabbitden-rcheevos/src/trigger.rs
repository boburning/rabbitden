//! Canonical authoring diagnostics for one serialized trigger without a console memory map.

use std::ffi::{CStr, CString, c_char, c_int};

pub const MAX_TRIGGER_BYTES: usize = 4 * 1024;
const MESSAGE_CAPACITY: usize = 512;

#[allow(
    unsafe_code,
    reason = "One bounded call to the pinned C trigger parser and validator"
)]
unsafe extern "C" {
    fn rabbitden_validate_trigger(
        definition: *const c_char,
        message: *mut c_char,
        capacity: usize,
    ) -> c_int;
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
    if definition.is_empty()
        || definition.len() > MAX_TRIGGER_BYTES
        || !definition.is_ascii()
        || definition.bytes().any(|byte| byte.is_ascii_control())
    {
        return Err(TriggerCheckError::InvalidInput);
    }
    let input = CString::new(definition).map_err(|_| TriggerCheckError::InvalidInput)?;
    let mut message = [0u8; MESSAGE_CAPACITY];
    let status = {
        // The input is NUL-terminated and lives through the call. The C
        // adapter receives the length of the separate writable message buffer.
        #[allow(unsafe_code, reason = "Validated input and sized diagnostic buffer")]
        unsafe {
            rabbitden_validate_trigger(input.as_ptr(), message.as_mut_ptr().cast(), message.len())
        }
    };
    if status == 0 {
        return Ok(TriggerCheck::Valid);
    }
    let message = CStr::from_bytes_until_nul(&message)
        .ok()
        .and_then(|text| text.to_str().ok())
        .filter(|text| !text.is_empty())
        .ok_or(TriggerCheckError::Unavailable)?;
    match status {
        1 => Ok(TriggerCheck::SyntaxError(message.to_owned())),
        2 => Ok(TriggerCheck::ValidationFinding(message.to_owned())),
        _ => Err(TriggerCheckError::Unavailable),
    }
}

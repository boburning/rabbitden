use std::ffi::{CStr, CString};
use zeroize::Zeroizing;

pub const LOGIN_PASSWORD_MAX_BYTES: usize = 512;
const USERNAME_MAX_BYTES: usize = 20;
// Each input byte can occupy three bytes after form encoding.
const BODY_CAPACITY: usize = 32 + 3 * (USERNAME_MAX_BYTES + LOGIN_PASSWORD_MAX_BYTES);

#[allow(
    unsafe_code,
    reason = "Single call into the pinned login request encoder"
)]
mod ffi {
    use std::ffi::{CStr, c_char};

    unsafe extern "C" {
        fn rabbitden_encode_retroarch_login(
            username: *const c_char,
            password: *const c_char,
            body: *mut u8,
            capacity: usize,
        ) -> usize;
    }

    pub(super) fn encode(username: &CStr, password: &CStr, body: &mut [u8]) -> usize {
        // Both inputs are terminated, and body is a writable bounded output.
        unsafe {
            rabbitden_encode_retroarch_login(
                username.as_ptr(),
                password.as_ptr(),
                body.as_mut_ptr(),
                body.len(),
            )
        }
    }
}

/// Encode one password-based login2 request. The caller owns transport and response handling.
pub fn encode_retroarch_login(username: &str, password: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
    if !(2..=USERNAME_MAX_BYTES).contains(&username.len())
        || !username.bytes().all(|byte| byte.is_ascii_alphanumeric())
        || !(1..=LOGIN_PASSWORD_MAX_BYTES).contains(&password.len())
        || password.contains(&0)
    {
        return None;
    }
    let username = CString::new(username).ok()?;
    let mut terminated = Zeroizing::new(Vec::with_capacity(password.len() + 1));
    terminated.extend_from_slice(password);
    terminated.push(0);

    let mut body = Zeroizing::new(vec![0; BODY_CAPACITY]);
    let length = ffi::encode(
        &username,
        CStr::from_bytes_with_nul(&terminated).ok()?,
        &mut body,
    );
    if length == 0 || length > body.len() {
        return None;
    }
    body.truncate(length);
    Some(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_special_characters_and_rejects_nul() {
        let fixture = b"fake+/?& password";
        let request = encode_retroarch_login("SyntheticRunner", fixture).expect("encoded fixture");
        assert_eq!(
            request.as_slice(),
            b"r=login2&u=SyntheticRunner&p=fake%2b%2f%3f%26+password"
        );
        assert!(encode_retroarch_login("SyntheticRunner", b"fake\0password").is_none());
        let expanded = [b'&'; LOGIN_PASSWORD_MAX_BYTES];
        assert!(encode_retroarch_login("SyntheticRunner", &expanded).is_some());
        assert!(
            encode_retroarch_login("SyntheticRunner", &[b'a'; LOGIN_PASSWORD_MAX_BYTES + 1])
                .is_none()
        );
    }
}

//! The pinned rcheevos `login2` request and response.
//!
//! ADR 0007 permits one `login2` request per tracked-session setup. This module
//! only builds the request and reads the response; the caller owns transport.

use std::{
    ffi::{c_char, c_int},
    fmt,
};

use zeroize::Zeroizing;

/// Longest username or password accepted, in bytes.
pub const MAX_LOGIN_INPUT_BYTES: usize = 256;
const URL_CAPACITY: usize = 256;
// Percent-encoding can triple both inputs; the fixed parameters fit easily.
const POST_CAPACITY: usize = 3 * 2 * MAX_LOGIN_INPUT_BYTES + 64;
const CONTENT_TYPE_CAPACITY: usize = 128;
const USER_CAPACITY: usize = 256;
const TOKEN_CAPACITY: usize = 256;
const CODE_CAPACITY: usize = 128;
const MESSAGE_CAPACITY: usize = 1024;

const RC_OK: c_int = 0;
const RC_MISSING_VALUE: c_int = -16;
const RC_INVALID_JSON: c_int = -26;
const RC_INSUFFICIENT_BUFFER: c_int = -36;
const RC_NO_RESPONSE: c_int = -32;
const RC_ACCESS_DENIED: c_int = -33;
const RC_INVALID_CREDENTIALS: c_int = -34;
const RC_EXPIRED_TOKEN: c_int = -35;

#[allow(unsafe_code, reason = "Login entry points into the pinned C user API")]
unsafe extern "C" {
    fn rabbitden_login_request(
        username: *const c_char,
        password: *const c_char,
        url: *mut c_char,
        url_capacity: usize,
        post_data: *mut c_char,
        post_capacity: usize,
        content_type: *mut c_char,
        content_type_capacity: usize,
    ) -> c_int;
    fn rabbitden_login_response(
        body: *const c_char,
        body_length: usize,
        http_status: c_int,
        succeeded: *mut c_int,
        user: *mut c_char,
        user_capacity: usize,
        token: *mut c_char,
        token_capacity: usize,
        code: *mut c_char,
        code_capacity: usize,
        message: *mut c_char,
        message_capacity: usize,
    ) -> c_int;
}

/// A `login2` request built by rcheevos. The body contains the password.
pub struct LoginRequest {
    pub url: String,
    pub post_data: Zeroizing<Vec<u8>>,
    pub content_type: String,
}

impl fmt::Debug for LoginRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LoginRequest")
            .field("url", &self.url)
            .field("post_data", &"<redacted>")
            .field("content_type", &self.content_type)
            .finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginError {
    /// A username or password was empty, too long or contained a NUL byte.
    InvalidInput,
    /// The response was not valid UTF-8 where text was expected.
    MalformedResponse,
    /// rcheevos returned this result code.
    Engine(i32),
}

/// Why the server, or the absence of a usable response, refused the login.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginRejection {
    InvalidCredentials,
    ExpiredToken,
    AccessDenied,
    NoResponse,
    /// The response could not be read: invalid JSON, a missing field, or a
    /// value too long for RAbbitDen's buffers.
    UnusableResponse,
    /// The server reported failure with another rcheevos result code.
    Other(i32),
}

pub enum LoginResponse {
    /// `user` is the server's `User` field, which rcheevos treats as the
    /// display name.
    Accepted {
        user: String,
        token: Zeroizing<String>,
    },
    Rejected {
        reason: LoginRejection,
        code: Option<String>,
        message: Option<String>,
    },
}

impl fmt::Debug for LoginResponse {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Accepted { .. } => formatter.write_str("Accepted { <redacted> }"),
            Self::Rejected {
                reason,
                code,
                message,
            } => formatter
                .debug_struct("Rejected")
                .field("reason", reason)
                .field("code", code)
                .field("message", message)
                .finish(),
        }
    }
}

/// Build a password `login2` request for the official host.
pub fn login_request(username: &str, password: &[u8]) -> Result<LoginRequest, LoginError> {
    let username = c_text(username.as_bytes())?;
    let password = c_text(password)?;
    let mut url = Zeroizing::new(vec![0_u8; URL_CAPACITY]);
    let mut post_data = Zeroizing::new(vec![0_u8; POST_CAPACITY]);
    let mut content_type = Zeroizing::new(vec![0_u8; CONTENT_TYPE_CAPACITY]);
    // SAFETY: Both inputs are NUL-terminated and live for the call. Each output
    // pointer is valid for its stated capacity, and the shim writes at most
    // that many bytes, including the terminator.
    #[allow(unsafe_code, reason = "Bounded call into the pinned C user API")]
    let result = unsafe {
        rabbitden_login_request(
            username.as_ptr().cast(),
            password.as_ptr().cast(),
            url.as_mut_ptr().cast(),
            url.len(),
            post_data.as_mut_ptr().cast(),
            post_data.len(),
            content_type.as_mut_ptr().cast(),
            content_type.len(),
        )
    };
    if result != RC_OK {
        return Err(LoginError::Engine(result));
    }
    let post_length = text_length(&post_data);
    Ok(LoginRequest {
        url: plain_text(&url)?,
        post_data: Zeroizing::new(post_data[..post_length].to_vec()),
        content_type: plain_text(&content_type)?,
    })
}

/// Read a `login2` response. `http_status` is the HTTP status code.
pub fn login_response(body: &[u8], http_status: u16) -> Result<LoginResponse, LoginError> {
    let mut terminated = Zeroizing::new(Vec::with_capacity(body.len() + 1));
    terminated.extend_from_slice(body);
    terminated.push(0);
    let mut succeeded: c_int = 0;
    let mut user = Zeroizing::new(vec![0_u8; USER_CAPACITY]);
    let mut token = Zeroizing::new(vec![0_u8; TOKEN_CAPACITY]);
    let mut code = vec![0_u8; CODE_CAPACITY];
    let mut message = vec![0_u8; MESSAGE_CAPACITY];
    // SAFETY: `terminated` holds `body.len()` bytes plus a NUL and lives for
    // the call. Each output pointer is valid for its stated capacity, and the
    // shim writes at most that many bytes, including the terminator.
    #[allow(unsafe_code, reason = "Bounded call into the pinned C user API")]
    let result = unsafe {
        rabbitden_login_response(
            terminated.as_ptr().cast(),
            body.len(),
            c_int::from(http_status),
            &mut succeeded,
            user.as_mut_ptr().cast(),
            user.len(),
            token.as_mut_ptr().cast(),
            token.len(),
            code.as_mut_ptr().cast(),
            code.len(),
            message.as_mut_ptr().cast(),
            message.len(),
        )
    };
    if result == RC_OK && succeeded != 0 {
        let user = plain_text(&user)?;
        let token = Zeroizing::new(plain_text(&token)?);
        if user.is_empty() || token.is_empty() {
            return Err(LoginError::MalformedResponse);
        }
        return Ok(LoginResponse::Accepted { user, token });
    }
    let reason = match result {
        RC_INVALID_CREDENTIALS => LoginRejection::InvalidCredentials,
        RC_EXPIRED_TOKEN => LoginRejection::ExpiredToken,
        RC_ACCESS_DENIED => LoginRejection::AccessDenied,
        RC_NO_RESPONSE => LoginRejection::NoResponse,
        RC_MISSING_VALUE | RC_INVALID_JSON | RC_INSUFFICIENT_BUFFER => {
            LoginRejection::UnusableResponse
        }
        other => LoginRejection::Other(other),
    };
    Ok(LoginResponse::Rejected {
        reason,
        code: optional_text(&code)?,
        message: optional_text(&message)?,
    })
}

fn c_text(value: &[u8]) -> Result<Zeroizing<Vec<u8>>, LoginError> {
    if value.is_empty() || value.len() > MAX_LOGIN_INPUT_BYTES || value.contains(&0) {
        return Err(LoginError::InvalidInput);
    }
    let mut text = Zeroizing::new(Vec::with_capacity(value.len() + 1));
    text.extend_from_slice(value);
    text.push(0);
    Ok(text)
}

fn text_length(buffer: &[u8]) -> usize {
    buffer
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(buffer.len())
}

fn plain_text(buffer: &[u8]) -> Result<String, LoginError> {
    std::str::from_utf8(&buffer[..text_length(buffer)])
        .map(str::to_owned)
        .map_err(|_| LoginError::MalformedResponse)
}

fn optional_text(buffer: &[u8]) -> Result<Option<String>, LoginError> {
    let text = plain_text(buffer)?;
    Ok((!text.is_empty()).then_some(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_matches_the_rcheevos_login_form() {
        let request = login_request("Player One", b"p&ss word").unwrap();
        assert_eq!(request.url, "https://retroachievements.org/dorequest.php");
        assert_eq!(request.content_type, "application/x-www-form-urlencoded");
        assert_eq!(
            request.post_data.as_slice(),
            b"r=login2&u=Player+One&p=p%26ss+word"
        );
        assert!(!format!("{request:?}").contains("ss"));
    }

    #[test]
    fn request_rejects_unusable_input() {
        for (username, password) in [
            ("", b"secret".as_slice()),
            ("player", b"".as_slice()),
            ("player", b"nul\0inside".as_slice()),
        ] {
            assert_eq!(
                login_request(username, password).unwrap_err(),
                LoginError::InvalidInput
            );
        }
        let long = "x".repeat(MAX_LOGIN_INPUT_BYTES + 1);
        assert_eq!(
            login_request(&long, b"secret").unwrap_err(),
            LoginError::InvalidInput
        );
        let longest = "%".repeat(MAX_LOGIN_INPUT_BYTES);
        login_request(&longest, longest.as_bytes()).unwrap();
    }

    #[test]
    fn accepted_response_returns_the_server_user_and_token() {
        let body = br#"{"Success":true,"User":"PlayerOne","AvatarUrl":"https://media.retroachievements.org/UserPic/PlayerOne.png","AvatarUpdatedAt":0,"Token":"abcdEFGH12345678","Score":1,"SoftcoreScore":2,"Messages":0,"Permissions":1,"AccountType":"Registered"}"#;
        let LoginResponse::Accepted { user, token } = login_response(body, 200).unwrap() else {
            panic!("expected an accepted login");
        };
        assert_eq!(user, "PlayerOne");
        assert_eq!(token.as_str(), "abcdEFGH12345678");
        assert!(!format!("{:?}", login_response(body, 200).unwrap()).contains("abcd"));
    }

    #[test]
    fn rejected_responses_keep_the_server_code_and_message() {
        let body = br#"{"Success":false,"Status":401,"Code":"invalid_credentials","Error":"Invalid user/password combination. Please try again."}"#;
        let LoginResponse::Rejected {
            reason,
            code,
            message,
        } = login_response(body, 401).unwrap()
        else {
            panic!("expected a rejected login");
        };
        assert_eq!(reason, LoginRejection::InvalidCredentials);
        assert_eq!(code.as_deref(), Some("invalid_credentials"));
        assert_eq!(
            message.as_deref(),
            Some("Invalid user/password combination. Please try again.")
        );

        let LoginResponse::Rejected { reason, .. } = login_response(b"", 503).unwrap() else {
            panic!("expected a rejected login");
        };
        assert_eq!(reason, LoginRejection::NoResponse);
    }

    #[test]
    fn success_without_a_token_is_not_accepted() {
        let LoginResponse::Rejected { reason, .. } =
            login_response(br#"{"Success":true,"User":"PlayerOne"}"#, 200).unwrap()
        else {
            panic!("a response without a token cannot be accepted");
        };
        assert_eq!(reason, LoginRejection::UnusableResponse);

        let oversized = format!(
            r#"{{"Success":true,"User":"{}","Token":"t"}}"#,
            "u".repeat(300)
        );
        let LoginResponse::Rejected { reason, .. } =
            login_response(oversized.as_bytes(), 200).unwrap()
        else {
            panic!("an oversized user cannot be accepted");
        };
        assert_eq!(reason, LoginRejection::UnusableResponse);
    }
}

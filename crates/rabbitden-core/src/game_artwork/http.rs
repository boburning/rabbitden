use super::{GameIconState, MAX_ICON_BYTES, cache::Record};
use crate::{ra_web_api::RaPublicClient, store::MEDIA_ORIGIN};
use jiff::Timestamp;
use reqwest::{
    StatusCode,
    header::{self, HeaderMap, HeaderName},
};
use std::io::Cursor;

const MAX_SIDE: u32 = 256;
const NEGATIVE_TTL: i64 = 5 * 60;
const DEFAULT_RETRY: i64 = 60;

pub(super) enum Fetch {
    Image(Vec<u8>, Policy),
    Unchanged(Policy),
    Missing(Policy),
    RateLimited(i64),
    Failed(GameIconState),
}

pub(super) struct Policy {
    pub(crate) store: bool,
    pub(crate) max_age: Option<i64>,
    pub(crate) source_expires: Option<i64>,
    pub(crate) expires: i64,
    pub(crate) etag: Option<String>,
    pub(crate) last_modified: Option<String>,
}

impl Policy {
    fn read(headers: &HeaderMap, now: Timestamp, previous: Option<&Record>) -> Self {
        let mut store = true;
        let mut validate = false;
        let mut max_age = None;
        for value in headers.get_all(header::CACHE_CONTROL) {
            let Ok(value) = value.to_str() else {
                validate = true;
                continue;
            };
            for part in value.split(',') {
                let (name, value) = part.trim().split_once('=').unwrap_or((part.trim(), ""));
                if name.eq_ignore_ascii_case("no-store") {
                    store = false;
                } else if name.eq_ignore_ascii_case("no-cache") {
                    validate = true;
                } else if name.eq_ignore_ascii_case("max-age") {
                    let next = seconds(value.trim().trim_matches('"'));
                    if max_age.is_some() || next.is_none() {
                        validate = true;
                    }
                    max_age = next;
                }
            }
        }
        // This client sends fixed headers. A changing or unknown variant is not
        // interchangeable with the stored representation.
        store &= headers.get_all(header::VARY).iter().all(|value| {
            value.to_str().is_ok_and(|value| {
                value
                    .split(',')
                    .all(|name| name.trim().eq_ignore_ascii_case("accept"))
            })
        });
        let date = http_time(headers, header::DATE).unwrap_or(now);
        let reported_age = header_string(headers, header::AGE)
            .as_deref()
            .and_then(seconds)
            .unwrap_or(0);
        let apparent_age = now.as_second().saturating_sub(date.as_second()).max(0);
        let max_age = if validate {
            Some(0)
        } else if headers.contains_key(header::CACHE_CONTROL) {
            max_age
        } else {
            previous.and_then(|record| record.max_age)
        };
        let source_expires = if headers.contains_key(header::EXPIRES) {
            Some(http_time(headers, header::EXPIRES).map_or(0, |expiry| expiry.as_second()))
        } else {
            previous.and_then(|record| record.source_expires)
        };
        let server_expiry = source_expires.unwrap_or(now.as_second());
        let lifetime =
            max_age.unwrap_or_else(|| server_expiry.saturating_sub(date.as_second()).max(0));
        let expires = now.as_second().saturating_add(
            lifetime
                .saturating_sub(reported_age.max(apparent_age))
                .max(0),
        );
        Self {
            store,
            max_age,
            source_expires,
            expires: if max_age.is_some() {
                expires
            } else {
                expires.min(server_expiry)
            },
            etag: entity_tag(headers).or_else(|| previous.and_then(|record| record.etag.clone())),
            last_modified: last_modified(headers)
                .or_else(|| previous.and_then(|record| record.last_modified.clone())),
        }
    }
}

fn seconds(value: &str) -> Option<i64> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    // RFC 9111 permits libraries with limited integer width to saturate.
    Some(
        value
            .parse::<i64>()
            .unwrap_or(i64::MAX)
            .min(i64::from(i32::MAX)),
    )
}

fn header_string(headers: &HeaderMap, name: HeaderName) -> Option<String> {
    let value = headers.get(name)?.to_str().ok()?;
    (value.len() <= 512).then(|| value.to_owned())
}

fn http_time(headers: &HeaderMap, name: HeaderName) -> Option<Timestamp> {
    // HTTP dates use GMT. This is also a valid RFC 2822 zone.
    jiff::fmt::rfc2822::parse(&header_string(headers, name)?)
        .ok()
        .map(|value| value.timestamp())
}

fn entity_tag(headers: &HeaderMap) -> Option<String> {
    let value = header_string(headers, header::ETAG)?;
    let opaque = value.strip_prefix("W/").unwrap_or(&value);
    let inner = opaque.strip_prefix('"')?.strip_suffix('"')?;
    inner
        .bytes()
        .all(|byte| byte == 0x21 || (0x23..=0x7e).contains(&byte))
        .then_some(value)
}

fn last_modified(headers: &HeaderMap) -> Option<String> {
    http_time(headers, header::LAST_MODIFIED)?;
    header_string(headers, header::LAST_MODIFIED)
}

fn matches_not_modified(headers: &HeaderMap, previous: &Record) -> bool {
    if let Some(saved) = previous.etag.as_deref() {
        let Some(returned) = entity_tag(headers) else {
            return false;
        };
        // A strong validator must match the previously stored strong value.
        // A returned weak validator can match under weak comparison.
        return returned == saved
            || returned
                .strip_prefix("W/")
                .is_some_and(|tag| tag == saved.strip_prefix("W/").unwrap_or(saved));
    }
    if headers.contains_key(header::ETAG) {
        return false;
    }
    let Some(saved) = previous.last_modified.as_deref() else {
        return false;
    };
    last_modified(headers).as_deref() == Some(saved)
}

fn retry_at(headers: &HeaderMap, now: Timestamp) -> i64 {
    let current = now.as_second();
    let delay = header_string(headers, header::RETRY_AFTER)
        .as_deref()
        .and_then(seconds);
    delay
        .map(|seconds| current.saturating_add(seconds))
        .or_else(|| http_time(headers, header::RETRY_AFTER).map(|value| value.as_second()))
        .unwrap_or_else(|| current.saturating_add(DEFAULT_RETRY))
        .max(current.saturating_add(1))
}

pub(super) async fn fetch(client: &RaPublicClient, path: &str, previous: Option<&Record>) -> Fetch {
    let Ok(client) = client.client().await else {
        return Fetch::Failed(GameIconState::Unavailable);
    };
    request(client, &format!("{MEDIA_ORIGIN}{path}"), previous).await
}

async fn send(
    client: &reqwest::Client,
    url: &str,
    previous: Option<&Record>,
) -> Result<reqwest::Response, reqwest::Error> {
    let mut request = client.get(url).header(header::ACCEPT, "image/png");
    let etag = previous.and_then(|record| record.etag.as_deref());
    let modified_since = previous.and_then(|record| record.last_modified.as_deref());
    if let Some(value) = etag {
        request = request.header(header::IF_NONE_MATCH, value);
    }
    if let Some(value) = modified_since {
        request = request.header(header::IF_MODIFIED_SINCE, value);
    }
    request.send().await
}

pub(super) async fn request(
    client: &reqwest::Client,
    url: &str,
    mut previous: Option<&Record>,
) -> Fetch {
    let Ok(mut response) = send(client, url, previous).await else {
        return Fetch::Failed(GameIconState::Unavailable);
    };
    if response.status() == StatusCode::NOT_MODIFIED
        && previous.is_some_and(|record| {
            (record.etag.is_some() || record.last_modified.is_some())
                && !matches_not_modified(response.headers(), record)
        })
    {
        // Weak-to-strong validator transitions can make a 304 valid for the
        // request while offering no match for updating the stored bytes.
        drop(response);
        let Ok(full_response) = send(client, url, None).await else {
            return Fetch::Failed(GameIconState::Unavailable);
        };
        response = full_response;
        previous = None;
    }
    let now = Timestamp::now();
    match response.status() {
        StatusCode::NOT_MODIFIED => {
            return match previous.filter(|record| matches_not_modified(response.headers(), record))
            {
                Some(record) => {
                    Fetch::Unchanged(Policy::read(response.headers(), now, Some(record)))
                }
                None => Fetch::Failed(GameIconState::Unavailable),
            };
        }
        StatusCode::NOT_FOUND | StatusCode::GONE => {
            let mut policy = Policy::read(response.headers(), now, None);
            policy.expires = policy
                .expires
                .min(now.as_second().saturating_add(NEGATIVE_TTL));
            return Fetch::Missing(policy);
        }
        StatusCode::TOO_MANY_REQUESTS => {
            return Fetch::RateLimited(retry_at(response.headers(), now));
        }
        StatusCode::OK => {}
        _ => return Fetch::Failed(GameIconState::Unavailable),
    }
    if !response
        .headers()
        .get(header::CONTENT_TYPE)
        .is_some_and(|value| {
            value.to_str().is_ok_and(|value| {
                value
                    .split(';')
                    .next()
                    .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("image/png"))
            })
        })
        || response
            .content_length()
            .is_some_and(|length| length > MAX_ICON_BYTES as u64)
    {
        return Fetch::Failed(GameIconState::InvalidImage);
    }
    let policy = Policy::read(response.headers(), now, None);
    let mut bytes = Vec::new();
    loop {
        match response.chunk().await {
            Ok(Some(chunk)) if chunk.len() <= MAX_ICON_BYTES - bytes.len() => bytes.extend(chunk),
            Ok(Some(_)) => return Fetch::Failed(GameIconState::InvalidImage),
            Ok(None) => break,
            Err(_) => return Fetch::Failed(GameIconState::Unavailable),
        }
    }
    if !valid_icon(&bytes) {
        return Fetch::Failed(GameIconState::InvalidImage);
    }
    Fetch::Image(bytes, policy)
}

pub(super) fn valid_icon(bytes: &[u8]) -> bool {
    let decoder =
        png::Decoder::new_with_limits(Cursor::new(bytes), png::Limits { bytes: 1024 * 1024 });
    let Ok(mut reader) = decoder.read_info() else {
        return false;
    };
    let info = reader.info();
    if info.width > MAX_SIDE || info.height > MAX_SIDE || info.animation_control.is_some() {
        return false;
    }
    reader.output_buffer_size().is_some_and(|size| {
        reader.next_frame(&mut vec![0; size]).is_ok() && reader.finish().is_ok()
    })
}

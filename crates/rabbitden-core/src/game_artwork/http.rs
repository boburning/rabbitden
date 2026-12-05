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
    pub(crate) lifetime: i64,
    pub(crate) expires: i64,
    pub(crate) etag: Option<String>,
    pub(crate) last_modified: Option<String>,
}

impl Policy {
    fn read(headers: &HeaderMap, now: Timestamp, previous: Option<&Record>) -> Self {
        let mut store = true;
        let mut validate = false;
        let mut lifetime = None;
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
                    if lifetime.is_some() || next.is_none() {
                        validate = true;
                    }
                    lifetime = next;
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
        let lifetime = if validate {
            0
        } else {
            lifetime
                .or_else(|| {
                    http_time(headers, header::EXPIRES)
                        .map(|expiry| expiry.as_second().saturating_sub(date.as_second()).max(0))
                })
                .or_else(|| {
                    (!headers.contains_key(header::CACHE_CONTROL))
                        .then(|| previous.map(|record| record.lifetime))
                        .flatten()
                })
                .unwrap_or(0)
        };
        Self {
            store,
            lifetime,
            expires: now.as_second().saturating_add(
                lifetime
                    .saturating_sub(reported_age.max(apparent_age))
                    .max(0),
            ),
            etag: header_string(headers, header::ETAG)
                .or_else(|| previous.and_then(|record| record.etag.clone())),
            last_modified: header_string(headers, header::LAST_MODIFIED)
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

pub(super) async fn request(
    client: &reqwest::Client,
    url: &str,
    previous: Option<&Record>,
) -> Fetch {
    let mut request = client.get(url).header(header::ACCEPT, "image/png");
    let etag = previous.and_then(|record| record.etag.as_deref());
    let last_modified = previous.and_then(|record| record.last_modified.as_deref());
    if let Some(value) = etag {
        request = request.header(header::IF_NONE_MATCH, value);
    }
    if let Some(value) = last_modified {
        request = request.header(header::IF_MODIFIED_SINCE, value);
    }
    let Ok(mut response) = request.send().await else {
        return Fetch::Failed(GameIconState::Unavailable);
    };
    let now = Timestamp::now();
    match response.status() {
        StatusCode::NOT_MODIFIED if etag.is_some() || last_modified.is_some() => {
            return Fetch::Unchanged(Policy::read(response.headers(), now, previous));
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

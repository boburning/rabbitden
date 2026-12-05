use super::{GameIcon, GameIconMode, GameIconState, cache, http};
use crate::ra_web_api::{RaPublicClient, fixture_exchange};
use jiff::Timestamp;

const ICON: &str = "/Images/123456.png";

fn png() -> Vec<u8> {
    let mut output = Vec::new();
    let mut encoder = png::Encoder::new(&mut output, 1, 1);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&[10, 20, 30, 255]).unwrap();
    writer.finish().unwrap();
    output
}

#[tokio::test]
async fn accepts_only_valid_bounded_png_responses_and_honors_rate_limits() {
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let bytes = png();
    let headers = format!(
        "Content-Type: image/png\r\nContent-Length: {}\r\nCache-Control: max-age=600\r\nAge: 75\r\nETag: \"new\"\r\n",
        bytes.len()
    );
    let before = Timestamp::now().as_second();
    let fetched = fixture_exchange(
        ICON,
        None,
        "image/png",
        "200 OK",
        &headers,
        &bytes,
        |origin| {
            let client = &client;
            async move { http::request(client, &format!("{origin}{ICON}"), None).await }
        },
    )
    .await;
    let http::Fetch::Image(validated, policy) = fetched else {
        panic!("Expected an icon")
    };
    assert_eq!(validated, bytes);
    assert_eq!(policy.etag.as_deref(), Some("\"new\""));
    assert!((before + 525..=Timestamp::now().as_second() + 525).contains(&policy.expires));

    let invalid = &bytes[..bytes.len() - 10];
    let headers = format!(
        "Content-Type: image/png\r\nContent-Length: {}\r\n",
        invalid.len()
    );
    let fetched = fixture_exchange(
        ICON,
        None,
        "image/png",
        "200 OK",
        &headers,
        invalid,
        |origin| {
            let client = &client;
            async move { http::request(client, &format!("{origin}{ICON}"), None).await }
        },
    )
    .await;
    assert!(matches!(
        fetched,
        http::Fetch::Failed(GameIconState::InvalidImage)
    ));

    let fetched = fixture_exchange(
        ICON,
        None,
        "image/png",
        "429 Too Many Requests",
        "Retry-After: 57\r\nContent-Length: 0\r\n",
        b"",
        |origin| {
            let client = &client;
            async move { http::request(client, &format!("{origin}{ICON}"), None).await }
        },
    )
    .await;
    assert!(matches!(fetched, http::Fetch::RateLimited(retry) if retry >= before + 57));
}

#[tokio::test]
async fn reopens_private_cache_and_rejects_corrupt_entries_and_disallowed_storage() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join("cache");
    let client = RaPublicClient::default();
    let read = || {
        let mut result = GameIcon::new(4, 13, GameIconState::Uncached);
        result.source_path = Some(ICON.into());
        result.resolve(&root, &client, GameIconMode::CacheOnly)
    };
    assert_eq!(read().await.unwrap().state, GameIconState::Uncached);
    assert!(!root.exists());
    let now = Timestamp::now();
    let mut database = cache::Cache::open(&root, true).await.unwrap().unwrap();
    let mut bytes = png();
    let checksum = cache::fingerprint(&bytes);
    let mut policy = http::Policy {
        store: true,
        max_age: Some(600),
        source_expires: None,
        expires: now.as_second() + 600,
        etag: None,
        last_modified: None,
    };
    database
        .replace(
            ICON,
            now.as_millisecond(),
            Some(&bytes),
            Some(&checksum),
            &policy,
        )
        .await
        .unwrap();
    let found = read().await.unwrap();
    assert_eq!(found.state, GameIconState::Cached);
    assert_eq!(found.png.as_deref(), Some(bytes.as_slice()));
    assert_eq!(found.image_sha256.as_deref(), Some(checksum.as_str()));
    assert!(serde_json::to_value(&found).unwrap().get("png").is_none());

    bytes[10] ^= 1;
    database
        .replace(
            ICON,
            now.as_millisecond() + 1,
            Some(&bytes),
            Some(&checksum),
            &policy,
        )
        .await
        .unwrap();
    assert_eq!(read().await.unwrap().state, GameIconState::InvalidImage);
    policy.store = false;
    database
        .replace(ICON, now.as_millisecond() + 2, None, None, &policy)
        .await
        .unwrap();
    assert_eq!(read().await.unwrap().state, GameIconState::Uncached);
}

#[tokio::test]
async fn cache_evicts_old_data_under_the_byte_budget() {
    let folder = tempfile::tempdir().unwrap();
    let mut database = cache::Cache::open(folder.path(), true)
        .await
        .unwrap()
        .unwrap();
    let now = Timestamp::now();
    let policy = http::Policy {
        store: true,
        max_age: Some(600),
        source_expires: None,
        expires: now.as_second() + 600,
        etag: None,
        last_modified: None,
    };
    // Use large synthetic records to hit the byte budget with few cache entries.
    let bytes = vec![0; super::MAX_ICON_BYTES];
    let digest = cache::fingerprint(&bytes);
    for index in 1..=24 {
        database
            .replace(
                &format!("/Images/{index}.png"),
                now.as_millisecond() + index,
                Some(&bytes),
                Some(&digest),
                &policy,
            )
            .await
            .unwrap();
    }
    assert!(
        database
            .record("/Images/1.png", now.as_millisecond())
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        database
            .record("/Images/24.png", now.as_millisecond())
            .await
            .unwrap()
            .unwrap()
            .verified()
    );
}

#[tokio::test]
async fn conditional_response_preserves_validator_and_mandatory_revalidation() {
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let bytes = png();
    let previous = cache::Record {
        sha256: Some(cache::fingerprint(&bytes)),
        png: Some(bytes),
        max_age: Some(0),
        source_expires: None,
        expires: Timestamp::now().as_second(),
        etag: Some("\"original\"".into()),
        last_modified: None,
    };
    let time = Timestamp::now().as_second();
    for (tag, matches) in [("\"different\"", false), ("\"original\"", true)] {
        let headers = format!(
            "ETag: {tag}\r\nExpires: Thu, 01 Jan 2037 00:00:00 GMT\r\nContent-Length: 0\r\n"
        );
        let fetched =
            fixture_exchange(
                ICON,
                None,
                "image/png",
                "304 Not Modified",
                &headers,
                b"",
                |origin| {
                    let client = &client;
                    let previous = &previous;
                    async move {
                        http::request(client, &format!("{origin}{ICON}"), Some(previous)).await
                    }
                },
            )
            .await;
        if matches {
            let http::Fetch::Unchanged(policy) = fetched else {
                panic!("Expected to revalidate the same representation");
            };
            assert_eq!(policy.etag.as_deref(), Some("\"original\""));
            assert_eq!(policy.max_age, Some(0));
            assert!(policy.source_expires.is_some_and(|expires| expires > time));
            assert!((time..=Timestamp::now().as_second()).contains(&policy.expires));
        } else {
            assert!(matches!(
                fetched,
                http::Fetch::Failed(GameIconState::Unavailable)
            ));
        }
    }
}

#[tokio::test]
async fn refresh_lock_blocks_competing_writers_but_not_local_reads() {
    let folder = tempfile::tempdir().unwrap();
    let database = cache::Cache::open(folder.path(), true)
        .await
        .unwrap()
        .unwrap();
    let guard = database.try_refresh().unwrap().unwrap();
    let competitor = cache::Cache::open(folder.path(), true)
        .await
        .unwrap()
        .unwrap();
    assert!(competitor.try_refresh().unwrap().is_none());

    let mut result = GameIcon::new(4, 13, GameIconState::Uncached);
    result.source_path = Some(ICON.into());
    let client = RaPublicClient::default();
    let deferred = result
        .resolve(folder.path(), &client, GameIconMode::Refresh)
        .await
        .unwrap();
    assert_eq!(deferred.state, GameIconState::Deferred);
    let available = deferred
        .resolve(folder.path(), &client, GameIconMode::CacheOnly)
        .await
        .unwrap();
    assert_eq!(available.state, GameIconState::Uncached);

    drop(guard);
    assert!(competitor.try_refresh().unwrap().is_some());
}

#[tokio::test]
async fn cache_provisioning_preserves_unowned_database_and_journal_paths() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("ra-game-icons-v1.sqlite3");
    std::fs::write(&file, b"").unwrap();
    assert!(cache::Cache::open(folder.path(), true).await.is_err());
    assert_eq!(std::fs::read(&file).unwrap(), b"");
    std::fs::remove_file(&file).unwrap();

    let journal = folder.path().join("ra-game-icons-v1.sqlite3-journal");
    std::fs::write(&journal, b"keep this file").unwrap();
    assert!(cache::Cache::open(folder.path(), true).await.is_err());
    assert_eq!(std::fs::read(&journal).unwrap(), b"keep this file");
    assert!(!file.exists());
}

#[tokio::test]
async fn unusable_304_recovers_with_one_unconditional_validated_download() {
    use std::net::Ipv4Addr;
    use tokio::{
        io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
        net::TcpListener,
    };

    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let url = format!("http://{}{}", listener.local_addr().unwrap(), ICON);
    let replacement = png();
    let server = async {
        for is_conditional in [true, false] {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = BufReader::new(&mut stream);
            let mut line = String::new();
            request.read_line(&mut line).await.unwrap();
            assert_eq!(line, format!("GET {ICON} HTTP/1.1\r\n"));
            let mut validators = Vec::new();
            loop {
                line.clear();
                let count = request.read_line(&mut line).await.unwrap();
                if count == 0 || line == "\r\n" {
                    break;
                }
                if let Some((name, value)) = line.split_once(':')
                    && (name.eq_ignore_ascii_case("if-none-match")
                        || name.eq_ignore_ascii_case("if-modified-since"))
                {
                    validators.push(value.trim().to_owned());
                }
            }
            if is_conditional {
                assert_eq!(validators, ["W/\"art\""]);
                stream
                    .write_all(
                        b"HTTP/1.1 304 Not Modified\r\nConnection: close\r\nETag: \"art\"\r\n\r\n",
                    )
                    .await
                    .unwrap();
            } else {
                assert!(validators.is_empty());
                let header = format!(
                    "HTTP/1.1 200 OK\r\nConnection: close\r\nETag: \"art\"\r\nContent-Type: image/png\r\nContent-Length: {}\r\n\r\n",
                    replacement.len()
                );
                stream.write_all(header.as_bytes()).await.unwrap();
                stream.write_all(&replacement).await.unwrap();
            }
        }
    };
    let old_bytes = vec![1, 2, 3];
    let previous = cache::Record {
        sha256: Some(cache::fingerprint(&old_bytes)),
        png: Some(old_bytes),
        max_age: Some(0),
        source_expires: None,
        expires: Timestamp::now().as_second(),
        etag: Some("W/\"art\"".into()),
        last_modified: None,
    };
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let (fetched, ()) = tokio::time::timeout(std::time::Duration::from_secs(3), async {
        tokio::join!(http::request(&client, &url, Some(&previous)), server)
    })
    .await
    .unwrap();
    let http::Fetch::Image(bytes, policy) = fetched else {
        panic!("Expected a decoded unconditional image");
    };
    assert_eq!(bytes, replacement);
    assert_eq!(policy.etag.as_deref(), Some("\"art\""));
}

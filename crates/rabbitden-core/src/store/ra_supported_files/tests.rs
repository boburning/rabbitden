use super::*;
use std::{net::Ipv4Addr, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
};

const GAME_ID: u32 = 101;

#[allow(
    clippy::unwrap_used,
    reason = "fixture setup and transport failures must fail the test"
)]
async fn respond(
    library: &Library,
    client: &RaWebApi,
    key: &str,
    status: &str,
    headers: &str,
    body: &str,
) -> Result<RaSupportedFileImport> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let url = format!("http://127.0.0.1:{port}/API/API_GetGameHashes.php?i={GAME_ID}");
    let message = format!("HTTP/1.1 {status}\r\nConnection: close\r\n{headers}\r\n{body}");
    let expected = format!("GET /API/API_GetGameHashes.php?i={GAME_ID}&y={key} HTTP/1.1\r\n");
    let fixture = async move {
        let (mut connection, _) = listener.accept().await.unwrap();
        let mut reader = BufReader::new(&mut connection);
        let mut line = String::new();
        reader.read_line(&mut line).await.unwrap();
        assert!(
            line == expected,
            "Request did not send the expected game and authorization"
        );
        loop {
            line.clear();
            let bytes = reader.read_line(&mut line).await.unwrap();
            if bytes == 0 || line == "\r\n" {
                break;
            }
        }
        let result = connection.write_all(message.as_bytes()).await;
        if let Err(error) = result {
            assert!(matches!(
                error.kind(),
                std::io::ErrorKind::BrokenPipe | std::io::ErrorKind::ConnectionReset
            ));
        }
    };
    let request = library.request_supported_files(GAME_ID, client, &url, key);
    let (result, ()) = tokio::time::timeout(Duration::from_secs(3), async {
        tokio::join!(request, fixture)
    })
    .await
    .unwrap();
    result
}

fn length_header(body: &str) -> String {
    format!("Content-Length: {}\r\n", body.len())
}

#[tokio::test]
async fn keeps_the_last_good_files_after_unsuccessful_or_unsafe_web_responses() {
    let scratch = tempfile::tempdir().unwrap();
    let library = Library::open(scratch.path().join("library.sqlite3"))
        .await
        .unwrap();
    let key = format!("synthetic-fixture-key-{}", std::process::id());
    let client = RaWebApi::loopback_fixture_client().unwrap();
    let body = r#"{"Results":[{"MD5":"00112233445566778899aabbccddeeff","Name":"Synthetic file","Labels":["nointro"],"PatchUrl":null}]}"#;
    let output = respond(
        &library,
        &client,
        &key,
        "200 OK",
        &length_header(body),
        body,
    )
    .await
    .unwrap();
    assert_eq!(output.received_files, 1);
    assert_eq!(output.source.source_kind, RaSupportedFileSourceKind::WebApi);
    assert_eq!(output.source.source_url, source_url(GAME_ID));
    assert_eq!(
        output.source.capture_sha256,
        hex::encode(Sha256::digest(body.as_bytes()))
    );
    let first = library.ra_supported_files(GAME_ID).await.unwrap().unwrap();
    assert_eq!(first.files[0].name, "Synthetic file");
    let refreshed = respond(
        &library,
        &client,
        &key,
        "200 OK",
        &length_header(body),
        body,
    )
    .await
    .unwrap();
    assert!(refreshed.updated);
    assert!(refreshed.source.captured_at > first.source.captured_at);
    assert_eq!(refreshed.source.capture_sha256, first.source.capture_sha256);

    for (status, expected) in [
        ("401 Unauthorized", crate::ErrorCode::RaWebApiAccessDenied),
        ("403 Forbidden", crate::ErrorCode::RaWebApiAccessDenied),
        ("404 Not Found", crate::ErrorCode::RaWebApiGameUnavailable),
        (
            "429 Too Many Requests",
            crate::ErrorCode::RaWebApiRateLimited,
        ),
        (
            "503 Service Unavailable",
            crate::ErrorCode::RaWebApiUnavailable,
        ),
    ] {
        let failure = respond(&library, &client, &key, status, &length_header(&key), &key)
            .await
            .unwrap_err();
        assert_eq!(failure.code(), expected);
        assert!(!failure.to_string().contains(&key));
    }

    let destination = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    destination.set_nonblocking(true).unwrap();
    let redirect = format!(
        "Location: http://127.0.0.1:{}/copy?y={key}\r\nContent-Length: 0\r\n",
        destination.local_addr().unwrap().port()
    );
    let failure = respond(&library, &client, &key, "302 Found", &redirect, "")
        .await
        .unwrap_err();
    assert_eq!(failure.code(), crate::ErrorCode::RaWebApiUnavailable);
    assert_eq!(
        destination.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );

    let reflected = body.replace("Synthetic file", &key);
    let hash_key = "aabbccddeeff00112233445566778899";
    let reflected_hash = body.replace(
        "00112233445566778899aabbccddeeff",
        &hash_key.to_ascii_uppercase(),
    );
    let encoded_patch = format!(
        "https://github.com/RetroAchievements/RAPatches/raw/main/NES/%73{}.zip",
        &key[1..]
    );
    let reflected_patch = body.replace("null", &serde_json::to_string(&encoded_patch).unwrap());
    for (invalid, credential) in [
        ("[]", key.as_str()),
        (&reflected, key.as_str()),
        (&reflected_hash, hash_key),
        (&reflected_patch, key.as_str()),
    ] {
        let failure = respond(
            &library,
            &client,
            credential,
            "200 OK",
            &length_header(invalid),
            invalid,
        )
        .await
        .unwrap_err();
        assert_eq!(failure.code(), crate::ErrorCode::RaWebApiInvalidResponse);
        assert!(!failure.to_string().contains(credential));
    }
    let oversized = "x".repeat(MAX_CAPTURE_BYTES + 1);
    let chunked = format!("{:x}\r\n{oversized}\r\n0\r\n\r\n", oversized.len());
    let failure = respond(
        &library,
        &client,
        &key,
        "200 OK",
        "Transfer-Encoding: chunked\r\n",
        &chunked,
    )
    .await
    .unwrap_err();
    assert_eq!(failure.code(), crate::ErrorCode::RaWebApiInvalidResponse);

    let retained = library.ra_supported_files(GAME_ID).await.unwrap().unwrap();
    assert_eq!(retained.source.captured_at, refreshed.source.captured_at);
    assert_eq!(retained.files[0].name, "Synthetic file");
    let empty = r#"{"Results":[]}"#;
    respond(
        &library,
        &client,
        &key,
        "200 OK",
        &length_header(empty),
        empty,
    )
    .await
    .unwrap();
    assert!(
        library
            .ra_supported_files(GAME_ID)
            .await
            .unwrap()
            .unwrap()
            .files
            .is_empty()
    );
}

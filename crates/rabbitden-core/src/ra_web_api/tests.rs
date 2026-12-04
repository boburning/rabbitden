use super::*;
use std::net::Ipv4Addr;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream},
};

#[tokio::test]
#[allow(
    clippy::unwrap_used,
    reason = "fixture failures must fail the transport test"
)]
async fn pooled_requests_keep_current_credentials_and_separate_proxy_policies() {
    let origin = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let origin_url = format!("http://{}", origin.local_addr().unwrap());
    let proxy = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let proxy_policy =
        reqwest::Proxy::all(format!("http://{}", proxy.local_addr().unwrap())).unwrap();

    // Supply the same proxy to both policy builders without mutating the process
    // environment. Credentialed requests must remove it; archives must retain it.
    let api = RaWebApi {
        client: OnceCell::new_with(Some(
            RaWebApi::build(client_builder(false).proxy(proxy_policy.clone())).unwrap(),
        )),
    };
    let archives = RapatchesClient::default();
    let archive_clone = archives.clone();
    // A Library can be cloned before its first archive request. Both handles
    // must observe the same initialization, then reuse that connection pool.
    archives
        .client
        .set(RapatchesClient::build(client_builder(false).no_proxy().proxy(proxy_policy)).unwrap())
        .unwrap();

    let fixture = async {
        let (connection, _) = origin.accept().await.unwrap();
        let mut origin_connection = BufReader::new(connection);
        respond(
            &mut origin_connection,
            "/profile?u=fixture&y=first-fixture-key",
            None,
            "application/json",
        )
        .await;
        respond(
            &mut origin_connection,
            "/progress",
            Some("replacement-fixture-key"),
            "application/vnd.api+json",
        )
        .await;

        let (connection, _) = proxy.accept().await.unwrap();
        let mut proxy_connection = BufReader::new(connection);
        for path in ["/first.zip", "/second.zip"] {
            respond(
                &mut proxy_connection,
                &format!("{origin_url}{path}"),
                None,
                "application/octet-stream",
            )
            .await;
        }
    };
    let requests = async {
        let first = api
            .get(
                &format!("{origin_url}/profile?u=fixture"),
                "first-fixture-key",
                32,
            )
            .await
            .unwrap();
        assert_eq!(first.as_slice(), b"{}");
        let replacement = api
            .get_v2(
                &format!("{origin_url}/progress"),
                "replacement-fixture-key",
                32,
            )
            .await
            .unwrap();
        assert_eq!(replacement.as_slice(), b"{}");
        for (client, path) in [(&archives, "/first.zip"), (&archive_clone, "/second.zip")] {
            let archive = client
                .get(&format!("{origin_url}{path}"), 32)
                .await
                .unwrap();
            assert_eq!(archive.as_slice(), b"{}");
        }
    };
    // Each listener accepts only one connection. A fresh client per operation
    // or a changed proxy boundary cannot complete this exchange.
    tokio::time::timeout(Duration::from_secs(3), async {
        tokio::join!(requests, fixture)
    })
    .await
    .unwrap();
}

#[allow(
    clippy::unwrap_used,
    reason = "fixture failures must fail the transport test"
)]
async fn respond(
    connection: &mut BufReader<TcpStream>,
    target: &str,
    header_key: Option<&str>,
    accept: &str,
) {
    let mut line = String::new();
    connection.read_line(&mut line).await.unwrap();
    assert!(
        line == format!("GET {target} HTTP/1.1\r\n"),
        "Request changed its target or query credentials"
    );
    let mut key_count = 0;
    let mut accept_count = 0;
    loop {
        line.clear();
        assert!(connection.read_line(&mut line).await.unwrap() > 0);
        if line == "\r\n" {
            break;
        }
        let (name, value) = line.split_once(':').unwrap();
        if name.eq_ignore_ascii_case("X-API-Key") {
            assert!(
                header_key == Some(value.trim()),
                "Request retained an unexpected Web API key"
            );
            key_count += 1;
        } else if name.eq_ignore_ascii_case("Accept") {
            assert_eq!(value.trim(), accept);
            accept_count += 1;
        } else {
            assert!(
                !name.eq_ignore_ascii_case("Authorization")
                    && !name.eq_ignore_ascii_case("Proxy-Authorization")
                    && !name.eq_ignore_ascii_case("Cookie"),
                "Request sent unexpected credentials"
            );
        }
    }
    assert_eq!(key_count, usize::from(header_key.is_some()));
    assert_eq!(accept_count, 1);
    connection
        .get_mut()
        .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}")
        .await
        .unwrap();
}

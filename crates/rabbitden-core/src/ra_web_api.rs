use crate::{Error, RaWebApiFailure, Result};
use reqwest::{Client, ClientBuilder, RequestBuilder, StatusCode, header::HeaderValue};
use std::{sync::Arc, time::Duration};
use tokio::sync::OnceCell;
use zeroize::Zeroizing;

#[cfg(test)]
mod tests;

/// Reusable RetroAchievements transport for one application runtime.
///
/// Keep this owner across refreshes. Construction is lazy and a failed client
/// initialization can be retried. Credentials remain inputs to each operation;
/// they are never retained in the connection pool or its default headers.
#[derive(Default)]
pub struct RaWebApi {
    client: OnceCell<Client>,
}

#[derive(Clone, Default)]
pub(crate) struct RaPublicClient {
    // Library clones share initialization as well as reqwest's connection pool.
    client: Arc<OnceCell<Client>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum RaPatchTransferFailure {
    Unavailable,
    AccessDenied,
    NotFound,
    RateLimited,
    TooLarge,
}

impl std::fmt::Display for RaPatchTransferFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Unavailable => "RAPatches could not complete the archive download.",
            Self::AccessDenied => "RAPatches denied access to the archive.",
            Self::NotFound => "RAPatches did not return the listed archive.",
            Self::RateLimited => "RAPatches is rate limiting archive downloads.",
            Self::TooLarge => "The RAPatches archive exceeds the download size limit.",
        })
    }
}

fn client_builder(https_only: bool) -> ClientBuilder {
    Client::builder()
        .tls_backend_native()
        .tls_version_min(reqwest::tls::Version::TLS_1_2)
        .https_only(https_only)
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(15))
        .user_agent(concat!("RAbbitDen/", env!("CARGO_PKG_VERSION")))
}

impl RaWebApi {
    pub(crate) async fn retroarch_login(
        &self,
        endpoint: &str,
        body: Zeroizing<Vec<u8>>,
    ) -> Result<Zeroizing<Vec<u8>>> {
        // Reqwest owns its copy. Keep the app's encoded request in a clearing buffer.
        let client = self.client().await?;
        let request = client
            .post(endpoint)
            .header(
                reqwest::header::CONTENT_TYPE,
                "application/x-www-form-urlencoded",
            )
            .header(reqwest::header::ACCEPT, "application/json")
            .body(body.to_vec());
        drop(body);
        Self::read_response(request, 16 * 1024).await
    }

    async fn client(&self) -> Result<&Client> {
        self.client
            .get_or_try_init(|| async { Self::build(client_builder(true)) })
            .await
    }

    #[cfg(test)]
    pub(crate) fn loopback_fixture_client() -> Result<Self> {
        Ok(Self {
            client: OnceCell::new_with(Some(Self::build(client_builder(false))?)),
        })
    }

    fn build(builder: ClientBuilder) -> Result<Client> {
        builder
            .no_proxy()
            .build()
            .map_err(|_| RaWebApiFailure::Unavailable.into())
    }

    pub(crate) async fn get(
        &self,
        source_url: &str,
        key: &str,
        max_bytes: usize,
    ) -> Result<Zeroizing<Vec<u8>>> {
        // The API requires the key in the request query. Transport errors and
        // response URLs can contain it, so no underlying error is exposed.
        let request = self
            .client()
            .await?
            .get(source_url)
            .query(&[("y", key)])
            .header(reqwest::header::ACCEPT, "application/json");
        Self::read_response(request, max_bytes).await
    }

    pub(crate) async fn get_v2(
        &self,
        source_url: &str,
        key: &str,
        max_bytes: usize,
    ) -> Result<Zeroizing<Vec<u8>>> {
        let mut key = HeaderValue::from_str(key)
            .map_err(|_| Error::InvalidCredentialInput("Replace the locally stored Web API key"))?;
        key.set_sensitive(true);
        let request = self
            .client()
            .await?
            .get(source_url)
            .header("X-API-Key", key)
            .header(reqwest::header::ACCEPT, "application/vnd.api+json");
        Self::read_response(request, max_bytes).await
    }

    async fn read_response(
        request: RequestBuilder,
        max_bytes: usize,
    ) -> Result<Zeroizing<Vec<u8>>> {
        let mut response = request
            .send()
            .await
            .map_err(|_| RaWebApiFailure::Unavailable)?;
        match response.status() {
            StatusCode::OK => {}
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
                return Err(RaWebApiFailure::AccessDenied.into());
            }
            StatusCode::TOO_MANY_REQUESTS => return Err(RaWebApiFailure::RateLimited.into()),
            StatusCode::NOT_FOUND => return Err(RaWebApiFailure::RecordUnavailable.into()),
            _ => return Err(RaWebApiFailure::Unavailable.into()),
        }
        if response
            .content_length()
            .is_some_and(|length| length > max_bytes as u64)
        {
            return Err(RaWebApiFailure::InvalidResponse.into());
        }
        let mut bytes = Zeroizing::new(Vec::with_capacity(max_bytes));
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| RaWebApiFailure::Unavailable)?
        {
            if chunk.len() > max_bytes - bytes.len() {
                return Err(RaWebApiFailure::InvalidResponse.into());
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(bytes)
    }
}

impl RaPublicClient {
    pub(crate) async fn client(&self) -> std::result::Result<&Client, RaPatchTransferFailure> {
        self.client
            .get_or_try_init(|| async { Self::build(client_builder(true)) })
            .await
    }

    fn build(builder: ClientBuilder) -> std::result::Result<Client, RaPatchTransferFailure> {
        // Public artwork and archives can use the environment's proxy. This client
        // never adds a RetroAchievements query key or authorization header.
        builder
            .build()
            .map_err(|_| RaPatchTransferFailure::Unavailable)
    }

    #[cfg(test)]
    pub(crate) fn loopback_fixture_client() -> Result<Self> {
        let client = Self::build(client_builder(false).no_proxy())
            .map_err(|_| RaWebApiFailure::Unavailable)?;
        Ok(Self {
            client: Arc::new(OnceCell::new_with(Some(client))),
        })
    }

    pub(crate) async fn get(
        &self,
        source_url: &str,
        max_bytes: usize,
    ) -> std::result::Result<Zeroizing<Vec<u8>>, RaPatchTransferFailure> {
        let request = self
            .client()
            .await?
            .get(source_url)
            .header(reqwest::header::ACCEPT, "application/octet-stream");
        RaWebApi::read_response(request, max_bytes)
            .await
            .map_err(|error| match error {
                Error::RaWebApi(RaWebApiFailure::AccessDenied) => {
                    RaPatchTransferFailure::AccessDenied
                }
                Error::RaWebApi(RaWebApiFailure::RecordUnavailable) => {
                    RaPatchTransferFailure::NotFound
                }
                Error::RaWebApi(RaWebApiFailure::RateLimited) => {
                    RaPatchTransferFailure::RateLimited
                }
                Error::RaWebApi(RaWebApiFailure::InvalidResponse) => {
                    RaPatchTransferFailure::TooLarge
                }
                _ => RaPatchTransferFailure::Unavailable,
            })
    }
}

#[cfg(test)]
pub(crate) async fn loopback_exchange<T, F>(
    path: &str,
    key: &str,
    status: &str,
    headers: &str,
    body: &str,
    request: impl FnOnce(String) -> F,
) -> T
where
    F: std::future::Future<Output = T>,
{
    fixture_exchange(
        &format!("{path}&y={key}"),
        None,
        "application/json",
        status,
        headers,
        body.as_bytes(),
        request,
    )
    .await
}

#[cfg(test)]
pub(crate) async fn loopback_v2_exchange<T, F>(
    path: &str,
    key: &str,
    status: &str,
    headers: &str,
    body: &str,
    request: impl FnOnce(String) -> F,
) -> T
where
    F: std::future::Future<Output = T>,
{
    fixture_exchange(
        path,
        Some(key),
        "application/vnd.api+json",
        status,
        headers,
        body.as_bytes(),
        request,
    )
    .await
}

#[cfg(test)]
pub(crate) async fn loopback_archive_exchange<T, F>(
    path: &str,
    status: &str,
    headers: &str,
    body: &[u8],
    request: impl FnOnce(String) -> F,
) -> T
where
    F: std::future::Future<Output = T>,
{
    fixture_exchange(
        path,
        None,
        "application/octet-stream",
        status,
        headers,
        body,
        request,
    )
    .await
}

#[cfg(test)]
pub(crate) async fn loopback_login_exchange<T, F>(
    expected_body: &[u8],
    status: &str,
    body: &str,
    request: impl FnOnce(String) -> F,
) -> T
where
    F: std::future::Future<Output = T>,
{
    fixture_http_exchange(
        ("POST /dorequest.php HTTP/1.1\r\n", Some(expected_body)),
        None,
        "application/json",
        status,
        &format!("Content-Length: {}\r\n", body.len()),
        body.as_bytes(),
        request,
    )
    .await
}

#[cfg(test)]
pub(crate) async fn fixture_exchange<T, F>(
    path: &str,
    header_key: Option<&str>,
    accept: &str,
    status: &str,
    headers: &str,
    body: &[u8],
    request: impl FnOnce(String) -> F,
) -> T
where
    F: std::future::Future<Output = T>,
{
    fixture_http_exchange(
        (&format!("GET {path} HTTP/1.1\r\n"), None),
        header_key,
        accept,
        status,
        headers,
        body,
        request,
    )
    .await
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "fixture setup and transport failures must fail the test"
)]
async fn fixture_http_exchange<T, F>(
    expected: (&str, Option<&[u8]>),
    header_key: Option<&str>,
    accept: &str,
    status: &str,
    headers: &str,
    body: &[u8],
    request: impl FnOnce(String) -> F,
) -> T
where
    F: std::future::Future<Output = T>,
{
    use std::net::Ipv4Addr;
    use tokio::{
        io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
        net::TcpListener,
    };

    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let mut message =
        format!("HTTP/1.1 {status}\r\nConnection: close\r\n{headers}\r\n").into_bytes();
    message.extend_from_slice(body);
    let (expected_line, expected_body) = expected;
    let fixture = async move {
        let (mut connection, _) = listener.accept().await.unwrap();
        let mut reader = BufReader::new(&mut connection);
        let mut line = String::new();
        reader.read_line(&mut line).await.unwrap();
        assert!(
            line == expected_line,
            "Request did not send the expected lookup and authorization"
        );
        let mut authorization_count = 0;
        let mut accept_count = 0;
        let mut content_length = None;
        let mut form_content_type = false;
        loop {
            line.clear();
            let bytes = reader.read_line(&mut line).await.unwrap();
            if bytes == 0 || line == "\r\n" {
                break;
            }
            if let Some((name, value)) = line.split_once(':') {
                if name.eq_ignore_ascii_case("X-API-Key") {
                    assert!(
                        header_key == Some(value.trim()),
                        "Request sent unexpected header authorization"
                    );
                    authorization_count += 1;
                } else if name.eq_ignore_ascii_case("Accept") {
                    assert_eq!(value.trim(), accept);
                    accept_count += 1;
                } else if name.eq_ignore_ascii_case("Content-Length") {
                    content_length = value.trim().parse::<usize>().ok();
                } else if name.eq_ignore_ascii_case("Content-Type") {
                    form_content_type = value.trim() == "application/x-www-form-urlencoded";
                } else {
                    assert!(
                        !name.eq_ignore_ascii_case("Authorization")
                            && !name.eq_ignore_ascii_case("Cookie"),
                        "Request sent unexpected credentials"
                    );
                }
            }
        }
        assert_eq!(authorization_count, usize::from(header_key.is_some()));
        assert_eq!(accept_count, 1);
        if let Some(expected_body) = expected_body {
            assert!(form_content_type);
            assert_eq!(content_length, Some(expected_body.len()));
            let mut sent_body = Zeroizing::new(vec![0; expected_body.len()]);
            reader.read_exact(&mut sent_body).await.unwrap();
            assert!(
                sent_body.as_slice() == expected_body,
                "Unexpected fixture request body"
            );
        }
        let result = connection.write_all(&message).await;
        if let Err(error) = result {
            assert!(matches!(
                error.kind(),
                std::io::ErrorKind::BrokenPipe | std::io::ErrorKind::ConnectionReset
            ));
        }
    };
    let fetch = request(format!("http://127.0.0.1:{port}"));
    let (result, ()) = tokio::time::timeout(Duration::from_secs(3), async {
        tokio::join!(fetch, fixture)
    })
    .await
    .unwrap();
    result
}

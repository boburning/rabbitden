use crate::{RaWebApiFailure, Result};
use reqwest::{Client, StatusCode};
use std::time::Duration;
use zeroize::Zeroizing;

pub(crate) struct RaWebApi {
    client: Client,
}

impl RaWebApi {
    pub(crate) fn new() -> Result<Self> {
        Self::build(true)
    }

    #[cfg(test)]
    pub(crate) fn loopback_fixture_client() -> Result<Self> {
        Self::build(false)
    }

    fn build(https_only: bool) -> Result<Self> {
        let client = Client::builder()
            .tls_backend_native()
            .tls_version_min(reqwest::tls::Version::TLS_1_2)
            .https_only(https_only)
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(15))
            .user_agent(concat!("RAbbitDen/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|_| RaWebApiFailure::Unavailable)?;
        Ok(Self { client })
    }

    pub(crate) async fn get(
        &self,
        source_url: &str,
        key: &str,
        max_bytes: usize,
    ) -> Result<Zeroizing<Vec<u8>>> {
        // The API requires the key in the request query. Transport errors and
        // response URLs can contain it, so no underlying error is exposed.
        let mut response = self
            .client
            .get(source_url)
            .query(&[("y", key)])
            .header(reqwest::header::ACCEPT, "application/json")
            .send()
            .await
            .map_err(|_| RaWebApiFailure::Unavailable)?;
        match response.status() {
            StatusCode::OK => {}
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
                return Err(RaWebApiFailure::AccessDenied.into());
            }
            StatusCode::TOO_MANY_REQUESTS => return Err(RaWebApiFailure::RateLimited.into()),
            StatusCode::NOT_FOUND => return Err(RaWebApiFailure::GameUnavailable.into()),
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

//! ADR 0007 setup: obtain the token for tracked RetroArch sessions.
//!
//! RAbbitDen sends one rcheevos `login2` request per setup and submits
//! nothing. The token is kept only when its account is the selected account.

use super::ra_account_profile::{PROFILE_URL, account_lookup, fetch_account_profile};
use crate::{
    Error, Library, LibraryLocation, RaWebApiFailure, Result,
    ra_credentials::{RaCredentialStore, TrackedRetroArchCredential},
    ra_web_api::RaWebApi,
};
use rabbitden_rcheevos::login::{LoginRejection, LoginResponse, login_request, login_response};
use serde::Serialize;
use zeroize::Zeroizing;

#[cfg(test)]
mod tests;

const MAX_LOGIN_BYTES: usize = 16 * 1024;

/// The account that a stored tracked-session pair is bound to.
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackedRetroArchSetup {
    pub account_ulid: String,
    pub display_name: String,
}

impl LibraryLocation {
    /// Sign in once with the player's password and store the returned token
    /// for tracked RetroArch sessions. The password is used for this request
    /// only and is never stored.
    pub async fn set_up_tracked_retroarch(
        &self,
        api: &RaWebApi,
        username: &str,
        password: Zeroizing<Vec<u8>>,
    ) -> Result<TrackedRetroArchSetup> {
        let store = RaCredentialStore::for_workspace(self)?;
        // The account check needs the Web API key, so check it before signing in.
        let key = store.load_web_api_key().await?;
        let key = std::str::from_utf8(&key)
            .map_err(|_| Error::InvalidCredentialInput("Replace the locally stored Web API key"))?;
        let credential = self
            .open()
            .await?
            .obtain_tracked_retroarch(api, None, PROFILE_URL, key, username, password)
            .await?;
        store.store_tracked_retroarch(&credential).await?;
        Ok(TrackedRetroArchSetup {
            account_ulid: credential.account_ulid.clone(),
            display_name: credential.user.clone(),
        })
    }
}

impl Library {
    async fn obtain_tracked_retroarch(
        &self,
        api: &RaWebApi,
        login_endpoint: Option<&str>,
        profile_endpoint: &str,
        key: &str,
        username: &str,
        password: Zeroizing<Vec<u8>>,
    ) -> Result<TrackedRetroArchCredential> {
        let selected = self
            .selected_ra_account()
            .await?
            .ok_or(Error::InvalidRaAccountIdentifier(
                "Choose a saved profile with raden ra-account select before setting up tracked play",
            ))?;
        let request = login_request(username, &password).map_err(|_| {
            Error::InvalidCredentialInput(
                "Enter a RetroAchievements username and password of at most 256 bytes each",
            )
        })?;
        drop(password);
        let target = login_endpoint.unwrap_or(&request.url);
        let (status, body) = api
            .post_form(
                target,
                &request.content_type,
                request.post_data,
                MAX_LOGIN_BYTES,
            )
            .await?;
        let response =
            login_response(&body, status).map_err(|_| RaWebApiFailure::InvalidResponse)?;
        drop(body);
        let (user, token) = match response {
            LoginResponse::Accepted { user, token } => (user, token),
            LoginResponse::Rejected { reason, .. } => {
                return Err(match reason {
                    LoginRejection::InvalidCredentials => Error::RaLoginRejected,
                    LoginRejection::AccessDenied => RaWebApiFailure::AccessDenied.into(),
                    LoginRejection::UnusableResponse => RaWebApiFailure::InvalidResponse.into(),
                    LoginRejection::ExpiredToken
                    | LoginRejection::NoResponse
                    | LoginRejection::Other(_) => RaWebApiFailure::Unavailable.into(),
                });
            }
        };
        // Fail closed: an account that cannot be resolved, or resolves to
        // another account, is neither stored nor saved as a profile.
        let lookup = account_lookup(&user).map_err(|_| {
            Error::InvalidRaAccountIdentifier(
                "RAbbitDen cannot check the account name RetroAchievements returned. Nothing was stored",
            )
        })?;
        let (profile, started) = fetch_account_profile(&lookup, api, profile_endpoint, key).await?;
        if profile.account_ulid != selected.account_ulid {
            return Err(Error::RaLoginAccountMismatch);
        }
        self.publish_account_profile(&profile, started).await?;
        Ok(TrackedRetroArchCredential {
            account_ulid: profile.account_ulid,
            user,
            token,
        })
    }
}

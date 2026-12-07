use super::ra_account_profile::{
    PROFILE_URL, fetch_account_profile, is_account_name, normalize_ulid,
};
use crate::{
    Error, LibraryLocation, RaWebApi, RaWebApiFailure, Result, ra_credentials::RaCredentialStore,
};
use jiff::Timestamp;
use rabbitden_rcheevos::encode_retroarch_login;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

const CONNECT_URL: &str = "https://retroachievements.org/dorequest.php";

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RetroArchAccountStatus {
    Absent,
    SavedForSelectedAccount,
    SavedForAnotherAccount,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct LoginResponse<'a> {
    success: bool,
    user: Option<&'a str>,
    token: Option<&'a str>,
}

// Do not derive Debug or expose this device-only record through CLI or IPC.
#[derive(Deserialize, Serialize)]
struct StoredAccount<'a> {
    account_ulid: &'a str,
    display_name: &'a str,
    token: &'a str,
}

impl LibraryLocation {
    /// Report the locally stored binding. This does not check live token validity.
    pub async fn retroarch_account_status(&self) -> Result<RetroArchAccountStatus> {
        let store = RaCredentialStore::for_workspace(self)?;
        let Some(bytes) = store.load_retroarch_account().await? else {
            return Ok(RetroArchAccountStatus::Absent);
        };
        let binding: StoredAccount<'_> = serde_json::from_slice(&bytes).map_err(|_| {
            Error::InvalidCredentialInput("Remove the saved RetroArch sign-in and set it up again")
        })?;
        if normalize_ulid(binding.account_ulid).as_deref() != Some(binding.account_ulid)
            || !is_account_name(binding.display_name)
            || !valid_token(binding.token)
        {
            return Err(Error::InvalidCredentialInput(
                "Remove the saved RetroArch sign-in and set it up again",
            ));
        }
        let selected = self.open().await?.selected_ra_account().await?;
        if selected.is_some_and(|profile| profile.account_ulid == binding.account_ulid) {
            Ok(RetroArchAccountStatus::SavedForSelectedAccount)
        } else {
            Ok(RetroArchAccountStatus::SavedForAnotherAccount)
        }
    }

    /// Obtain and bind one token to the selected profile without changing that profile.
    pub async fn setup_retroarch_account(
        &self,
        api: &RaWebApi,
        username: &str,
        password: Zeroizing<Vec<u8>>,
    ) -> Result<RetroArchAccountStatus> {
        self.setup_retroarch_account_at(api, username, password, (CONNECT_URL, PROFILE_URL))
            .await
    }

    async fn setup_retroarch_account_at(
        &self,
        api: &RaWebApi,
        username: &str,
        password: Zeroizing<Vec<u8>>,
        endpoints: (&str, &str),
    ) -> Result<RetroArchAccountStatus> {
        let library = self.open().await?;
        let selected =
            library
                .selected_ra_account()
                .await?
                .ok_or(Error::InvalidCredentialInput(
                    "Select a saved RetroAchievements profile before setting up RetroArch",
                ))?;
        let store = RaCredentialStore::for_workspace(self)?;
        let key = store.load_web_api_key().await?;
        let key = std::str::from_utf8(&key)
            .map_err(|_| Error::InvalidCredentialInput("Replace the locally stored Web API key"))?;
        let body = encode_retroarch_login(username, &password).ok_or(
            Error::InvalidCredentialInput("Enter a RetroAchievements username and password"),
        )?;
        drop(password);
        let binding = verified_binding(
            api,
            body,
            key,
            &selected.account_ulid,
            endpoints.0,
            endpoints.1,
        )
        .await?;
        if !library
            .selected_ra_account()
            .await?
            .is_some_and(|profile| profile.account_ulid == selected.account_ulid)
        {
            return Err(Error::InvalidCredentialInput(
                "The selected RetroAchievements profile changed. Check it and set up RetroArch again",
            ));
        }
        store.store_retroarch_account(binding).await?;
        Ok(RetroArchAccountStatus::SavedForSelectedAccount)
    }

    pub async fn remove_retroarch_account(&self) -> Result<RetroArchAccountStatus> {
        RaCredentialStore::for_workspace(self)?
            .remove_retroarch_account()
            .await?;
        Ok(RetroArchAccountStatus::Absent)
    }
}

async fn verified_binding(
    api: &RaWebApi,
    body: Zeroizing<Vec<u8>>,
    web_api_key: &str,
    selected_ulid: &str,
    connect_url: &str,
    profile_url: &str,
) -> Result<Zeroizing<Vec<u8>>> {
    let bytes = api.retroarch_login(connect_url, body).await?;
    let response: LoginResponse<'_> =
        serde_json::from_slice(&bytes).map_err(|_| RaWebApiFailure::InvalidResponse)?;
    if !response.success {
        return Err(RaWebApiFailure::AccessDenied.into());
    }
    let display_name = response
        .user
        .filter(|name| is_account_name(name))
        .ok_or(RaWebApiFailure::InvalidResponse)?;
    let token = response
        .token
        .filter(|token| valid_token(token))
        .ok_or(RaWebApiFailure::InvalidResponse)?;
    let profile = fetch_account_profile(
        display_name,
        api,
        profile_url,
        web_api_key,
        Timestamp::now(),
    )
    .await?;
    // A name can also resolve through the legacy username. Check the current
    // display name from the profile before trusting its stable account ID.
    if profile.display_name != display_name || profile.account_ulid != selected_ulid {
        return Err(Error::InvalidCredentialInput(
            "This RetroArch sign-in is for a different RetroAchievements profile",
        ));
    }
    let binding = StoredAccount {
        account_ulid: selected_ulid,
        display_name,
        token,
    };
    let mut stored = Zeroizing::new(Vec::with_capacity(256));
    serde_json::to_writer(&mut *stored, &binding).map_err(|_| RaWebApiFailure::InvalidResponse)?;
    Ok(stored)
}

fn valid_token(token: &str) -> bool {
    (1..=128).contains(&token.len()) && token.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

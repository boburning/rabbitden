use crate::{Error, Library, Result, paths::try_claim_ra_account_selection};
use jiff::Timestamp;
use serde::Serialize;
#[cfg(feature = "ra-web-api")]
use {
    super::ra_catalog::require_capture_advances,
    crate::{
        LibraryLocation, RaWebApiFailure, ra_credentials::RaCredentialStore, ra_web_api::RaWebApi,
    },
    serde::Deserialize,
    sha2::{Digest, Sha256},
    sqlx::{Sqlite, Transaction},
};

pub(super) const PROFILE_URL: &str = "https://retroachievements.org/API/API_GetUserProfile.php";
#[cfg(feature = "ra-web-api")]
const MAX_PROFILE_BYTES: usize = 32 * 1024;

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RaRankTracking {
    Tracked,
    Untracked,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaAccountProfile {
    pub account_ulid: String,
    pub display_name: String,
    pub hardcore_points: u32,
    pub casual_points: u32,
    pub rank_tracking: RaRankTracking,
    pub source_url: String,
    pub fetched_at: String,
    pub response_sha256: String,
}

#[cfg(feature = "ra-web-api")]
#[derive(Deserialize)]
struct WebProfile {
    #[serde(rename = "ULID")]
    account_ulid: String,
    #[serde(rename = "User")]
    display_name: String,
    #[serde(rename = "UserPic")]
    user_pic: Option<String>,
    #[serde(rename = "TotalPoints")]
    hardcore_points: u32,
    #[serde(rename = "TotalSoftcorePoints")]
    casual_points: u32,
    #[serde(rename = "Untracked")]
    untracked: u8,
}

#[cfg(feature = "ra-web-api")]
impl LibraryLocation {
    /// Find a profile without changing the workspace selection.
    pub async fn find_ra_account_profile(
        &self,
        api: &RaWebApi,
        identifier: &str,
    ) -> Result<RaAccountProfile> {
        let lookup = account_lookup(identifier)?;
        if normalize_ulid(&lookup).is_some()
            && let Some(profile) = self.open().await?.ra_account_profile(&lookup).await?
        {
            return Ok(profile);
        }
        self.refresh_ra_account_profile(api, &lookup).await
    }

    /// Fetch a named or stable account profile with this workspace's Web API key.
    pub async fn refresh_ra_account_profile(
        &self,
        api: &RaWebApi,
        identifier: &str,
    ) -> Result<RaAccountProfile> {
        let lookup = account_lookup(identifier)?;
        let key = RaCredentialStore::for_workspace(self)?
            .load_web_api_key()
            .await?;
        let key = std::str::from_utf8(&key)
            .map_err(|_| Error::InvalidCredentialInput("Replace the locally stored Web API key"))?;
        self.open()
            .await?
            .request_account_profile(&lookup, api, PROFILE_URL, key)
            .await
    }
}

impl Library {
    /// Read the profile the workspace uses by default for progress.
    pub async fn selected_ra_account(&self) -> Result<Option<RaAccountProfile>> {
        self.read_ra_account_profile(None).await
    }

    /// Choose a previously saved profile, or clear the workspace choice.
    pub async fn select_ra_account(
        &self,
        account_ulid: Option<&str>,
    ) -> Result<Option<RaAccountProfile>> {
        let _selection_guard = try_claim_ra_account_selection(self.database_path())?;
        let profile = match account_ulid {
            Some(account_ulid) => Some(self.ra_account_profile(account_ulid).await?.ok_or(
                Error::InvalidRaAccountIdentifier(
                    "Refresh the RetroAchievements profile before selecting it",
                ),
            )?),
            None => None,
        };
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        if let Some(profile) = &profile {
            sqlx::query!(
                "INSERT INTO ra_account_selection (singleton, account_ulid) VALUES (1, ?)
             ON CONFLICT(singleton) DO UPDATE SET account_ulid = excluded.account_ulid",
                profile.account_ulid
            )
            .execute(&mut *write)
            .await?;
        } else {
            sqlx::query!("DELETE FROM ra_account_selection WHERE singleton = 1")
                .execute(&mut *write)
                .await?;
        }
        write.commit().await?;
        Ok(profile)
    }

    /// Read a cached profile by stable ULID without a network or credential store.
    pub async fn ra_account_profile(&self, account_ulid: &str) -> Result<Option<RaAccountProfile>> {
        let account_ulid = normalize_ulid(account_ulid).ok_or(
            Error::InvalidRaAccountIdentifier("Choose a stable RetroAchievements account ULID"),
        )?;
        self.read_ra_account_profile(Some(&account_ulid)).await
    }

    async fn read_ra_account_profile(
        &self,
        account_ulid: Option<&str>,
    ) -> Result<Option<RaAccountProfile>> {
        let row = sqlx::query!(
            "SELECT account_ulid, display_name, hardcore_points, casual_points, untracked,
                    source_url, fetched_at, response_sha256
             FROM ra_account_profiles
             WHERE account_ulid = COALESCE(?, (SELECT account_ulid FROM ra_account_selection WHERE singleton = 1))",
            account_ulid
        )
        .fetch_optional(&self.pool)
        .await?;
        row.map(|row| {
            let rank_tracking = rank_tracking(row.untracked).ok_or_else(|| {
                Error::InvalidStoredValue("Unknown RetroAchievements rank tracking state".into())
            })?;
            if !valid_display_name(&row.display_name) {
                return Err(Error::InvalidStoredValue(
                    "Invalid RetroAchievements profile display name".into(),
                ));
            }
            let lookup = row
                .source_url
                .strip_prefix(PROFILE_URL)
                .and_then(|query| query.strip_prefix("?u="))
                .and_then(|value| account_lookup(value).ok())
                .ok_or_else(|| {
                    Error::InvalidStoredValue("Invalid RetroAchievements profile source".into())
                })?;
            if normalize_ulid(&row.account_ulid).as_deref() != Some(row.account_ulid.as_str())
                || (lookup.len() == 26 && lookup != row.account_ulid)
                || row.fetched_at.parse::<Timestamp>().is_err()
                || row.response_sha256.len() != 64
                || !row
                    .response_sha256
                    .bytes()
                    .all(|byte| byte.is_ascii_hexdigit())
            {
                return Err(Error::InvalidStoredValue(
                    "Invalid RetroAchievements profile provenance".into(),
                ));
            }
            Ok(RaAccountProfile {
                account_ulid: row.account_ulid,
                display_name: row.display_name,
                hardcore_points: u32::try_from(row.hardcore_points).map_err(invalid_points)?,
                casual_points: u32::try_from(row.casual_points).map_err(invalid_points)?,
                rank_tracking,
                source_url: profile_source_url(&lookup),
                fetched_at: row.fetched_at,
                response_sha256: row.response_sha256,
            })
        })
        .transpose()
    }

    #[cfg(feature = "ra-web-api")]
    async fn request_account_profile(
        &self,
        lookup: &str,
        api: &RaWebApi,
        endpoint: &str,
        key: &str,
    ) -> Result<RaAccountProfile> {
        let (profile, started) = fetch_account_profile(lookup, api, endpoint, key).await?;
        self.publish_account_profile(&profile, started).await?;
        Ok(profile)
    }

    #[cfg(feature = "ra-web-api")]
    pub(super) async fn publish_account_profile(
        &self,
        profile: &RaAccountProfile,
        started: Timestamp,
    ) -> Result<()> {
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        write_account_profile(&mut write, profile, started).await?;
        write.commit().await?;
        Ok(())
    }
}

#[cfg(feature = "ra-web-api")]
pub(super) async fn write_account_profile(
    write: &mut Transaction<'_, Sqlite>,
    profile: &RaAccountProfile,
    started: Timestamp,
) -> Result<()> {
    let previous = sqlx::query!(
        "SELECT fetched_at FROM ra_account_profiles WHERE account_ulid = ?",
        profile.account_ulid
    )
    .fetch_optional(&mut **write)
    .await?;
    if let Some(previous) = previous {
        require_capture_advances(&previous.fetched_at, started)?;
    }
    let untracked = profile.rank_tracking == RaRankTracking::Untracked;
    sqlx::query!(
        "INSERT INTO ra_account_profiles (
                account_ulid, display_name, hardcore_points, casual_points, untracked,
                source_url, fetched_at, response_sha256
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(account_ulid) DO UPDATE SET
                display_name = excluded.display_name,
                hardcore_points = excluded.hardcore_points,
                casual_points = excluded.casual_points,
                untracked = excluded.untracked,
                source_url = excluded.source_url,
                fetched_at = excluded.fetched_at,
                response_sha256 = excluded.response_sha256",
        profile.account_ulid,
        profile.display_name,
        profile.hardcore_points,
        profile.casual_points,
        untracked,
        profile.source_url,
        profile.fetched_at,
        profile.response_sha256,
    )
    .execute(&mut **write)
    .await?;
    Ok(())
}

/// Fetch and check a profile without saving it, so a caller can decide whether
/// this account may be recorded.
#[cfg(feature = "ra-web-api")]
pub(super) async fn fetch_account_profile(
    lookup: &str,
    api: &RaWebApi,
    endpoint: &str,
    key: &str,
) -> Result<(RaAccountProfile, Timestamp)> {
    if contains_identifier_key(lookup, key) {
        return Err(Error::InvalidRaAccountIdentifier(
            "Choose an account name or ULID, separate from the Web API key",
        ));
    }
    let started = Timestamp::now();
    let bytes = api
        .get(&format!("{endpoint}?u={lookup}"), key, MAX_PROFILE_BYTES)
        .await?;
    Ok((parse_profile(&bytes, lookup, key, started)?, started))
}

pub(super) fn normalize_ulid(value: &str) -> Option<String> {
    const BASE32: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
    if value.len() != 26 || !matches!(value.as_bytes()[0], b'0'..=b'7') {
        return None;
    }
    let canonical = value.to_ascii_uppercase();
    canonical
        .bytes()
        .all(|byte| BASE32.contains(&byte))
        .then_some(canonical)
}

fn rank_tracking(untracked: i64) -> Option<RaRankTracking> {
    match untracked {
        0 => Some(RaRankTracking::Tracked),
        1 => Some(RaRankTracking::Untracked),
        _ => None,
    }
}

fn invalid_points(_: std::num::TryFromIntError) -> Error {
    Error::InvalidStoredValue("Invalid RetroAchievements profile points".into())
}

pub(super) fn account_lookup(value: &str) -> Result<String> {
    normalize_ulid(value)
        .or_else(|| is_account_name(value).then(|| value.to_owned()))
        .ok_or(Error::InvalidRaAccountIdentifier(
            "Choose a RetroAchievements username or stable account ULID",
        ))
}

fn profile_source_url(lookup: &str) -> String {
    format!("{PROFILE_URL}?u={lookup}")
}

fn is_account_name(value: &str) -> bool {
    (2..=20).contains(&value.len()) && value.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

#[cfg(feature = "ra-web-api")]
fn matches_named_lookup(profile: &WebProfile, lookup: &str) -> bool {
    if profile.display_name.eq_ignore_ascii_case(lookup) {
        return true;
    }

    // RAWeb composes this relative path from the login username, which can
    // differ from the public display name in the User field.
    profile
        .user_pic
        .as_deref()
        .and_then(|path| path.strip_prefix("/UserPic/"))
        .and_then(|filename| filename.strip_suffix(".png"))
        .is_some_and(|name| is_account_name(name) && name.eq_ignore_ascii_case(lookup))
}

pub(super) fn valid_display_name(name: &str) -> bool {
    !name.trim().is_empty() && name.len() <= 512 && !name.chars().any(char::is_control)
}

#[cfg(feature = "ra-web-api")]
fn contains_identifier_key(identifier: &str, key: &str) -> bool {
    identifier
        .as_bytes()
        .windows(key.len())
        .any(|candidate| candidate.eq_ignore_ascii_case(key.as_bytes()))
}

#[cfg(feature = "ra-web-api")]
fn parse_profile(
    bytes: &[u8],
    lookup: &str,
    key: &str,
    started: Timestamp,
) -> Result<RaAccountProfile> {
    if bytes.iter().find(|byte| !byte.is_ascii_whitespace()) != Some(&b'{') {
        return Err(RaWebApiFailure::InvalidResponse.into());
    }
    let wire: WebProfile =
        serde_json::from_slice(bytes).map_err(|_| RaWebApiFailure::InvalidResponse)?;
    let account_ulid =
        normalize_ulid(&wire.account_ulid).ok_or(RaWebApiFailure::InvalidResponse)?;
    let matches_lookup = if lookup.len() == 26 {
        lookup == account_ulid
    } else {
        matches_named_lookup(&wire, lookup)
    };
    if !matches_lookup
        || contains_identifier_key(&account_ulid, key)
        || wire.display_name.contains(key)
        || !valid_display_name(&wire.display_name)
    {
        return Err(RaWebApiFailure::InvalidResponse.into());
    }
    let rank_tracking =
        rank_tracking(i64::from(wire.untracked)).ok_or(RaWebApiFailure::InvalidResponse)?;
    Ok(RaAccountProfile {
        account_ulid,
        display_name: wire.display_name,
        hardcore_points: wire.hardcore_points,
        casual_points: wire.casual_points,
        rank_tracking,
        source_url: profile_source_url(lookup),
        fetched_at: format!("{started:.9}"),
        response_sha256: hex::encode(Sha256::digest(bytes)),
    })
}

#[cfg(all(test, feature = "ra-web-api"))]
mod tests;

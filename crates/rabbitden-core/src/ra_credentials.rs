use crate::channel::workspace_scope_digest;
use crate::{Error, LibraryLocation, RaCredentialStatus, Result};
use zeroize::Zeroizing;

const WEB_API_KEY_ACCOUNT: &str = "retroachievements-web-api-key";
/// ADR 0007: the `login2` user and token for tracked RetroArch sessions.
const TRACKED_RETROARCH_ACCOUNT: &str = "retroachievements-tracked-retroarch";
pub const WEB_API_KEY_MAX_BYTES: usize = 512;
#[cfg(feature = "ra-web-api")]
const TRACKED_RETROARCH_MAX_BYTES: usize = 2048;

/// The stored pair for tracked RetroArch sessions, bound to one account.
#[cfg(feature = "ra-web-api")]
pub(crate) struct TrackedRetroArchCredential {
    pub(crate) account_ulid: String,
    pub(crate) user: String,
    pub(crate) token: Zeroizing<String>,
}

#[cfg(feature = "ra-web-api")]
impl std::fmt::Debug for TrackedRetroArchCredential {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("TrackedRetroArchCredential")
            .field("account_ulid", &self.account_ulid)
            .finish_non_exhaustive()
    }
}

/// One device-local credential slot for a desktop channel or explicit workspace.
pub struct RaCredentialStore {
    service: String,
}

impl RaCredentialStore {
    pub fn for_workspace(location: &LibraryLocation) -> Result<Self> {
        let service = match location {
            LibraryLocation::Channel(channel) => channel.application_id().to_owned(),
            LibraryLocation::Explicit(database) => {
                let name = database
                    .file_name()
                    .ok_or(Error::DataDirectoryUnavailable)?;
                let directory = database.parent().ok_or(Error::DataDirectoryUnavailable)?;
                let directory = std::fs::canonicalize(directory).map_err(|source| Error::Io {
                    path: directory.into(),
                    source,
                })?;
                if !directory.is_dir() {
                    return Err(Error::InvalidCredentialInput(
                        "Choose an existing workspace directory for local credentials",
                    ));
                }
                format!(
                    "io.github.boburning.rabbitden.workspace.{}",
                    workspace_scope_digest(&directory.join(name))
                )
            }
        };
        Ok(Self { service })
    }

    pub async fn status(&self) -> Result<RaCredentialStatus> {
        self.with_store(|service| native_status(service, WEB_API_KEY_ACCOUNT))
            .await
    }

    /// Whether a pair for tracked RetroArch sessions is stored.
    pub async fn tracked_retroarch_status(&self) -> Result<RaCredentialStatus> {
        self.with_store(|service| native_status(service, TRACKED_RETROARCH_ACCOUNT))
            .await
    }

    #[cfg(feature = "ra-web-api")]
    pub(crate) async fn store_tracked_retroarch(
        &self,
        credential: &TrackedRetroArchCredential,
        selection_guard: crate::paths::WorkspaceLock,
    ) -> Result<RaCredentialStatus> {
        #[derive(serde::Serialize)]
        struct StoredPair<'a> {
            account_ulid: &'a str,
            user: &'a str,
            token: &'a str,
        }
        // Reserve the worst case for JSON escaping (six bytes per input byte)
        // up front, so serialization never leaves copies of the token in
        // reallocated memory.
        let fields = credential.account_ulid.len() + credential.user.len() + credential.token.len();
        let mut secret = Zeroizing::new(Vec::with_capacity(6 * fields + 64));
        serde_json::to_writer(
            &mut *secret,
            &StoredPair {
                account_ulid: &credential.account_ulid,
                user: &credential.user,
                token: &credential.token,
            },
        )
        .map_err(|_| Error::CredentialStoreUnavailable)?;
        if secret.len() > TRACKED_RETROARCH_MAX_BYTES {
            return Err(crate::RaWebApiFailure::InvalidResponse.into());
        }
        self.with_store(move |service| {
            // Keep the selection stable even if the caller's runtime shuts down
            // while this native write is still running.
            let _selection_guard = selection_guard;
            native_entry(service, TRACKED_RETROARCH_ACCOUNT)?
                .set_secret(&secret)
                .map_err(|_| Error::CredentialStoreUnavailable)?;
            Ok(RaCredentialStatus::Stored)
        })
        .await
    }

    /// Read the stored pair for a tracked RetroArch session.
    #[cfg(all(windows, target_arch = "x86_64", feature = "ra-web-api"))]
    pub(crate) async fn load_tracked_retroarch(&self) -> Result<TrackedRetroArchCredential> {
        self.with_store(read_tracked_retroarch).await
    }

    /// Delete the stored pair only if it is still the pair a session used, so
    /// a setup during the session keeps its newer pair. The read, comparison
    /// and deletion run in one credential-store call.
    #[cfg(all(windows, target_arch = "x86_64", feature = "ra-web-api"))]
    pub(crate) async fn remove_tracked_retroarch_if_unchanged(
        &self,
        used: &TrackedRetroArchCredential,
    ) -> Result<bool> {
        let used = TrackedRetroArchCredential {
            account_ulid: used.account_ulid.clone(),
            user: used.user.clone(),
            token: used.token.clone(),
        };
        self.with_store(move |service| {
            let current = read_tracked_retroarch(service)?;
            if current.account_ulid != used.account_ulid
                || current.user != used.user
                || current.token != used.token
            {
                return Ok(false);
            }
            match native_entry(service, TRACKED_RETROARCH_ACCOUNT)?.delete_credential() {
                Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(true),
                Err(_) => Err(Error::CredentialStoreUnavailable),
            }
        })
        .await
    }

    /// Delete the tracked RetroArch pair. RetroAchievements keeps the token
    /// valid; deleting it here only stops RAbbitDen from using it.
    pub async fn remove_tracked_retroarch(&self) -> Result<RaCredentialStatus> {
        self.remove(TRACKED_RETROARCH_ACCOUNT).await
    }

    pub async fn store_web_api_key(&self, key: Zeroizing<Vec<u8>>) -> Result<RaCredentialStatus> {
        if !valid_key(&key) {
            return Err(Error::InvalidCredentialInput(
                "Enter one Web API key without spaces or line breaks",
            ));
        }
        self.with_store(move |service| {
            native_entry(service, WEB_API_KEY_ACCOUNT)?
                .set_secret(&key)
                .map_err(|_| Error::CredentialStoreUnavailable)?;
            Ok(RaCredentialStatus::Stored)
        })
        .await
    }

    pub async fn remove_web_api_key(&self) -> Result<RaCredentialStatus> {
        self.remove(WEB_API_KEY_ACCOUNT).await
    }

    async fn remove(&self, account: &'static str) -> Result<RaCredentialStatus> {
        self.with_store(
            move |service| match native_entry(service, account)?.delete_credential() {
                Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(RaCredentialStatus::Absent),
                Err(_) => Err(Error::CredentialStoreUnavailable),
            },
        )
        .await
    }

    #[cfg(feature = "ra-web-api")]
    pub(crate) async fn load_web_api_key(&self) -> Result<Zeroizing<Vec<u8>>> {
        self.with_store(|service| {
            let key = match native_entry(service, WEB_API_KEY_ACCOUNT)?.get_secret() {
                Ok(secret) => Zeroizing::new(secret),
                Err(keyring_core::Error::NoEntry) => {
                    return Err(crate::RaWebApiFailure::KeyMissing.into());
                }
                Err(_) => return Err(Error::CredentialStoreUnavailable),
            };
            if !valid_key(&key) {
                return Err(Error::InvalidCredentialInput(
                    "Replace the locally stored Web API key",
                ));
            }
            Ok(key)
        })
        .await
    }

    async fn with_store<T: Send + 'static>(
        &self,
        operation: impl FnOnce(&str) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let service = self.service.clone();
        // Native keychain calls can block on the desktop service or its unlock UI.
        tokio::task::spawn_blocking(move || operation(&service))
            .await
            .map_err(|_| Error::CredentialStoreUnavailable)?
    }
}

#[cfg(all(windows, target_arch = "x86_64", feature = "ra-web-api"))]
fn read_tracked_retroarch(service: &str) -> Result<TrackedRetroArchCredential> {
    #[derive(serde::Deserialize)]
    struct StoredPair {
        account_ulid: String,
        user: String,
        token: String,
    }
    let secret = match native_entry(service, TRACKED_RETROARCH_ACCOUNT)?.get_secret() {
        Ok(secret) => Zeroizing::new(secret),
        Err(keyring_core::Error::NoEntry) => {
            return Err(Error::InvalidCredentialInput(
                "Set up tracked RetroArch play with raden ra-credentials set-up-tracked",
            ));
        }
        Err(_) => return Err(Error::CredentialStoreUnavailable),
    };
    let pair: StoredPair = serde_json::from_slice(&secret).map_err(|_| {
        Error::InvalidCredentialInput(
            "Set up tracked RetroArch play again with raden ra-credentials set-up-tracked",
        )
    })?;
    Ok(TrackedRetroArchCredential {
        account_ulid: pair.account_ulid,
        user: pair.user,
        token: Zeroizing::new(pair.token),
    })
}

fn valid_key(key: &[u8]) -> bool {
    !key.is_empty() && key.len() <= WEB_API_KEY_MAX_BYTES && key.iter().all(u8::is_ascii_graphic)
}

#[cfg(not(target_os = "macos"))]
fn native_status(service: &str, account: &str) -> Result<RaCredentialStatus> {
    match native_entry(service, account)?.get_credential() {
        Ok(_) => Ok(RaCredentialStatus::Stored),
        Err(keyring_core::Error::NoEntry) => Ok(RaCredentialStatus::Absent),
        Err(_) => Err(Error::CredentialStoreUnavailable),
    }
}

#[cfg(target_os = "macos")]
fn native_status(service: &str, account: &str) -> Result<RaCredentialStatus> {
    use keyring_core::api::CredentialStoreApi;
    use std::collections::HashMap;

    let store = apple_native_keyring_store::keychain::Store::new()
        .map_err(|_| Error::CredentialStoreUnavailable)?;
    let entries = store
        .search(&HashMap::from([("service", service), ("user", account)]))
        .map_err(|_| Error::CredentialStoreUnavailable)?;
    match entries.len() {
        0 => Ok(RaCredentialStatus::Absent),
        1 => Ok(RaCredentialStatus::Stored),
        _ => Err(Error::CredentialStoreUnavailable),
    }
}

#[cfg(target_os = "linux")]
fn native_entry(service: &str, account: &str) -> Result<keyring_core::Entry> {
    use keyring_core::api::CredentialStoreApi;
    use std::collections::HashMap;

    let store =
        dbus_secret_service_keyring_store::Store::new_with_configuration(&HashMap::from([(
            "connect-timeout",
            "5",
        )]))
        .map_err(|_| Error::CredentialStoreUnavailable)?;
    store
        .build(service, account, None)
        .map_err(|_| Error::CredentialStoreUnavailable)
}

#[cfg(target_os = "macos")]
fn native_entry(service: &str, account: &str) -> Result<keyring_core::Entry> {
    use keyring_core::api::CredentialStoreApi;

    let store = apple_native_keyring_store::keychain::Store::new()
        .map_err(|_| Error::CredentialStoreUnavailable)?;
    store
        .build(service, account, None)
        .map_err(|_| Error::CredentialStoreUnavailable)
}

#[cfg(target_os = "windows")]
fn native_entry(service: &str, account: &str) -> Result<keyring_core::Entry> {
    use keyring_core::api::CredentialStoreApi;
    use std::collections::HashMap;

    let store = windows_native_keyring_store::Store::new()
        .map_err(|_| Error::CredentialStoreUnavailable)?;
    // Local persistence survives process restart without roaming with the user profile.
    store
        .build(
            service,
            account,
            Some(&HashMap::from([("persistence", "local")])),
        )
        .map_err(|_| Error::CredentialStoreUnavailable)
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn native_entry(_service: &str, _account: &str) -> Result<keyring_core::Entry> {
    Err(Error::CredentialStoreUnavailable)
}

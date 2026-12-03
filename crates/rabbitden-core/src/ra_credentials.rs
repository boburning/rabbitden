use crate::{Error, LibraryLocation, Result};
use sha2::{Digest, Sha256};
use std::path::Path;
use zeroize::Zeroizing;

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
const WEB_API_KEY_ACCOUNT: &str = "retroachievements-web-api-key";
pub const WEB_API_KEY_MAX_BYTES: usize = 512;

/// Local credential storage state. It does not express server authentication.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RaCredentialStatus {
    Absent,
    Stored,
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
        self.with_store(native_status).await
    }

    pub async fn store_web_api_key(&self, key: Zeroizing<Vec<u8>>) -> Result<RaCredentialStatus> {
        if !valid_key(&key) {
            return Err(Error::InvalidCredentialInput(
                "Enter one Web API key without spaces or line breaks",
            ));
        }
        self.with_store(move |service| {
            native_entry(service)?
                .set_secret(&key)
                .map_err(|_| Error::CredentialStoreUnavailable)?;
            Ok(RaCredentialStatus::Stored)
        })
        .await
    }

    pub async fn remove_web_api_key(&self) -> Result<RaCredentialStatus> {
        self.with_store(|service| match native_entry(service)?.delete_credential() {
            Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(RaCredentialStatus::Absent),
            Err(_) => Err(Error::CredentialStoreUnavailable),
        })
        .await
    }

    #[cfg(feature = "ra-web-api")]
    pub(crate) async fn load_web_api_key(&self) -> Result<Zeroizing<Vec<u8>>> {
        self.with_store(|service| {
            let key = match native_entry(service)?.get_secret() {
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

fn valid_key(key: &[u8]) -> bool {
    !key.is_empty() && key.len() <= WEB_API_KEY_MAX_BYTES && key.iter().all(u8::is_ascii_graphic)
}

fn workspace_scope_digest(path: &Path) -> String {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        hex::encode(Sha256::digest(path.as_os_str().as_bytes()))
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let mut digest = Sha256::new();
        for unit in path.as_os_str().encode_wide() {
            digest.update(unit.to_le_bytes());
        }
        hex::encode(digest.finalize())
    }
    #[cfg(not(any(unix, windows)))]
    {
        hex::encode(Sha256::digest(path.as_os_str().as_encoded_bytes()))
    }
}

#[cfg(not(target_os = "macos"))]
fn native_status(service: &str) -> Result<RaCredentialStatus> {
    match native_entry(service)?.get_credential() {
        Ok(_) => Ok(RaCredentialStatus::Stored),
        Err(keyring_core::Error::NoEntry) => Ok(RaCredentialStatus::Absent),
        Err(_) => Err(Error::CredentialStoreUnavailable),
    }
}

#[cfg(target_os = "macos")]
fn native_status(service: &str) -> Result<RaCredentialStatus> {
    use keyring_core::api::CredentialStoreApi;
    use std::collections::HashMap;

    let store = apple_native_keyring_store::keychain::Store::new()
        .map_err(|_| Error::CredentialStoreUnavailable)?;
    let entries = store
        .search(&HashMap::from([
            ("service", service),
            ("user", WEB_API_KEY_ACCOUNT),
        ]))
        .map_err(|_| Error::CredentialStoreUnavailable)?;
    match entries.len() {
        0 => Ok(RaCredentialStatus::Absent),
        1 => Ok(RaCredentialStatus::Stored),
        _ => Err(Error::CredentialStoreUnavailable),
    }
}

#[cfg(target_os = "linux")]
fn native_entry(service: &str) -> Result<keyring_core::Entry> {
    use keyring_core::api::CredentialStoreApi;
    use std::collections::HashMap;

    let store =
        dbus_secret_service_keyring_store::Store::new_with_configuration(&HashMap::from([(
            "connect-timeout",
            "5",
        )]))
        .map_err(|_| Error::CredentialStoreUnavailable)?;
    store
        .build(service, WEB_API_KEY_ACCOUNT, None)
        .map_err(|_| Error::CredentialStoreUnavailable)
}

#[cfg(target_os = "macos")]
fn native_entry(service: &str) -> Result<keyring_core::Entry> {
    use keyring_core::api::CredentialStoreApi;

    let store = apple_native_keyring_store::keychain::Store::new()
        .map_err(|_| Error::CredentialStoreUnavailable)?;
    store
        .build(service, WEB_API_KEY_ACCOUNT, None)
        .map_err(|_| Error::CredentialStoreUnavailable)
}

#[cfg(target_os = "windows")]
fn native_entry(service: &str) -> Result<keyring_core::Entry> {
    use keyring_core::api::CredentialStoreApi;
    use std::collections::HashMap;

    let store = windows_native_keyring_store::Store::new()
        .map_err(|_| Error::CredentialStoreUnavailable)?;
    // Local persistence survives process restart without roaming with the user profile.
    store
        .build(
            service,
            WEB_API_KEY_ACCOUNT,
            Some(&HashMap::from([("persistence", "local")])),
        )
        .map_err(|_| Error::CredentialStoreUnavailable)
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn native_entry(_service: &str) -> Result<keyring_core::Entry> {
    Err(Error::CredentialStoreUnavailable)
}

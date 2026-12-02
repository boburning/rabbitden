//! The shared local application core. No emulator, GUI, or RA network dependency.
//!
//! SHA-256 is a local file fingerprint, never an RA identification hash.

mod error;
mod model;
mod scanner;
mod store;

pub use error::{Error, ErrorCode, Result};
pub use model::*;
pub use store::Library;

use std::path::PathBuf;

/// The application data folder shared by the native GUI and both CLI names.
pub fn default_data_dir() -> Result<PathBuf> {
    directories::BaseDirs::new()
        .map(|dirs| dirs.data_local_dir().join("rabbitden"))
        .ok_or(Error::DataDirectoryUnavailable)
}

/// Capabilities reflect implemented adapters, not the prototype's feature list.
pub fn capabilities() -> Capabilities {
    Capabilities {
        local_inventory: cfg!(any(
            target_os = "linux",
            target_os = "windows",
            target_os = "macos"
        )),
        ra_identification: false,
        account_sync: false,
        emulator_launch: false,
        patching: false,
        creator_studio: false,
        offline_proxy: false,
    }
}

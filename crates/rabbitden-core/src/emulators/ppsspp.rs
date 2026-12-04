use super::{SelectedFile, invalid};
use crate::{Result, fingerprint::fingerprint_reader};
use serde::Serialize;
use std::{
    io::{self, Cursor, Read},
    path::Path,
};
use zip::ZipArchive;

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod linux;
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub use linux::{PpssppPlayReceipt, PpssppSessionResult, play_ppsspp_homebrew};

const BUNDLE_LIMIT: u64 = 24 * 1024 * 1024;
const EXECUTABLE_LIMIT: u64 = 64 * 1024 * 1024;
const VERSION: &str = "v1.20.4";
const BUNDLE_SHA256: &str = "fbc9cd2f5131b159a92424e5c458c35ce43ba603cdded64dfc98e4bd4f17ff93";
const RELEASE_URL: &str = "https://github.com/hrydgard/ppsspp/releases/tag/v1.20.4";
const EXECUTABLE: &str = "PPSSPPWindows64.exe";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PpssppBuildProfile {
    pub version: &'static str,
    pub channel: &'static str,
    pub platform: &'static str,
    pub architecture: &'static str,
    pub release_url: &'static str,
    pub bundle_sha256: &'static str,
    pub executable_sha256: String,
}

/// Verify the Windows portable release and fingerprint its executable in memory.
pub fn inspect_ppsspp_portable(bundle: &Path) -> Result<PpssppBuildProfile> {
    let selected = SelectedFile::open(bundle, BUNDLE_LIMIT)?;
    let mut bytes = Vec::new();
    (&selected.file)
        .take(BUNDLE_LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| selected.io_error(error))?;
    let fingerprint =
        fingerprint_reader(bytes.as_slice(), Some(selected.metadata.len()), || Ok(()))
            .map_err(|error| selected.io_error(io::Error::other(error)))?;
    if fingerprint.sha256 != BUNDLE_SHA256 {
        return Err(invalid(
            "Choose the official PPSSPP 1.20.4 Windows x64 portable ZIP",
        ));
    }
    let mut archive = ZipArchive::new(Cursor::new(bytes))
        .map_err(|error| selected.io_error(io::Error::other(error)))?;
    let executable = archive
        .by_name(EXECUTABLE)
        .map_err(|error| selected.io_error(io::Error::other(error)))?;
    let size = executable.size();
    if !executable.is_file() || size > EXECUTABLE_LIMIT {
        return Err(invalid(
            "The qualified PPSSPP ZIP has an invalid executable",
        ));
    }
    let executable_sha256 = fingerprint_reader(executable, Some(size), || Ok(()))
        .map_err(|error| selected.io_error(io::Error::other(error)))?
        .sha256;
    selected.confirm()?;
    Ok(PpssppBuildProfile {
        version: VERSION,
        channel: "stable_portable",
        platform: "windows",
        architecture: "x86_64",
        release_url: RELEASE_URL,
        bundle_sha256: BUNDLE_SHA256,
        executable_sha256,
    })
}

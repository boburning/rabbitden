use super::{MAX_BINARY_BYTES, SelectedFile, invalid};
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
pub use linux::{play_managed_ppsspp_homebrew, play_ppsspp_homebrew};
#[cfg(all(windows, target_arch = "x86_64"))]
mod windows;
#[cfg(all(windows, target_arch = "x86_64"))]
pub use windows::play_ppsspp_homebrew;
#[cfg(all(any(target_os = "linux", windows), target_arch = "x86_64"))]
mod temporary;
#[cfg(all(any(target_os = "linux", windows), target_arch = "x86_64"))]
pub use temporary::{PpssppPlayReceipt, PpssppSessionResult};

const BUNDLE_LIMIT: u64 = 24 * 1024 * 1024;
const EXECUTABLE_LIMIT: u64 = 64 * 1024 * 1024;
const VERSION: &str = "v1.20.4";
const BUNDLE_SHA256: &str = "fbc9cd2f5131b159a92424e5c458c35ce43ba603cdded64dfc98e4bd4f17ff93";
const RELEASE_URL: &str = "https://github.com/hrydgard/ppsspp/releases/tag/v1.20.4";
const EXECUTABLE: &str = "PPSSPPWindows64.exe";
const APPIMAGE_SHA256: &str = "661c098e6b7f7610171a57b7c533ce8bba6f2312b71e76d61e850461973eba21";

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
    Ok(verified_portable(bundle)?.1)
}

type PortableArchive = ZipArchive<Cursor<Vec<u8>>>;

fn verified_portable(bundle: &Path) -> Result<(PortableArchive, PpssppBuildProfile)> {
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
    Ok((
        archive,
        PpssppBuildProfile {
            version: VERSION,
            channel: "stable_portable",
            platform: "windows",
            architecture: "x86_64",
            release_url: RELEASE_URL,
            bundle_sha256: BUNDLE_SHA256,
            executable_sha256,
        },
    ))
}

/// Verify the pinned Linux x86-64 AppImage without unpacking or running it.
pub fn inspect_ppsspp_appimage(path: &Path) -> Result<PpssppBuildProfile> {
    let selected = SelectedFile::open(path, MAX_BINARY_BYTES)?;
    let build = appimage_profile(selected.fingerprint()?)?;
    selected.confirm()?;
    Ok(build)
}

fn appimage_profile(sha256: String) -> Result<PpssppBuildProfile> {
    if sha256 != APPIMAGE_SHA256 {
        return Err(invalid(
            "Choose the official PPSSPP 1.20.4 Linux x64 AppImage",
        ));
    }
    Ok(PpssppBuildProfile {
        version: VERSION,
        channel: "stable_portable",
        platform: "linux",
        architecture: "x86_64",
        release_url: RELEASE_URL,
        bundle_sha256: APPIMAGE_SHA256,
        executable_sha256: sha256,
    })
}

#[cfg(test)]
mod tests {
    use super::inspect_ppsspp_appimage;
    use crate::Error;
    use std::fs;

    #[test]
    fn inspection_refuses_an_unqualified_appimage() {
        let workspace = tempfile::tempdir().unwrap();
        let path = workspace.path().join("PPSSPP.AppImage");
        fs::write(&path, b"Unqualified AppImage fixture").unwrap();
        assert!(matches!(
            inspect_ppsspp_appimage(&path),
            Err(Error::InvalidEmulatorInstallation(_))
        ));
    }
}

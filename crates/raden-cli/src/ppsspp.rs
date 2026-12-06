use rabbitden_core::{
    Error, Library, PpssppBuildProfile, PspHomebrewInspection, Result, inspect_ppsspp_appimage,
    inspect_ppsspp_portable,
};
use serde::Serialize;
use std::path::PathBuf;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PpssppInspection {
    build: PpssppBuildProfile,
    content: PspHomebrewInspection,
    #[serde(skip_serializing_if = "Option::is_none")]
    windows_launch_qualification: Option<&'static str>,
}

impl PpssppInspection {
    pub(super) fn print(&self) {
        if self.windows_launch_qualification.is_some() {
            println!("PPSSPP {} Windows x86-64 portable", self.build.version);
            println!("Release archive SHA-256 {}", self.build.bundle_sha256);
            println!("Executable SHA-256 {}", self.build.executable_sha256);
        } else {
            println!("PPSSPP {} Linux x86-64 AppImage", self.build.version);
            println!("AppImage SHA-256 {}", self.build.bundle_sha256);
        }
        println!(
            "PSP homebrew copy {} ({} bytes, SHA-256 {})",
            self.content.copy_id, self.content.size_bytes, self.content.sha256
        );
        if let Some(archive_sha256) = &self.content.archive_sha256 {
            println!("Input ZIP SHA-256 {archive_sha256}");
        }
        if self.windows_launch_qualification.is_some() {
            println!(
                "This release supports temporary Windows x64 play with an isolated memory stick."
            );
        }
    }
}

pub(super) async fn inspect(
    library: &Library,
    copy_id: &str,
    portable: Option<PathBuf>,
    appimage: Option<PathBuf>,
) -> Result<PpssppInspection> {
    let windows_launch_qualification = portable.is_some().then_some("temporary_isolated");
    let build = tokio::task::spawn_blocking(move || match (portable, appimage) {
        (Some(path), None) => inspect_ppsspp_portable(&path),
        (None, Some(path)) => inspect_ppsspp_appimage(&path),
        _ => Err(Error::InvalidEmulatorInstallation(
            "Choose one PPSSPP release file",
        )),
    })
    .await??;
    let content = library.inspect_psp_homebrew(copy_id).await?;
    Ok(PpssppInspection {
        build,
        content,
        windows_launch_qualification,
    })
}

#[cfg(all(any(target_os = "linux", windows), target_arch = "x86_64"))]
pub(super) async fn play(
    library: &Library,
    copy_id: &str,
    release: &std::path::Path,
    #[cfg_attr(target_os = "linux", allow(unused_variables))] channel: Option<
        rabbitden_core::Channel,
    >,
    json: bool,
) -> Result<u8> {
    use rabbitden_core::{PpssppSessionResult, play_ppsspp_homebrew};

    let cancelled = super::emulator_signals::interruptions().map_err(|source| Error::Io {
        path: release.to_owned(),
        source,
    })?;
    #[cfg(target_os = "linux")]
    let result = play_ppsspp_homebrew(library, copy_id, None, release, cancelled).await?;
    #[cfg(windows)]
    let result = play_ppsspp_homebrew(
        library,
        copy_id,
        None,
        release,
        channel.ok_or(Error::InvalidEmulatorInstallation(
            "Choose the Stable or Preview workspace for temporary Windows PPSSPP play",
        ))?,
        cancelled,
    )
    .await?;
    if json {
        super::emit_json(&result)?;
    } else {
        match &result {
            PpssppSessionResult::ProcessExited { receipt } => {
                if result.completed() {
                    println!("PPSSPP reported starting the selected PSP homebrew and exited.");
                } else {
                    eprintln!("RADen could not confirm a complete PPSSPP session.");
                }
                if let Some(code) = receipt.exit_code {
                    println!("PPSSPP exit code {code}.");
                }
                if let Some(message) = &receipt.cleanup_warning {
                    eprintln!("Could not finish cleaning the session files. {message}");
                }
            }
            PpssppSessionResult::Interrupted => eprintln!("The PPSSPP session was interrupted."),
        }
    }
    Ok(u8::from(!result.completed()))
}

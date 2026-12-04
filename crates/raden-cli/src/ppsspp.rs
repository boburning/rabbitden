use rabbitden_core::{
    Library, PpssppBuildProfile, PspHomebrewInspection, Result, inspect_ppsspp_portable,
};
use serde::Serialize;
use std::path::PathBuf;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PpssppInspection {
    build: PpssppBuildProfile,
    content: PspHomebrewInspection,
    windows_launch_qualification: &'static str,
}

impl PpssppInspection {
    pub(super) fn print(&self) {
        println!("PPSSPP {} Windows x86-64 portable", self.build.version);
        println!("Release archive SHA-256 {}", self.build.bundle_sha256);
        println!("Executable SHA-256 {}", self.build.executable_sha256);
        println!(
            "PSP homebrew copy {} ({} bytes, SHA-256 {})",
            self.content.copy_id, self.content.size_bytes, self.content.sha256
        );
        println!(
            "Windows launch qualification requires isolated memory-stick routing and control of emulator restarts."
        );
    }
}

pub(super) async fn inspect(
    library: &Library,
    copy_id: &str,
    portable: PathBuf,
) -> Result<PpssppInspection> {
    let build = tokio::task::spawn_blocking(move || inspect_ppsspp_portable(&portable)).await??;
    let content = library.inspect_psp_homebrew(copy_id).await?;
    Ok(PpssppInspection {
        build,
        content,
        windows_launch_qualification: "pending",
    })
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub(super) async fn play(
    library: &Library,
    copy_id: &str,
    appimage: &std::path::Path,
    json: bool,
) -> Result<u8> {
    use rabbitden_core::{Error, PpssppSessionResult, play_ppsspp_homebrew};

    let cancelled = super::emulator_signals::interruptions().map_err(|source| Error::Io {
        path: appimage.to_owned(),
        source,
    })?;
    let result = play_ppsspp_homebrew(library, copy_id, appimage, cancelled).await?;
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

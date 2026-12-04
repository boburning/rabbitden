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

use super::{
    appimage_profile,
    temporary::{
        BootEvidence, MAX_LOG_BYTES, PpssppSessionResult, SETTINGS, exited, stage_content,
    },
};
use crate::{
    Error, Library, Result,
    backup::file_error,
    emulators::{ActiveLinuxPlay, session_output::collect_exit, stage_emulator_binary},
};
use sandbox::{LocalDisplay, SANDBOX, start};
use std::{env, fs, os::unix::fs::PermissionsExt as _, path::Path};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

mod sandbox;

const CONTENT: &str = "/run/raden-game.pbp";
const PROGRAM: &str = "/run/raden-ppsspp.AppImage";
/// Keep the launch reserved until PPSSPP exits and its private workspace is released.
pub async fn play_managed_ppsspp_homebrew(
    library: &Library,
    copy_id: &str,
    expected_sha256: Option<&str>,
    appimage: &Path,
    active: &ActiveLinuxPlay,
) -> Result<Option<PpssppSessionResult>> {
    let Some(_reservation) = active.reserve() else {
        return Ok(None);
    };
    play_ppsspp_homebrew(
        library,
        copy_id,
        expected_sha256,
        appimage,
        active.cancelled(),
    )
    .await
    .map(Some)
}

/// Run the verified homebrew and pinned AppImage in a temporary Linux X11 session.
pub async fn play_ppsspp_homebrew(
    library: &Library,
    copy_id: &str,
    expected_sha256: Option<&str>,
    appimage: &Path,
    cancelled: impl Future<Output = ()>,
) -> Result<PpssppSessionResult> {
    let display = LocalDisplay::read()?;
    if !Path::new(SANDBOX).is_file() {
        return Err(Error::InvalidEmulatorInstallation(
            "Temporary PPSSPP play requires Bubblewrap",
        ));
    }
    let (selected, bytes) = library.read_psp_homebrew(copy_id, expected_sha256).await?;
    let appimage = appimage.to_owned();
    let (workspace, build, selected) = tokio::task::spawn_blocking(move || {
        let workspace = tempfile::Builder::new()
            .prefix("raden-ppsspp-")
            .permissions(fs::Permissions::from_mode(0o700))
            .tempdir()
            .map_err(|error| file_error(&env::temp_dir(), error))?;
        let program = workspace.path().join("PPSSPP.AppImage");
        let build = appimage_profile(stage_emulator_binary(&appimage, &program)?)?;
        stage_content(
            &workspace.path().join("game.pbp"),
            &bytes,
            &selected.content,
        )?;
        let state = workspace.path().join("state");
        let config = state.join("config/ppsspp/PSP/SYSTEM");
        for directory in [
            config.as_path(),
            &state.join("profile"),
            &state.join("data"),
            &state.join("cache"),
        ] {
            fs::create_dir_all(directory).map_err(|error| file_error(directory, error))?;
        }
        let settings = config.join("ppsspp.ini");
        fs::write(&settings, SETTINGS).map_err(|error| file_error(&settings, error))?;
        Ok::<_, Error>((workspace, build, selected))
    })
    .await??;
    tokio::pin!(cancelled);
    tokio::select! {
        biased;
        () = &mut cancelled => return Ok(PpssppSessionResult::Interrupted),
        () = std::future::ready(()) => {},
    }

    let mut child = start(&display, workspace.path())
        .spawn()
        .map_err(|error| file_error(Path::new(SANDBOX), error))?;
    let stderr = child.stderr.take().ok_or_else(|| {
        file_error(
            Path::new(SANDBOX),
            std::io::Error::other("Missing PPSSPP output"),
        )
    })?;
    let mut control = child.stdin.take().ok_or_else(|| {
        file_error(
            Path::new(SANDBOX),
            std::io::Error::other("Missing PPSSPP control pipe"),
        )
    })?;
    let mut readiness = child.stdout.take().ok_or_else(|| {
        file_error(
            Path::new(SANDBOX),
            std::io::Error::other("Missing PPSSPP setup pipe"),
        )
    })?;
    let mut log = Vec::new();
    let sandbox_error = |error| file_error(Path::new(SANDBOX), error);
    let outcome = tokio::select! {
        biased;
        () = &mut cancelled => {
            // Closing the pipe also stops a sandbox that has not finished setup.
            drop(control);
            child.wait().await.map_err(|error| file_error(Path::new(SANDBOX), error))?;
            return Ok(PpssppSessionResult::Interrupted);
        }
        outcome = async {
            let mut marker = [0; b"ready\n".len()];
            readiness.read_exact(&mut marker).await.map_err(sandbox_error)?;
            if &marker != b"ready\n" {
                return Err(sandbox_error(std::io::Error::other("PPSSPP sandbox setup did not confirm readiness")));
            }
            let (launch, source) = library.guard_psp_homebrew_launch(&selected).await?;
            source.recheck_for_launch()?;
            control.write_all(b"play\n").await.map_err(sandbox_error)?;
            drop((source, launch));
            collect_exit(child.wait(), stderr, &mut log, MAX_LOG_BYTES, |_: &[u8]| {}).await.map_err(sandbox_error)
        } => outcome,
    };
    let (exit, output_complete) = match outcome {
        Ok(result) => result,
        Err(error) => {
            drop(control);
            let _ = child.kill().await;
            return Err(error);
        }
    };
    let cleanup_warning = workspace.close().err().map(|error| error.to_string());
    Ok(exited(
        build,
        selected.content,
        exit,
        BootEvidence {
            log: &log,
            complete: output_complete,
            expected_path: CONTENT,
            source_file: "UI/EmuScreen.cpp",
        },
        cleanup_warning,
    ))
}

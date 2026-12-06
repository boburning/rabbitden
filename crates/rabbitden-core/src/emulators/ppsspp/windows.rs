use super::{
    EXECUTABLE, PortableArchive, PpssppBuildProfile, invalid,
    temporary::{
        BootEvidence, MAX_LOG_BYTES, PpssppSessionResult, SETTINGS, exited, stage_content,
    },
    verified_portable,
};
use crate::{
    Channel, Library, PspHomebrewInspection, Result,
    backup::file_error,
    emulators::windows_workspace::{SessionWorkspace, WorkspaceKind},
    fingerprint::fingerprint_reader,
    paths::open_no_follow,
};
use rabbitden_windows_process::SessionProcess;
use std::{
    collections::BTreeMap,
    env,
    ffi::{OsStr, OsString},
    fs::{self, OpenOptions},
    io::{self, Read as _},
    path::{Component, Path, PathBuf, Prefix},
};

const EXPLICIT_CACHE_NAMESPACE: &str = "RAbbitDen-PPSSPP";
const MAX_UNPACKED_BYTES: u64 = 64 * 1024 * 1024;
const MAX_ARCHIVE_ENTRIES: usize = 256;
const GAME: &str = "EBOOT.PBP";
const SETTINGS_FILE: &str = "ppsspp.ini";
const CONTROLS_FILE: &str = "controls.ini";
const LOG: &str = "ppsspp.log";

/// Run the verified homebrew and pinned portable release in a private Windows session.
pub async fn play_ppsspp_homebrew(
    library: &Library,
    copy_id: &str,
    expected_sha256: Option<&str>,
    bundle: &Path,
    channel: Option<Channel>,
    cancelled: impl Future<Output = ()>,
) -> Result<PpssppSessionResult> {
    let (content, bytes) = library.read_psp_homebrew(copy_id, expected_sha256).await?;
    let bundle = bundle.to_owned();
    let database = library.database_path().to_owned();
    let (workspace, build, content) = tokio::task::spawn_blocking(move || {
        let (archive, build) = verified_portable(&bundle)?;
        let cache =
            crate::channel::hold_emulator_cache(channel, &database, EXPLICIT_CACHE_NAMESPACE)?;
        let cache_path = cache.path.clone();
        let mut workspace = SessionWorkspace::new(cache, WorkspaceKind::Ppsspp(channel))
            .map_err(|error| file_error(&cache_path, error))?;
        prepare(&mut workspace, archive, &build, &content, &bytes)?;
        Ok::<_, crate::Error>((workspace, build, content))
    })
    .await??;

    let directory = local_win32_path(workspace.path()).ok_or_else(|| {
        invalid("PPSSPP needs a private session directory on a local Windows drive")
    })?;
    let game = directory.join(GAME);
    let expected_path = utf8(&game)?.replace('\\', "/");
    tokio::pin!(cancelled);
    let (launch, source) = tokio::select! {
        biased;
        () = &mut cancelled => return Ok(PpssppSessionResult::Interrupted),
        guard = library.guard_psp_homebrew_launch(&content) => guard?,
    };
    source.recheck().map_err(|_| crate::Error::LibraryChanged)?;
    let process = start(&workspace, &directory, &game)?;
    drop((source, launch));
    let waiter = process.waiter();
    let mut wait = tokio::task::spawn_blocking(move || waiter.wait());
    let exit = tokio::select! {
        biased;
        () = &mut cancelled => {
            process.terminate().map_err(|error| file_error(&directory, error))?;
            wait.await?.map_err(|error| file_error(&directory, error))?;
            return Ok(PpssppSessionResult::Interrupted);
        }
        outcome = &mut wait => outcome?.map_err(|error| file_error(&directory, error))?,
    };
    drop(process);
    let (log, complete) = read_log(&directory.join(LOG))?;
    let cleanup_warning = workspace.close().err().map(|error| error.to_string());
    Ok(exited(
        build,
        content,
        exit,
        BootEvidence {
            log: &log,
            complete,
            expected_path: &expected_path,
            source_file: r"UI\EmuScreen.cpp",
        },
        cleanup_warning,
    ))
}

fn prepare(
    workspace: &mut SessionWorkspace,
    archive: PortableArchive,
    build: &PpssppBuildProfile,
    content: &PspHomebrewInspection,
    bytes: &[u8],
) -> Result<()> {
    workspace
        .initialize_ppsspp_profile()
        .map_err(|error| file_error(workspace.path(), error))?;
    let directory = workspace.path();
    expand(archive, directory)?;
    let executable = directory.join(EXECUTABLE);
    let staged = open_no_follow(&executable).map_err(|error| file_error(&executable, error))?;
    let fingerprint = fingerprint_reader(staged, None, || Ok(()))
        .map_err(|error| file_error(&executable, io::Error::other(error)))?;
    if fingerprint.sha256 != build.executable_sha256 {
        return Err(invalid("The staged PPSSPP executable changed"));
    }
    stage_content(&directory.join(GAME), bytes, content)?;
    let memstick = directory.join("memstick");
    fs::create_dir(&memstick).map_err(|error| file_error(&memstick, error))?;
    let settings = directory.join(SETTINGS_FILE);
    fs::write(&settings, SETTINGS).map_err(|error| file_error(&settings, error))?;
    let controls = directory.join(CONTROLS_FILE);
    fs::write(&controls, "[ControlMapping]\n").map_err(|error| file_error(&controls, error))
}

fn expand(mut archive: PortableArchive, directory: &Path) -> Result<()> {
    let invalid_archive = || invalid("The PPSSPP portable archive contains unexpected files");
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(invalid_archive());
    }
    let mut remaining = MAX_UNPACKED_BYTES;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|_| invalid_archive())?;
        let path = entry.enclosed_name().ok_or_else(invalid_archive)?;
        if matches!(path.to_str(), Some("DebugLog.bat" | "InfoLog.bat")) {
            continue;
        }
        if entry.is_symlink() || (path != Path::new(EXECUTABLE) && !path.starts_with("assets")) {
            return Err(invalid_archive());
        }
        let output = directory.join(path);
        if entry.is_dir() {
            fs::create_dir_all(&output).map_err(|error| file_error(&output, error))?;
            continue;
        }
        let size = entry.size();
        remaining = remaining.checked_sub(size).ok_or_else(invalid_archive)?;
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent).map_err(|error| file_error(parent, error))?;
        }
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&output)
            .map_err(|error| file_error(&output, error))?;
        if io::copy(&mut (&mut entry).take(size + 1), &mut file)
            .map_err(|error| file_error(&output, error))?
            != size
        {
            return Err(invalid_archive());
        }
    }
    Ok(())
}

fn start(workspace: &SessionWorkspace, directory: &Path, game: &Path) -> Result<SessionProcess> {
    let executable = directory.join(EXECUTABLE);
    let arguments = format!(
        "\"{}\" --windowed --graphics=software --escape-exit --config=\"{}\" --controlconfig=\"{}\" --log=\"{}\" \"{}\"",
        utf8(&executable)?,
        utf8(&directory.join(SETTINGS_FILE))?,
        utf8(&directory.join(CONTROLS_FILE))?,
        utf8(&directory.join(LOG))?,
        utf8(game)?,
    );
    let container = workspace
        .ppsspp_profile()
        .map_err(|error| file_error(directory, error))?;
    SessionProcess::spawn_isolated(
        &executable,
        directory,
        OsStr::new(&arguments),
        &child_environment(directory)?,
        &container,
    )
    .map_err(|error| file_error(&executable, error))
}

fn child_environment(directory: &Path) -> Result<BTreeMap<&'static str, OsString>> {
    let system_root = env::var_os("SYSTEMROOT")
        .ok_or_else(|| invalid("Windows did not provide its system directory"))?;
    let system_path = Path::new(&system_root).join("System32").into_os_string();
    let mut variables = BTreeMap::from([("PATH", system_path), ("SYSTEMROOT", system_root)]);
    for key in ["WINDIR", "SYSTEMDRIVE"] {
        if let Some(value) = env::var_os(key) {
            variables.insert(key, value);
        }
    }
    for key in [
        "HOME",
        "USERPROFILE",
        "APPDATA",
        "LOCALAPPDATA",
        "TMP",
        "TEMP",
    ] {
        variables.insert(key, directory.as_os_str().to_owned());
    }
    Ok(variables)
}

fn local_win32_path(path: &Path) -> Option<PathBuf> {
    let mut components = path.components();
    let Component::Prefix(prefix) = components.next()? else {
        return None;
    };
    let (Prefix::VerbatimDisk(drive) | Prefix::Disk(drive)) = prefix.kind() else {
        return None;
    };
    if components.next()? != Component::RootDir {
        return None;
    }
    Some(PathBuf::from(format!("{}:\\", char::from(drive))).join(components.as_path()))
}

fn utf8(path: &Path) -> Result<&str> {
    path.to_str()
        .ok_or_else(|| invalid("PPSSPP needs a session directory with a Unicode path"))
}

fn read_log(path: &Path) -> Result<(Vec<u8>, bool)> {
    let file = match open_no_follow(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok((Vec::new(), false)),
        Err(error) => return Err(file_error(path, error)),
    };
    if !file
        .metadata()
        .map_err(|error| file_error(path, error))?
        .is_file()
    {
        return Ok((Vec::new(), false));
    }
    let mut bytes = Vec::new();
    file.take((MAX_LOG_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|error| file_error(path, error))?;
    let complete = bytes.len() <= MAX_LOG_BYTES;
    Ok((bytes, complete))
}

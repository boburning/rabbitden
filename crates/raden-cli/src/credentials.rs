use rabbitden_core::{
    Error, LibraryLocation, RaCredentialStatus, Result,
    ra_credentials::{RaCredentialStore, WEB_API_KEY_MAX_BYTES},
};
use std::io::{self, IsTerminal, Read};
use zeroize::Zeroizing;

#[derive(clap::Subcommand)]
pub(super) enum Command {
    /// Report whether the selected local credential slot contains a key.
    Status,
    /// Save a Web API key in the OS credential store.
    StoreKey {
        /// Read one key from a pipe without putting it in command arguments.
        #[arg(long)]
        stdin: bool,
    },
    /// Remove the selected local credential.
    RemoveKey,
}

pub(super) async fn run(command: &Command, location: &LibraryLocation, json: bool) -> Result<u8> {
    let store = RaCredentialStore::for_workspace(location)?;
    let status = match command {
        Command::Status => store.status().await?,
        Command::StoreKey { stdin } => store.store_web_api_key(read_key(*stdin)?).await?,
        Command::RemoveKey => store.remove_web_api_key().await?,
    };
    if json {
        super::emit_json(&status)?;
    } else {
        match status {
            RaCredentialStatus::Stored => {
                println!("A RetroAchievements Web API key is stored locally.")
            }
            RaCredentialStatus::Absent => {
                println!("No RetroAchievements Web API key is stored locally.")
            }
        }
    }
    Ok(0)
}

fn read_key(from_stdin: bool) -> Result<Zeroizing<Vec<u8>>> {
    if !from_stdin {
        return rpassword::prompt_password("RetroAchievements Web API key: ")
            .map(|key| Zeroizing::new(key.into_bytes()))
            .map_err(|_| {
                Error::InvalidCredentialInput("Could not read the key from a secure terminal")
            });
    }

    let stdin = io::stdin();
    if stdin.is_terminal() {
        return Err(Error::InvalidCredentialInput(
            "Use the hidden terminal prompt or pipe the key to --stdin",
        ));
    }
    let mut key = Zeroizing::new(Vec::with_capacity(WEB_API_KEY_MAX_BYTES + 3));
    // Read the underlying pipe without using the process-wide buffered stdin reader.
    unbuffered_stdin(&stdin)
        .and_then(|input| {
            input
                .take((WEB_API_KEY_MAX_BYTES + 3) as u64)
                .read_to_end(&mut key)
        })
        .map_err(|_| Error::InvalidCredentialInput("Could not read the key from the pipe"))?;
    if key.last() == Some(&b'\n') {
        key.pop();
        if key.last() == Some(&b'\r') {
            key.pop();
        }
    }
    Ok(key)
}

#[cfg(unix)]
fn unbuffered_stdin(stdin: &io::Stdin) -> io::Result<std::fs::File> {
    use std::os::fd::AsFd;
    stdin.as_fd().try_clone_to_owned().map(std::fs::File::from)
}

#[cfg(windows)]
fn unbuffered_stdin(stdin: &io::Stdin) -> io::Result<std::fs::File> {
    use std::os::windows::io::AsHandle;
    stdin
        .as_handle()
        .try_clone_to_owned()
        .map(std::fs::File::from)
}

#[cfg(not(any(unix, windows)))]
fn unbuffered_stdin(_stdin: &io::Stdin) -> io::Result<std::fs::File> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Secure pipe input is unavailable",
    ))
}

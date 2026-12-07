use rabbitden_core::{
    Error, LibraryLocation, RaCredentialStatus, RaWebApi, Result,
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
    /// Report whether a sign-in for tracked RetroArch play is stored.
    TrackedStatus,
    /// Sign in once and store the token for tracked RetroArch play (ADR 0007).
    ///
    /// The password is sent once to RetroAchievements and never stored. The
    /// token is kept only when it belongs to the selected account.
    SetUpTracked {
        /// The RetroAchievements username to sign in with.
        #[arg(long)]
        username: String,
        /// Read the password from a pipe without putting it in command arguments.
        #[arg(long)]
        stdin: bool,
    },
    /// Remove the stored sign-in for tracked RetroArch play.
    RemoveTracked,
}

pub(super) async fn run(command: &Command, location: &LibraryLocation, json: bool) -> Result<u8> {
    let store = RaCredentialStore::for_workspace(location)?;
    let status = match command {
        Command::Status => store.status().await?,
        Command::StoreKey { stdin } => store.store_web_api_key(read_key(*stdin)?).await?,
        Command::RemoveKey => store.remove_web_api_key().await?,
        Command::TrackedStatus => {
            return tracked_output(store.tracked_retroarch_status().await?, json);
        }
        Command::RemoveTracked => {
            return tracked_output(store.remove_tracked_retroarch().await?, json);
        }
        Command::SetUpTracked { username, stdin } => {
            // Check the account before asking for the password.
            super::require_selected_account(&location.open().await?).await?;
            let password = read_secret(*stdin, Secret::Password)?;
            let setup = location
                .set_up_tracked_retroarch(&RaWebApi::default(), username, password)
                .await?;
            if json {
                super::emit_json(&setup)?;
            } else {
                println!(
                    "Stored the tracked RetroArch sign-in for the selected account {} ({}).",
                    setup.display_name, setup.account_ulid
                );
                println!("Your password was not stored.");
            }
            return Ok(0);
        }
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

fn tracked_output(status: RaCredentialStatus, json: bool) -> Result<u8> {
    if json {
        super::emit_json(&status)?;
    } else {
        match status {
            RaCredentialStatus::Stored => {
                println!("A sign-in for tracked RetroArch play is stored locally.")
            }
            RaCredentialStatus::Absent => {
                println!("No sign-in for tracked RetroArch play is stored locally.")
            }
        }
    }
    Ok(0)
}

#[derive(Clone, Copy)]
enum Secret {
    WebApiKey,
    Password,
}

impl Secret {
    fn prompt(self) -> &'static str {
        match self {
            Self::WebApiKey => "RetroAchievements Web API key: ",
            Self::Password => "RetroAchievements password: ",
        }
    }

    fn terminal_failure(self) -> &'static str {
        match self {
            Self::WebApiKey => "Could not read the key from a secure terminal",
            Self::Password => "Could not read the password from a secure terminal",
        }
    }

    fn pipe_hint(self) -> &'static str {
        match self {
            Self::WebApiKey => "Use the hidden terminal prompt or pipe the key to --stdin",
            Self::Password => "Use the hidden terminal prompt or pipe the password to --stdin",
        }
    }

    fn pipe_failure(self) -> &'static str {
        match self {
            Self::WebApiKey => "Could not read the key from the pipe",
            Self::Password => "Could not read the password from the pipe",
        }
    }
}

fn read_key(from_stdin: bool) -> Result<Zeroizing<Vec<u8>>> {
    read_secret(from_stdin, Secret::WebApiKey)
}

fn read_secret(from_stdin: bool, secret: Secret) -> Result<Zeroizing<Vec<u8>>> {
    if !from_stdin {
        return rpassword::prompt_password(secret.prompt())
            .map(|value| Zeroizing::new(value.into_bytes()))
            .map_err(|_| Error::InvalidCredentialInput(secret.terminal_failure()));
    }

    let stdin = io::stdin();
    if stdin.is_terminal() {
        return Err(Error::InvalidCredentialInput(secret.pipe_hint()));
    }
    let mut key = Zeroizing::new(Vec::with_capacity(WEB_API_KEY_MAX_BYTES + 3));
    // Read the underlying pipe without using the process-wide buffered stdin reader.
    unbuffered_stdin(&stdin)
        .and_then(|input| {
            input
                .take((WEB_API_KEY_MAX_BYTES + 3) as u64)
                .read_to_end(&mut key)
        })
        .map_err(|_| Error::InvalidCredentialInput(secret.pipe_failure()))?;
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

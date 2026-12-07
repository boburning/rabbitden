use rabbitden_core::{Error, LibraryLocation, RaWebApi, Result, RetroArchAccountStatus};
use zeroize::Zeroizing;

#[derive(clap::Subcommand)]
pub(super) enum Command {
    /// Show whether a RetroArch sign-in is saved for the selected profile.
    Status,
    /// Sign in through a hidden password prompt and bind the selected profile.
    Setup { username: String },
    /// Remove the locally saved RetroArch sign-in.
    Remove,
}

pub(super) async fn run(
    command: &Command,
    location: &LibraryLocation,
    api: &RaWebApi,
    json: bool,
) -> Result<u8> {
    let status = match command {
        Command::Status => location.retroarch_account_status().await?,
        Command::Setup { username } => {
            let password = rpassword::prompt_password("RetroAchievements password: ")
                .map(|password| Zeroizing::new(password.into_bytes()))
                .map_err(|_| {
                    Error::InvalidCredentialInput(
                        "Could not read the password from a secure terminal",
                    )
                })?;
            location
                .setup_retroarch_account(api, username, password)
                .await?
        }
        Command::Remove => location.remove_retroarch_account().await?,
    };
    if json {
        super::emit_json(&status)?;
    } else {
        println!(
            "{}",
            match status {
                RetroArchAccountStatus::Absent => "No RetroArch sign-in is saved locally.",
                RetroArchAccountStatus::SavedForSelectedAccount =>
                    "A RetroArch sign-in is saved for the selected profile.",
                RetroArchAccountStatus::SavedForAnotherAccount =>
                    "The saved RetroArch sign-in belongs to a profile other than the current selection.",
            }
        );
    }
    Ok(0)
}

use crate::{PlayModeArgument, emit_json, terminal_label};
use clap::{Args, ValueEnum};
use rabbitden_core::{
    ManualUnlockAchievementType, ManualUnlockCause, ManualUnlockDraft, ManualUnlockInput,
    MissingManualUnlockDetail, PlayMode, Result, prepare_manual_unlock_draft,
};
use std::num::NonZeroU32;

#[derive(Args)]
pub(crate) struct Request {
    achievement_id: NonZeroU32,
    #[arg(long, value_enum)]
    mode: Option<PlayModeArgument>,
    #[arg(long, value_enum)]
    cause: Option<CauseArgument>,
    #[arg(long, value_enum)]
    achievement_type: Option<AchievementTypeArgument>,
    /// Explain what happened, including any network issue.
    #[arg(long)]
    details: Option<String>,
    /// The existing RetroAchievements ticket for an achievement bug.
    #[arg(long)]
    ticket: Option<String>,
    /// An externally hosted proof link. Repeat to include more than one.
    #[arg(long)]
    proof: Vec<String>,
}

#[derive(Clone, Copy, ValueEnum)]
enum CauseArgument {
    BrokenAchievement,
    NetworkSync,
}

#[derive(Clone, Copy, ValueEnum)]
enum AchievementTypeArgument {
    Progression,
    Challenge,
    Other,
}

pub(crate) fn run(request: &Request, json: bool) -> Result<u8> {
    let draft = prepare_manual_unlock_draft(ManualUnlockInput {
        achievement_id: request.achievement_id,
        mode: request.mode.map(Into::into),
        cause: request.cause.map(|cause| match cause {
            CauseArgument::BrokenAchievement => ManualUnlockCause::BrokenAchievement,
            CauseArgument::NetworkSync => ManualUnlockCause::NetworkSync,
        }),
        achievement_type: request.achievement_type.map(|kind| match kind {
            AchievementTypeArgument::Progression => ManualUnlockAchievementType::Progression,
            AchievementTypeArgument::Challenge => ManualUnlockAchievementType::Challenge,
            AchievementTypeArgument::Other => ManualUnlockAchievementType::Other,
        }),
        details: request.details.as_deref(),
        ticket_url: request.ticket.as_deref(),
        proof_urls: &request.proof,
    });
    match draft {
        Ok(draft) => {
            if json {
                emit_json(&draft)?;
            } else {
                print_draft(&draft);
            }
            Ok(0)
        }
        Err(message) => {
            if json {
                emit_json(&serde_json::json!({
                    "error": {"code": "invalid_manual_unlock_draft", "message": message}
                }))?;
            } else {
                eprintln!("{message}");
            }
            Ok(1)
        }
    }
}

fn print_draft(draft: &ManualUnlockDraft) {
    println!("{} · draft", draft.title);
    println!(
        "Achievement {} · {}",
        draft.achievement_id, draft.achievement_url
    );
    if let Some(mode) = draft.mode {
        let mode = match mode {
            PlayMode::Casual => "Casual",
            PlayMode::Hardcore => "Hardcore",
        };
        println!("Requested mode · {mode}");
    }
    if let Some(cause) = draft.cause {
        let cause = match cause {
            ManualUnlockCause::BrokenAchievement => "Broken achievement",
            ManualUnlockCause::NetworkSync => "Network sync",
        };
        println!("Reported cause · {cause}");
    }
    if let Some(kind) = draft.achievement_type {
        let kind = match kind {
            ManualUnlockAchievementType::Progression => "Progression",
            ManualUnlockAchievementType::Challenge => "Challenge",
            ManualUnlockAchievementType::Other => "Other",
        };
        println!("Achievement type · {kind}");
    }
    if let Some(details) = &draft.details {
        println!("Player explanation");
        for line in details.lines() {
            println!("  | {}", terminal_label(line));
        }
    }
    if let Some(ticket) = &draft.ticket_url {
        println!("Ticket · {}", terminal_label(ticket));
    }
    if !draft.proof_urls.is_empty() {
        println!("Proof links");
        for proof in &draft.proof_urls {
            println!("{}", terminal_label(proof));
        }
    }
    if !draft.missing_details.is_empty() {
        println!("Details to add");
        for item in &draft.missing_details {
            use MissingManualUnlockDetail as Missing;
            let label = match item {
                Missing::RequestedMode => "Requested mode",
                Missing::Cause => "Reported cause",
                Missing::ProofLinks => "Proof links",
                Missing::BrokenAchievementTicket => "Existing ticket for the achievement bug",
                Missing::NetworkExplanation => "Explanation of the network sync issue",
            };
            println!("  {label}");
        }
    }
    println!("Official instructions · {}", draft.faq_url);
    println!("Website recipient · {}", draft.recipient_url);
}

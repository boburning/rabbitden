use crate::{emit_json, terminal_label};
use clap::Subcommand;
use rabbitden_core::{
    LibraryLocation, PracticePlan, PracticePlanSummary, Result, SaveHistoryCopyState, display_path,
};
use std::path::PathBuf;

#[derive(Subcommand)]
pub(crate) enum Request {
    /// Keep a Casual draft tied to a saved snapshot.
    Create { snapshot_id: String, title: String },
    /// Browse the private practice plans.
    List {
        /// Continue from the next-after ID on the previous page.
        #[arg(long)]
        after: Option<String>,
    },
    /// Review the original snapshot and its copy's saved inventory state.
    Show { plan_id: String },
    /// Append an attempt with notes from a local UTF-8 text file.
    Record { plan_id: String, notes: PathBuf },
    /// Read attempts for one plan in recording order.
    Attempts {
        plan_id: String,
        /// Continue from the next-after attempt on the previous page.
        #[arg(long, value_parser = clap::value_parser!(i64).range(1..))]
        after: Option<i64>,
    },
}

pub(crate) async fn run(location: &LibraryLocation, command: &Request, json: bool) -> Result<u8> {
    match command {
        Request::Create { snapshot_id, title } => {
            print_detail(
                &location.create_practice_plan(snapshot_id, title).await?,
                json,
            )?;
        }
        Request::List { after } => {
            let page = location.practice_plans(after.as_deref()).await?;
            if json {
                emit_json(&page)?;
            } else {
                if page.plans.is_empty() {
                    println!("No practice plans on this page.");
                }
                for plan in &page.plans {
                    print_plan(plan);
                }
                if let Some(next) = page.next_after_id {
                    println!("More plans with --after {next}");
                }
            }
        }
        Request::Show { plan_id } => {
            print_detail(&location.practice_plan(plan_id).await?, json)?;
        }
        Request::Record { plan_id, notes } => {
            let attempt = location.append_practice_attempt(plan_id, notes).await?;
            if json {
                emit_json(&attempt)?;
            } else {
                println!("Recorded practice attempt {}.", attempt.attempt);
            }
        }
        Request::Attempts { plan_id, after } => {
            let page = location.practice_attempts(plan_id, *after).await?;
            if json {
                emit_json(&page)?;
            } else {
                if page.attempts.is_empty() {
                    println!("No practice attempts on this page.");
                }
                for attempt in &page.attempts {
                    println!("Attempt {} · {}", attempt.attempt, attempt.recorded_at);
                    for line in attempt.notes.lines() {
                        println!("  {}", terminal_label(line));
                    }
                }
                if let Some(next) = page.next_after_attempt {
                    println!("More attempts with --after {next}");
                }
            }
        }
    }
    Ok(0)
}

fn print_plan(plan: &PracticePlanSummary) {
    println!("{} · {}", plan.id, terminal_label(&plan.title));
}

fn print_detail(plan: &PracticePlan, json: bool) -> Result<()> {
    if json {
        return emit_json(plan);
    }
    print_plan(&plan.plan);
    println!("Planned mode · Casual");
    println!("Original snapshot · {}", plan.original_snapshot.id);
    println!("Original copy · {}", plan.original_snapshot.copy_id);
    println!(
        "Saved copy SHA-256 · {}",
        plan.original_snapshot.copy_sha256
    );
    println!(
        "{}",
        match plan.scanned_copy_state {
            SaveHistoryCopyState::Current => "Latest scan matches the original copy version.",
            SaveHistoryCopyState::EarlierVersion => "Latest scan has a different copy version.",
            SaveHistoryCopyState::Missing => "Latest scan reported the original copy missing.",
            SaveHistoryCopyState::Unavailable =>
                "Original copy is unavailable in the saved inventory.",
        },
    );
    if let Some(path) = &plan.scanned_original_path {
        println!("Scanned path · {}", terminal_label(&display_path(path)));
    }
    Ok(())
}

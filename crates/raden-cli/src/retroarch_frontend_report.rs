use crate::{emit_json, terminal_label};
use clap::Args;
use rabbitden_core::{LibraryLocation, Result, RetroArchFrontendReportInput};
use std::path::PathBuf;

#[derive(Args)]
pub(crate) struct Request {
    /// RetroArch version or commit shown in System Information.
    #[arg(long)]
    version: String,
    /// Platform and OS where you reproduced the problem.
    #[arg(long)]
    platform: String,
    /// UTF-8 file describing the observed behavior.
    #[arg(long)]
    description: PathBuf,
    /// UTF-8 file with steps that reproduce the problem.
    #[arg(long)]
    steps: PathBuf,
    /// Optional UTF-8 file describing the expected behavior.
    #[arg(long)]
    expected: Option<PathBuf>,
    /// Include earlier verified play for this Library copy when available.
    #[arg(long)]
    copy_id: Option<String>,
}

pub(crate) async fn run(location: &LibraryLocation, request: &Request, json: bool) -> Result<u8> {
    let report = location
        .draft_retroarch_frontend_report(RetroArchFrontendReportInput {
            copy_id: request.copy_id.clone(),
            version: request.version.clone(),
            platform: request.platform.clone(),
            description: request.description.clone(),
            steps: request.steps.clone(),
            expected: request.expected.clone(),
        })
        .await?;
    if json {
        emit_json(&report)?;
    } else {
        for line in report.text.lines() {
            println!("{}", terminal_label(line));
        }
        println!("\nSearch existing RetroArch issues {}", report.issue_search);
        println!("RetroArch log guide {}", report.log_guide);
        println!("RetroArch issue form {}", report.bug_form);
    }
    Ok(0)
}

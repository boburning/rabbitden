use super::RetroArchSupportContext;
use crate::{
    Error, LibraryLocation, Result,
    store::{notification_profiles::is_hidden_character, private_notes::read_notes_file},
};
use serde::Serialize;
use std::path::{Path, PathBuf};

const BUG_FORM: &str =
    "https://github.com/libretro/RetroArch/issues/new?template=01-bug-report.yml";
const ISSUE_SEARCH: &str = "https://github.com/libretro/RetroArch/issues";
const LOG_GUIDE: &str = "https://docs.libretro.com/guides/generating-retroarch-logs/";
const FORM_SOURCE: &str = "https://github.com/libretro/RetroArch/blob/7e00668181a14c7d09ac40c97bf09df33b7b72c8/.github/ISSUE_TEMPLATE/01-bug-report.yml";

pub struct RetroArchFrontendReportInput {
    pub copy_id: Option<String>,
    pub version: String,
    pub platform: String,
    pub description: PathBuf,
    pub steps: PathBuf,
    pub expected: Option<PathBuf>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RetroArchFrontendReport {
    pub bug_form: &'static str,
    pub issue_search: &'static str,
    pub log_guide: &'static str,
    pub form_source: &'static str,
    pub historical_play: Option<RetroArchSupportContext>,
    pub text: String,
}

impl LibraryLocation {
    /// Prepare a local draft for the official RetroArch frontend issue form.
    pub async fn draft_retroarch_frontend_report(
        &self,
        input: RetroArchFrontendReportInput,
    ) -> Result<RetroArchFrontendReport> {
        let version = report_field(&input.version)?;
        let platform = report_field(&input.platform)?;
        let historical_play = match input.copy_id {
            Some(copy_id) => Some(self.retroarch_support_context(copy_id.trim()).await?),
            None => None,
        };
        let text = tokio::task::spawn_blocking(move || {
            let mut text = String::from("RetroArch frontend issue draft\n");
            let description = report_text(&input.description)?;
            let steps = report_text(&input.steps)?;
            append_section(&mut text, "Description", &description);
            append_section(&mut text, "Steps to reproduce the bug", &steps);
            if let Some(expected) = input.expected {
                append_section(&mut text, "Expected behavior", &report_text(&expected)?);
            }
            append_section(&mut text, "Version/Commit", &version);
            append_section(&mut text, "Platform & operating system", &platform);
            append_section(&mut text, "Present in the nightly version", "I don't know");
            Ok::<_, Error>(text)
        })
        .await??;

        let mut report = RetroArchFrontendReport {
            bug_form: BUG_FORM,
            issue_search: ISSUE_SEARCH,
            log_guide: LOG_GUIDE,
            form_source: FORM_SOURCE,
            historical_play,
            text,
        };
        match &report.historical_play {
            Some(RetroArchSupportContext::ObservedPlay {
                started_at,
                source_url,
                ra_hash,
                ..
            }) => {
                append_section(
                    &mut report.text,
                    "Earlier local play",
                    &format!(
                        "Verified play began at {started_at}. This is historical context.\nPublic listing: {source_url}\nRetroAchievements hash: {ra_hash}"
                    ),
                );
            }
            Some(RetroArchSupportContext::NoSavedPlay) => {
                append_section(
                    &mut report.text,
                    "Earlier local play",
                    "No verified play was found for the supplied copy.",
                );
            }
            None => {
                append_section(
                    &mut report.text,
                    "Earlier local play",
                    "No library copy selected.",
                );
            }
        }
        Ok(report)
    }
}

fn report_field(text: &str) -> Result<String> {
    let text = text.trim_matches(' ');
    if text.trim().is_empty()
        || text.chars().count() > 160
        || text
            .chars()
            .any(|ch| is_hidden_character(ch) || matches!(ch, '\u{2028}' | '\u{2029}'))
    {
        return Err(Error::InvalidStoredValue(
            "Supply a visible version and platform, each at most 160 characters".into(),
        ));
    }
    Ok(text.to_owned())
}

fn report_text(path: &Path) -> Result<String> {
    let text = read_notes_file(
        path,
        "Each report section accepts up to 64 KiB",
        |message| Error::InvalidStoredValue(message.into()),
    )?
    .replace("\r\n", "\n");
    if text.trim().is_empty()
        || text
            .chars()
            .any(|ch| !matches!(ch, '\n' | '\t') && is_hidden_character(ch))
    {
        return Err(Error::InvalidStoredValue(
            "Choose nonempty visible text for each supplied report section".into(),
        ));
    }
    Ok(text)
}

fn append_section(text: &mut String, heading: &str, body: &str) {
    text.push('\n');
    text.push_str(heading);
    text.push('\n');
    for line in body.lines() {
        text.push_str("  ");
        text.push_str(line);
        text.push('\n');
    }
}

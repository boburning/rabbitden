use super::{
    DiscManifest, DiscManifestKind, DiscMemberVerification, DiscReference, MAX_MEMBERS,
    relative_target,
};
use crate::{Library, Result};
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscCueReview {
    pub copy_id: String,
    pub sha256: String,
    pub files: Vec<DiscCueFile>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscCueFile {
    pub line_number: usize,
    pub relative_path: Option<String>,
    pub file_type: String,
    pub reference: DiscReference,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verification: Option<DiscMemberVerification>,
}

struct CueFile {
    line_number: usize,
    relative_path: Option<String>,
    file_type: String,
}

impl CueFile {
    fn supported(&self) -> bool {
        matches!(
            self.file_type.as_str(),
            "BINARY" | "MOTOROLA" | "WAVE" | "AIFF" | "MP3"
        )
    }
}

impl Library {
    /// Review FILE declarations in a scanned CUE sheet, optionally checking the indexed bytes.
    pub async fn inspect_disc_cue(
        &self,
        copy_id: &str,
        verify_files: bool,
    ) -> Result<DiscCueReview> {
        let (manifest, bytes) = self
            .read_disc_manifest(copy_id, DiscManifestKind::Cue)
            .await?;
        self.review_disc_cue(copy_id, &manifest, &bytes, verify_files)
            .await
    }

    pub(super) async fn review_disc_cue(
        &self,
        copy_id: &str,
        manifest: &DiscManifest,
        bytes: &[u8],
        verify_files: bool,
    ) -> Result<DiscCueReview> {
        let files = parse_files(bytes, Path::new(&manifest.source.relative_path))?;
        let paths = files
            .iter()
            .filter(|file| file.supported())
            .filter_map(|file| file.relative_path.as_deref())
            .collect::<Vec<_>>();
        let index = self
            .disc_file_index(copy_id, manifest, &paths, verify_files)
            .await?;
        let files = files
            .into_iter()
            .map(|file| {
                let target = file.relative_path.as_deref();
                let supported = file.supported();
                DiscCueFile {
                    line_number: file.line_number,
                    reference: index.reference(target, supported),
                    verification: index.verification(target, supported),
                    file_type: file.file_type,
                    relative_path: file.relative_path,
                }
            })
            .collect();
        Ok(DiscCueReview {
            copy_id: copy_id.into(),
            sha256: manifest.source.sha256.clone(),
            files,
        })
    }
}

fn parse_files(bytes: &[u8], path: &Path) -> Result<Vec<CueFile>> {
    let kind = DiscManifestKind::Cue;
    let text =
        std::str::from_utf8(bytes).map_err(|_| kind.error("Save the CUE sheet as UTF-8 text"))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let parent = path.parent().ok_or_else(|| kind.changed())?;
    let mut files = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim_start();
        let command_end = line.find(char::is_whitespace).unwrap_or(line.len());
        let (command, arguments) = line.split_at(command_end);
        if !command.eq_ignore_ascii_case("FILE") {
            continue;
        }
        if files.len() == MAX_MEMBERS {
            return Err(kind.error("List at most 64 FILE declarations in the CUE sheet"));
        }
        let (name, file_type) = parse_file_arguments(arguments.trim_start())
            .ok_or_else(|| kind.error("Correct the FILE declaration in the CUE sheet"))?;
        files.push(CueFile {
            line_number: index + 1,
            relative_path: relative_target(parent, &name.replace('\\', "/")),
            file_type: file_type.to_ascii_uppercase(),
        });
    }
    if files.is_empty() {
        return Err(kind.error("List at least one FILE declaration in the CUE sheet"));
    }
    Ok(files)
}

fn parse_file_arguments(arguments: &str) -> Option<(&str, &str)> {
    let (name, remainder) = if let Some(quoted) = arguments.strip_prefix('"') {
        quoted.split_once('"')?
    } else {
        arguments.split_at(arguments.find(char::is_whitespace)?)
    };
    if name.is_empty() || name.contains('"') || !remainder.starts_with(char::is_whitespace) {
        return None;
    }
    let file_type = remainder.trim();
    (!file_type.is_empty() && !file_type.contains(char::is_whitespace)).then_some((name, file_type))
}

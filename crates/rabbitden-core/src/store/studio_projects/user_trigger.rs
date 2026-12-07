use super::trigger::{StudioTriggerStatus, check_trigger, read_trigger};
use crate::{
    Error, Result,
    backup::{StagedOutput, available_destination, file_error},
    paths::open_no_follow,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    num::NonZeroU32,
    ops::Range,
    path::Path,
};

const MAX_SOURCE_BYTES: u64 = 1024 * 1024;
const FORMAT_REVISION: &str = "7463e3d4b134265a0201ac379dbca05402b3d524";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioUserTriggerReview {
    pub format_revision: &'static str,
    pub engine_version: &'static str,
    pub line: NonZeroU32,
    pub achievement_id: NonZeroU32,
    pub subset_id: Option<NonZeroU32>,
    pub original_trigger: String,
    pub replacement_trigger: String,
    pub source_sha256: String,
    pub output_sha256: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioUserTriggerExport {
    pub output: String,
    pub review: StudioUserTriggerReview,
    pub directory_sync_error: Option<String>,
}

/// Read a single numbered User.txt record and fingerprint a proposed trigger-only change.
pub async fn review_studio_user_trigger(
    source: &Path,
    line: NonZeroU32,
    replacement: &Path,
) -> Result<StudioUserTriggerReview> {
    let source = source.to_owned();
    let replacement = replacement.to_owned();
    tokio::task::spawn_blocking(move || {
        prepare_edit(&source, line, &replacement).map(|(review, _)| review)
    })
    .await?
}

/// Rebuild an exact reviewed edit and publish the result to an unused filename.
pub async fn export_studio_user_trigger(
    source: &Path,
    line: NonZeroU32,
    replacement: &Path,
    destination: &Path,
    source_sha256: &str,
    output_sha256: &str,
) -> Result<StudioUserTriggerExport> {
    let source = source.to_owned();
    let replacement = replacement.to_owned();
    let destination = destination.to_owned();
    let source_sha256 = source_sha256.to_owned();
    let output_sha256 = output_sha256.to_owned();
    tokio::task::spawn_blocking(move || {
        let (review, document) = prepare_edit(&source, line, &replacement)?;
        if review.source_sha256 != source_sha256 || review.output_sha256 != output_sha256 {
            return Err(invalid(
                "The source or edited bytes changed. Review the trigger again",
            ));
        }
        let output = available_destination(&destination)?;
        let output_text = output
            .to_str()
            .ok_or_else(|| Error::UnsupportedPath(output.clone()))?
            .to_owned();
        let parent = output
            .parent()
            .ok_or_else(|| invalid("Choose an existing folder for the edited copy"))?;
        let staged = StagedOutput::new(parent)?;
        staged
            .file()
            .write_all(document.as_bytes())
            .map_err(|error| file_error(staged.path(), error))?;
        let directory_sync_error = staged
            .publish_with_directory_sync(&output)?
            .map(|error| error.to_string());
        Ok(StudioUserTriggerExport {
            output: output_text,
            review,
            directory_sync_error,
        })
    })
    .await?
}

fn prepare_edit(
    source: &Path,
    line: NonZeroU32,
    replacement: &Path,
) -> Result<(StudioUserTriggerReview, String)> {
    let mut document = read_document(source)?;
    let (key, range) = selected_trigger(&document, line)?;
    let original = &document[range.clone()];
    if matches!(
        check_trigger(original)?.status,
        StudioTriggerStatus::SyntaxError { .. }
    ) {
        return Err(invalid(
            "The selected row does not contain a supported original trigger",
        ));
    }
    let replacement = read_trigger(replacement)?;
    if replacement.bytes().any(|byte| matches!(byte, b'"' | b'\\')) {
        return Err(invalid(
            "Choose a replacement that fits a plain quoted trigger field",
        ));
    }
    let check = check_trigger(&replacement)?;
    if !matches!(check.status, StudioTriggerStatus::Valid) {
        return Err(invalid(
            "Run validate-trigger on the replacement and resolve its findings before review",
        ));
    }
    if original == replacement {
        return Err(invalid(
            "Choose a replacement trigger different from the selected trigger",
        ));
    }
    if (document.len() - range.len() + replacement.len()) as u64 > MAX_SOURCE_BYTES {
        return Err(invalid("The edited User.txt copy would exceed 1 MiB"));
    }
    let original_trigger = original.to_owned();
    let source_sha256 = hex::encode(Sha256::digest(document.as_bytes()));
    document.replace_range(range, &replacement);
    let output_sha256 = hex::encode(Sha256::digest(document.as_bytes()));
    Ok((
        StudioUserTriggerReview {
            format_revision: FORMAT_REVISION,
            engine_version: check.engine_version,
            line,
            achievement_id: key.achievement_id,
            subset_id: key.subset_id,
            original_trigger,
            replacement_trigger: replacement,
            source_sha256,
            output_sha256,
        },
        document,
    ))
}

fn read_document(path: &Path) -> Result<String> {
    let resolved = std::fs::canonicalize(path).map_err(|error| file_error(path, error))?;
    let file = open_no_follow(&resolved).map_err(|error| file_error(path, error))?;
    if !file
        .metadata()
        .map_err(|error| file_error(path, error))?
        .is_file()
    {
        return Err(invalid("Choose a regular UTF-8 User.txt file"));
    }
    let mut bytes = Vec::new();
    file.take(MAX_SOURCE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| file_error(path, error))?;
    if bytes.len() as u64 > MAX_SOURCE_BYTES {
        return Err(invalid("Choose a User.txt file of at most 1 MiB"));
    }
    if bytes.contains(&0) {
        return Err(invalid("Choose a User.txt file without NUL bytes"));
    }
    String::from_utf8(bytes).map_err(|_| invalid("Choose a UTF-8 User.txt file"))
}

#[derive(Clone, Copy)]
struct AchievementKey {
    achievement_id: NonZeroU32,
    subset_id: Option<NonZeroU32>,
}

fn selected_trigger(document: &str, line: NonZeroU32) -> Result<(AchievementKey, Range<usize>)> {
    let mut lines = document.split_inclusive('\n');
    let version = lines
        .next()
        .map(line_text)
        .map(|text| text.strip_prefix('\u{feff}').unwrap_or(text))
        .ok_or_else(|| invalid("The User.txt version and title headers are required"))?;
    let title = lines
        .next()
        .ok_or_else(|| invalid("The User.txt version and title headers are required"))?;
    if !version.contains('.')
        || !version
            .split('.')
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
        || line_text(title).trim().is_empty()
    {
        return Err(invalid(
            "The User.txt version and title headers are required",
        ));
    }
    let line_index = line
        .get()
        .checked_sub(3)
        .ok_or_else(|| invalid("Choose a numbered achievement row after the two headers"))?
        as usize;
    let (offset, selected) = document
        .split_inclusive('\n')
        .scan(0, |offset, row| {
            let start = *offset;
            *offset += row.len();
            Some((start, line_text(row)))
        })
        .nth(line_index + 2)
        .ok_or_else(|| invalid("The selected User.txt line does not exist"))?;
    let (key, prefix, payload) = achievement_row(selected)
        .ok_or_else(|| invalid("Choose a numbered achievement row with a quoted trigger"))?;
    let end = quoted_end(payload)
        .filter(|end| !payload[1..*end].contains('\\'))
        .ok_or_else(|| invalid("Choose a numbered achievement row with a plain quoted trigger"))?;
    if selected.bytes().any(|byte| byte.is_ascii_control()) || !valid_fields(&payload[end + 1..]) {
        return Err(invalid(
            "The selected achievement row does not match the supported User.txt format",
        ));
    }
    let duplicates = lines
        .filter_map(|text| possible_achievement_id(line_text(text)))
        .filter(|id| *id == key.achievement_id.get())
        .take(2)
        .count();
    if duplicates != 1 {
        return Err(invalid(
            "The achievement ID appears on more than one User.txt line",
        ));
    }
    Ok((key, offset + prefix + 1..offset + prefix + end))
}

fn line_text(line: &str) -> &str {
    line.strip_suffix("\r\n")
        .or_else(|| line.strip_suffix('\n'))
        .unwrap_or(line)
}

fn possible_achievement_id(row: &str) -> Option<u32> {
    let end = row.find([':', '|'])?;
    let id = &row[..end];
    if id.is_empty() || !id.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    // The native reader consumes the ID before the optional subset suffix.
    // Count even unsupported suffixes, and reserve the Windows strtoul overflow value.
    Some(id.parse().unwrap_or(u32::MAX))
}

fn achievement_row(row: &str) -> Option<(AchievementKey, usize, &str)> {
    let (key, fields) = row.split_once(':')?;
    let parse_id = |text: &str| {
        if text.bytes().all(|byte| byte.is_ascii_digit()) {
            text.parse::<NonZeroU32>().ok()
        } else {
            None
        }
    };
    let (id, subset_id) = match key.split_once('|') {
        Some((id, subset)) => (id, Some(parse_id(subset)?)),
        None => (key, None),
    };
    Some((
        AchievementKey {
            achievement_id: parse_id(id)?,
            subset_id,
        },
        key.len() + 1,
        fields,
    ))
}

/// Locate the closing unescaped quote without interpreting metadata or rewriting it.
fn quoted_end(value: &str) -> Option<usize> {
    let mut bytes = value.bytes().enumerate();
    if bytes.next()?.1 != b'"' {
        return None;
    }
    while let Some((index, byte)) = bytes.next() {
        match byte {
            b'\\' => {
                bytes.next()?;
            }
            b'"' => return Some(index),
            _ => (),
        }
    }
    None
}

/// Check RAIntegration's twelve fields after the trigger. They stay unchanged.
fn valid_fields(tail: &str) -> bool {
    let mut fields = tail;
    for index in 0..12 {
        let Some(field) = fields.strip_prefix(':') else {
            return false;
        };
        if index == 11 && field.is_empty() {
            return false;
        }
        let end = if matches!(index, 0 | 1 | 4 | 5 | 11) && field.starts_with('"') {
            let Some(closing_quote) = quoted_end(field) else {
                return false;
            };
            closing_quote + 1
        } else {
            field.find(':').unwrap_or(field.len())
        };
        if index == 6
            && (field[..end].parse::<u32>().is_err()
                || !field[..end].bytes().all(|byte| byte.is_ascii_digit()))
        {
            return false;
        }
        fields = &field[end..];
    }
    fields.is_empty()
}

fn invalid(message: &'static str) -> Error {
    Error::InvalidStudioProject(message)
}

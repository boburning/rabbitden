use super::{
    DiscManifestKind, DiscMemberVerification, DiscReference, MAX_MEMBERS, relative_target,
};
use crate::{Library, Result};
use serde::Serialize;
use std::path::Path;

const MAX_TRACKS: usize = 99;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscTocReview {
    pub copy_id: String,
    pub sha256: String,
    pub tracks: Vec<DiscTocTrack>,
    pub source_issues: Vec<DiscTocSourceIssue>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscTocTrack {
    pub track_number: usize,
    pub line_number: usize,
    pub mode: String,
    pub subchannel_mode: Option<String>,
    pub files: Vec<DiscTocFile>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscTocFile {
    pub line_number: usize,
    pub directive: &'static str,
    pub relative_path: Option<String>,
    pub reference: DiscReference,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verification: Option<DiscMemberVerification>,
}

#[derive(Debug, Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum DiscTocSourceIssue {
    InvalidFile {
        line_number: usize,
    },
    FileBeforeTrack {
        line_number: usize,
    },
    UnsupportedInput {
        line_number: usize,
        directive: &'static str,
    },
}

struct TocTrack {
    track_number: usize,
    line_number: usize,
    mode: String,
    subchannel_mode: Option<String>,
    files: Vec<TocFile>,
}

struct TocFile {
    line_number: usize,
    directive: &'static str,
    relative_path: Option<String>,
}

impl Library {
    /// Review the track declarations and file references of a scanned cdrdao TOC.
    pub async fn inspect_disc_toc(
        &self,
        copy_id: &str,
        verify_files: bool,
    ) -> Result<DiscTocReview> {
        let (manifest, bytes) = self
            .read_disc_manifest(copy_id, DiscManifestKind::Toc)
            .await?;
        let (tracks, source_issues) =
            parse_tracks(&bytes, Path::new(&manifest.source.relative_path))?;
        let paths = tracks
            .iter()
            .flat_map(|track| &track.files)
            .filter_map(|file| file.relative_path.as_deref())
            .collect::<Vec<_>>();
        let index = self
            .disc_file_index(copy_id, &manifest, &paths, verify_files.into())
            .await?;
        let tracks = tracks
            .into_iter()
            .map(|track| DiscTocTrack {
                track_number: track.track_number,
                line_number: track.line_number,
                mode: track.mode,
                subchannel_mode: track.subchannel_mode,
                files: track
                    .files
                    .into_iter()
                    .map(|file| {
                        let target = file.relative_path.as_deref();
                        DiscTocFile {
                            line_number: file.line_number,
                            directive: file.directive,
                            reference: index.reference(target, true),
                            verification: index.verification(target, true),
                            relative_path: file.relative_path,
                        }
                    })
                    .collect(),
            })
            .collect();
        Ok(DiscTocReview {
            copy_id: copy_id.into(),
            sha256: manifest.source.sha256,
            tracks,
            source_issues,
        })
    }
}

fn parse_tracks(bytes: &[u8], path: &Path) -> Result<(Vec<TocTrack>, Vec<DiscTocSourceIssue>)> {
    let kind = DiscManifestKind::Toc;
    let text =
        std::str::from_utf8(bytes).map_err(|_| kind.error("Save the TOC file as UTF-8 text"))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let parent = path.parent().ok_or_else(|| kind.changed())?;
    let mut tracks: Vec<TocTrack> = Vec::new();
    let mut source_issues = Vec::new();
    let mut file_count = 0;
    let mut first_track = 1;
    let mut tokens = toc_tokens(text).peekable();
    while let Some((line_number, token)) = tokens.next() {
        let directive = match token {
            TocToken::Word("FIRST_TRACK_NO") if tracks.is_empty() => {
                first_track = tokens
                    .next()
                    .and_then(|(_, token)| match token {
                        TocToken::Word(number) => number.parse().ok(),
                        _ => None,
                    })
                    .filter(|number| (1..=MAX_TRACKS).contains(number))
                    .ok_or_else(|| kind.error("Use a FIRST_TRACK_NO from 1 to 99"))?;
                continue;
            }
            TocToken::Word("TRACK") => {
                let track_number = first_track + tracks.len();
                if track_number > MAX_TRACKS {
                    return Err(kind.error("Track numbers in the TOC file must be from 1 to 99"));
                }
                let mode = match tokens.next() {
                    Some((
                        _,
                        TocToken::Word(
                            mode @ ("AUDIO" | "MODE1" | "MODE1_RAW" | "MODE2" | "MODE2_FORM1"
                            | "MODE2_FORM2" | "MODE2_FORM_MIX" | "MODE2_RAW"),
                        ),
                    )) => mode.to_owned(),
                    _ => return Err(kind.error("Specify a cdrdao track mode")),
                };
                let subchannel_mode = match tokens.peek() {
                    Some((_, TocToken::Word(mode @ ("RW" | "RW_RAW")))) => {
                        let mode = (*mode).to_owned();
                        tokens.next();
                        Some(mode)
                    }
                    _ => None,
                };
                tracks.push(TocTrack {
                    track_number,
                    line_number,
                    mode,
                    subchannel_mode,
                    files: Vec::new(),
                });
                continue;
            }
            TocToken::Word("FIFO") => {
                source_issues.push(DiscTocSourceIssue::UnsupportedInput {
                    line_number,
                    directive: "FIFO",
                });
                continue;
            }
            TocToken::Word("DATAFILE") => "DATAFILE",
            TocToken::Word("AUDIOFILE") => "AUDIOFILE",
            TocToken::Word("FILE") => "FILE",
            _ => continue,
        };
        file_count += 1;
        if file_count > MAX_MEMBERS {
            return Err(kind.error("List at most 64 file declarations in the TOC file"));
        }
        let mut name = match tokens.next_if(|(_, token)| matches!(token, TocToken::Filename(_))) {
            Some((_, TocToken::Filename(name))) => name,
            _ => None,
        };
        while tokens
            .next_if(|(_, token)| matches!(token, TocToken::Word(word) if is_file_position(word)))
            .is_some()
        {}
        if tokens
            .next_if(|(_, token)| matches!(token, TocToken::Filename(_)))
            .is_some()
        {
            name = None;
        }
        let Some(track) = tracks.last_mut() else {
            source_issues.push(DiscTocSourceIssue::FileBeforeTrack { line_number });
            continue;
        };
        match name.as_deref() {
            None => source_issues.push(DiscTocSourceIssue::InvalidFile { line_number }),
            Some("-") => source_issues.push(DiscTocSourceIssue::UnsupportedInput {
                line_number,
                directive,
            }),
            Some(name) => track.files.push(TocFile {
                line_number,
                directive,
                relative_path: toc_relative_target(parent, name),
            }),
        }
    }
    if tracks.is_empty() {
        return Err(kind.error("List at least one TRACK declaration in the TOC file"));
    }
    Ok((tracks, source_issues))
}

fn is_file_position(word: &str) -> bool {
    word == "SWAP"
        || word
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b':' | b'#'))
}

fn toc_relative_target(parent: &Path, name: &str) -> Option<String> {
    // cdrdao decodes an escaped backslash to a literal byte. On Unix it
    // identifies a different path from the portable separator used by CUE.
    if cfg!(unix) && name.contains('\\') {
        return None;
    }
    relative_target(parent, name)
}

enum TocToken<'a> {
    Word(&'a str),
    Filename(Option<String>),
}

fn toc_tokens(text: &str) -> impl Iterator<Item = (usize, TocToken<'_>)> {
    text.lines().enumerate().flat_map(|(index, mut line)| {
        std::iter::from_fn(move || {
            line = line.trim_start();
            if line.is_empty() || line.starts_with("//") {
                return None;
            }
            let token = if let Some(quoted) = line.strip_prefix('"') {
                let (name, remainder) = quoted_filename(quoted);
                line = remainder;
                TocToken::Filename(name)
            } else {
                let end = [
                    line.find(char::is_whitespace),
                    line.find('"'),
                    line.find("//"),
                ]
                .into_iter()
                .flatten()
                .min()
                .unwrap_or(line.len());
                let (word, remainder) = line.split_at(end);
                line = remainder;
                TocToken::Word(word)
            };
            Some((index + 1, token))
        })
    })
}

fn quoted_filename(quoted: &str) -> (Option<String>, &str) {
    let mut name = Vec::new();
    let mut bytes = quoted.bytes().enumerate();
    while let Some((index, byte)) = bytes.next() {
        match byte {
            b'"' => {
                let name = String::from_utf8(name).ok().filter(|name| !name.is_empty());
                return (name, &quoted[index + 1..]);
            }
            b'\\' => {
                let Some((_, escaped)) = bytes.next() else {
                    return (None, "");
                };
                match escaped {
                    b'"' | b'\\' => name.push(escaped),
                    b'0'..=b'3' => {
                        let (Some((_, b @ b'0'..=b'7')), Some((_, c @ b'0'..=b'7'))) =
                            (bytes.next(), bytes.next())
                        else {
                            return (None, "");
                        };
                        name.push((escaped - b'0') * 64 + (b - b'0') * 8 + (c - b'0'));
                    }
                    _ => return (None, ""),
                }
            }
            byte => name.push(byte),
        }
    }
    (None, "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_quoted_names_before_applying_path_rules() {
        assert_eq!(
            quoted_filename(r#"Track \"A\".bin" 0"#),
            (Some("Track \"A\".bin".into()), " 0")
        );
        assert_eq!(
            quoted_filename(r#"Track\040A.bin" 0"#),
            (Some("Track A.bin".into()), " 0")
        );
        assert_eq!(quoted_filename(r#"bad\q.bin""#).0, None);
    }

    #[cfg(unix)]
    #[test]
    fn does_not_map_a_literal_backslash_to_a_different_unix_file() {
        assert_eq!(
            toc_relative_target(Path::new("disc"), r"Audio\Track.wav"),
            None
        );
    }
}

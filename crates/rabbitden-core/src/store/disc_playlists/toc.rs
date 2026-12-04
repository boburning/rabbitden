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
            .enumerate()
            .map(|(index_in_disc, track)| DiscTocTrack {
                track_number: index_in_disc + 1,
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
    for (index, line) in text.lines().enumerate() {
        let line_number = index + 1;
        let line = line.trim_start();
        let end = line.find(char::is_whitespace).unwrap_or(line.len());
        let (command, arguments) = line.split_at(end);
        let directive = match command {
            "TRACK" => {
                if tracks.len() == MAX_TRACKS {
                    return Err(kind.error("List at most 99 TRACK declarations in the TOC file"));
                }
                let fields = arguments
                    .split_once("//")
                    .map_or(arguments, |(fields, _)| fields);
                let mut fields = fields.split_whitespace();
                let mode = fields
                    .next()
                    .ok_or_else(|| kind.error("Specify a TOC track mode"))?;
                let subchannel_mode = fields.next().map(str::to_owned);
                if fields.next().is_some() {
                    return Err(kind.error("Correct the TRACK declaration in the TOC file"));
                }
                tracks.push(TocTrack {
                    line_number,
                    mode: mode.to_owned(),
                    subchannel_mode,
                    files: Vec::new(),
                });
                continue;
            }
            "FIFO" => {
                source_issues.push(DiscTocSourceIssue::UnsupportedInput {
                    line_number,
                    directive: "FIFO",
                });
                continue;
            }
            "DATAFILE" => "DATAFILE",
            "AUDIOFILE" => "AUDIOFILE",
            "FILE" => "FILE",
            _ => continue,
        };
        file_count += 1;
        if file_count > MAX_MEMBERS {
            return Err(kind.error("List at most 64 file declarations in the TOC file"));
        }
        let Some(track) = tracks.last_mut() else {
            source_issues.push(DiscTocSourceIssue::FileBeforeTrack { line_number });
            continue;
        };
        match quoted_file(arguments.trim_start()) {
            None => source_issues.push(DiscTocSourceIssue::InvalidFile { line_number }),
            Some("-") => source_issues.push(DiscTocSourceIssue::UnsupportedInput {
                line_number,
                directive,
            }),
            Some(name) => track.files.push(TocFile {
                line_number,
                directive,
                relative_path: relative_target(parent, name),
            }),
        }
    }
    if tracks.is_empty() {
        return Err(kind.error("List at least one TRACK declaration in the TOC file"));
    }
    Ok((tracks, source_issues))
}

fn quoted_file(arguments: &str) -> Option<&str> {
    let (name, remainder) = arguments.strip_prefix('"')?.split_once('"')?;
    (!name.is_empty()
        && (remainder.is_empty()
            || remainder.starts_with(char::is_whitespace)
            || remainder.starts_with("//")))
    .then_some(name)
}

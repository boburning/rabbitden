use super::{
    DiscManifest, DiscManifestKind, DiscMemberVerification, DiscReference, MAX_MEMBERS,
    relative_target,
};
use crate::{Library, Result};
use serde::Serialize;
use std::path::Path;

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscCueReview {
    pub copy_id: String,
    pub sha256: String,
    pub files: Vec<DiscCueFile>,
    pub track_issues: Vec<DiscCueTrackIssue>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscCueFile {
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub line_number: usize,
    pub relative_path: Option<String>,
    pub file_type: String,
    pub tracks: Vec<DiscCueTrack>,
    pub reference: DiscReference,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verification: Option<DiscMemberVerification>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscCueTrack {
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub line_number: usize,
    pub track_number: u8,
    pub mode: String,
    pub indexes: Vec<DiscCueIndex>,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscCueIndex {
    #[cfg_attr(feature = "bindings", specta(type = u32))]
    pub line_number: usize,
    pub index_number: u8,
    pub file_time: String,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum DiscCueTrackIssue {
    InvalidTrack {
        #[cfg_attr(feature = "bindings", specta(type = u32))]
        line_number: usize,
    },
    InvalidIndex {
        #[cfg_attr(feature = "bindings", specta(type = u32))]
        line_number: usize,
    },
}

struct CueFile {
    line_number: usize,
    relative_path: Option<String>,
    file_type: String,
    tracks: Vec<DiscCueTrack>,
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

    /// Inspect the selected CUE sheet and optionally verify its indexed track files.
    pub async fn inspect_selected_disc_cue(
        &self,
        copy_id: &str,
        sha256: &str,
        verify_files: bool,
    ) -> Result<DiscCueReview> {
        let (manifest, bytes) = self
            .read_selected_disc_manifest(copy_id, DiscManifestKind::Cue, Some(sha256))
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
        let (files, track_issues) = parse_files(bytes, Path::new(&manifest.source.relative_path))?;
        let paths = files
            .iter()
            .filter(|file| file.supported())
            .filter_map(|file| file.relative_path.as_deref())
            .collect::<Vec<_>>();
        let index = self
            .disc_file_index(copy_id, manifest, &paths, verify_files.into())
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
                    tracks: file.tracks,
                    relative_path: file.relative_path,
                }
            })
            .collect();
        Ok(DiscCueReview {
            copy_id: copy_id.into(),
            sha256: manifest.source.sha256.clone(),
            files,
            track_issues,
        })
    }
}

fn parse_files(bytes: &[u8], path: &Path) -> Result<(Vec<CueFile>, Vec<DiscCueTrackIssue>)> {
    let kind = DiscManifestKind::Cue;
    let text =
        std::str::from_utf8(bytes).map_err(|_| kind.error("Save the CUE sheet as UTF-8 text"))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let parent = path.parent().ok_or_else(|| kind.changed())?;
    let mut files: Vec<CueFile> = Vec::new();
    let mut track_issues = Vec::new();
    let mut has_current_track = false;
    for (index, line) in text.lines().enumerate() {
        let line_number = index + 1;
        let line = line.trim_start();
        let command_end = line.find(char::is_whitespace).unwrap_or(line.len());
        let (command, arguments) = line.split_at(command_end);
        if command.eq_ignore_ascii_case("FILE") {
            if files.len() == MAX_MEMBERS {
                return Err(kind.error("List at most 64 FILE declarations in the CUE sheet"));
            }
            let (name, file_type) = parse_file_arguments(arguments.trim_start())
                .ok_or_else(|| kind.error("Correct the FILE declaration in the CUE sheet"))?;
            files.push(CueFile {
                line_number,
                relative_path: relative_target(parent, name),
                file_type: file_type.to_ascii_uppercase(),
                tracks: Vec::new(),
            });
            has_current_track = false;
        } else if command.eq_ignore_ascii_case("TRACK") {
            has_current_track = false;
            if let Some((file, track)) = files.last_mut().zip(parse_track(arguments, line_number)) {
                file.tracks.push(track);
                has_current_track = true;
            } else {
                track_issues.push(DiscCueTrackIssue::InvalidTrack { line_number });
            }
        } else if command.eq_ignore_ascii_case("INDEX") {
            let track = files.last_mut().and_then(|file| file.tracks.last_mut());
            match (
                has_current_track,
                track,
                parse_index(arguments, line_number),
            ) {
                (true, Some(track), Some(index)) => track.indexes.push(index),
                _ => track_issues.push(DiscCueTrackIssue::InvalidIndex { line_number }),
            }
        }
    }
    if files.is_empty() {
        return Err(kind.error("List at least one FILE declaration in the CUE sheet"));
    }
    Ok((files, track_issues))
}

fn parse_track(arguments: &str, line_number: usize) -> Option<DiscCueTrack> {
    let mut fields = arguments.split_whitespace();
    let track_number = parse_number(fields.next()?)?;
    let mode = fields.next()?;
    if track_number == 0 || fields.next().is_some() {
        return None;
    }
    Some(DiscCueTrack {
        line_number,
        track_number,
        mode: mode.to_ascii_uppercase(),
        indexes: Vec::new(),
    })
}

fn parse_index(arguments: &str, line_number: usize) -> Option<DiscCueIndex> {
    let mut fields = arguments.split_whitespace();
    let index_number = parse_number(fields.next()?)?;
    let file_time = fields.next()?;
    let mut time = file_time.split(':');
    let minutes = parse_number(time.next()?)?;
    let seconds = parse_number(time.next()?)?;
    let frames = parse_number(time.next()?)?;
    if seconds > 59 || frames > 74 || time.next().is_some() || fields.next().is_some() {
        return None;
    }
    Some(DiscCueIndex {
        line_number,
        index_number,
        file_time: format!("{minutes:02}:{seconds:02}:{frames:02}"),
    })
}

fn parse_number(field: &str) -> Option<u8> {
    if field.len() > 2 || !field.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    field.parse().ok()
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

#[cfg(test)]
mod tests {
    use super::{DiscCueTrackIssue, DiscMemberVerification, DiscReference, Library};

    #[tokio::test]
    async fn selected_cue_review_checks_the_manifest_and_keeps_declared_track_details() {
        use crate::Error;
        use std::fs;

        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        fs::create_dir(&games).unwrap();
        let cue = games.join("disc.cue");
        let contents = concat!(
            "FILE first.bin BINARY\n",
            "TRACK 01 MODE1/2352\n",
            "INDEX 01 00:00:00\n",
            "TRACK xx AUDIO\n",
            "FILE missing.wav WAVE\n",
            "INDEX 01 00:00:00\n",
            "TRACK 02 AUDIO\n",
            "INDEX 01 00:02:00\n",
        );
        fs::write(&cue, contents).unwrap();
        fs::write(games.join("first.bin"), b"synthetic track").unwrap();
        let library = Library::open(temp.path().join("workspace.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let snapshot = library.snapshot().await.unwrap();
        let selected = snapshot
            .entries
            .iter()
            .find(|entry| entry.file_name == "disc.cue")
            .unwrap();
        let review = library
            .inspect_selected_disc_cue(&selected.id, &selected.sha256, false)
            .await
            .unwrap();
        assert_eq!(review.sha256, selected.sha256);
        assert_eq!(review.copy_id, selected.id);
        assert_eq!(review.files.len(), 2);
        assert!(matches!(
            review.files[0].reference,
            DiscReference::RecordedPresent { .. }
        ));
        assert_eq!(review.files[0].tracks[0].mode, "MODE1/2352");
        assert!(matches!(
            review.files[1].reference,
            DiscReference::Unindexed
        ));
        assert_eq!(review.files[1].tracks[0].indexes[0].file_time, "00:02:00");
        assert!(review.files.iter().all(|file| file.verification.is_none()));
        assert!(matches!(
            review.track_issues.as_slice(),
            [
                DiscCueTrackIssue::InvalidTrack { line_number: 4 },
                DiscCueTrackIssue::InvalidIndex { line_number: 6 }
            ]
        ));

        fs::write(&cue, contents.replace("first.bin", "other.bin")).unwrap();
        let changed = library
            .inspect_selected_disc_cue(&selected.id, &selected.sha256, false)
            .await;
        assert!(
            matches!(changed, Err(Error::InvalidEmulatorContent(message)) if message.starts_with("The CUE sheet changed"))
        );
        library.scan(&games).await.unwrap();
        let stale = library
            .inspect_selected_disc_cue(&selected.id, &selected.sha256, false)
            .await;
        assert!(
            matches!(stale, Err(Error::InvalidEmulatorContent(message)) if message.starts_with("The CUE sheet changed"))
        );
    }

    #[tokio::test]
    async fn selected_cue_track_verification_separates_saved_and_current_file_status() {
        use crate::Error;
        use std::fs;

        let temp = tempfile::tempdir().unwrap();
        let games = temp.path().join("games");
        fs::create_dir(&games).unwrap();
        let descriptor = games.join("disc.cue");
        let content = concat!(
            "FILE first.bin BINARY\n",
            "FILE altered.bin BINARY\n",
            "FILE removed.wav WAVE\n",
            "FILE unknown.wav WAVE\n",
        );
        fs::write(&descriptor, content).unwrap();
        for name in ["first.bin", "altered.bin", "removed.wav"] {
            fs::write(games.join(name), b"abcd").unwrap();
        }
        let library = Library::open(temp.path().join("workspace.sqlite3"))
            .await
            .unwrap();
        library.scan(&games).await.unwrap();
        let stored = library.snapshot().await.unwrap();
        let copy = stored
            .entries
            .iter()
            .find(|entry| entry.file_name == "disc.cue")
            .unwrap();
        fs::write(games.join("altered.bin"), b"efgh").unwrap();
        fs::remove_file(games.join("removed.wav")).unwrap();
        let review = library
            .inspect_selected_disc_cue(&copy.id, &copy.sha256, true)
            .await
            .unwrap();
        assert_eq!(review.files.len(), 4);
        assert!(matches!(
            review
                .files
                .iter()
                .map(|file| file.verification)
                .collect::<Vec<_>>()
                .as_slice(),
            [
                Some(DiscMemberVerification::Verified),
                Some(DiscMemberVerification::Changed),
                Some(DiscMemberVerification::Unavailable),
                None,
            ]
        ));
        assert!(
            review.files[..3]
                .iter()
                .all(|file| matches!(file.reference, DiscReference::RecordedPresent { .. }))
        );
        assert!(matches!(
            review.files[3].reference,
            DiscReference::Unindexed
        ));
        assert_eq!(fs::read(games.join("altered.bin")).unwrap(), b"efgh");
        assert_eq!(fs::read_to_string(&descriptor).unwrap(), content);

        fs::write(&descriptor, content.replace("first.bin", "other.bin")).unwrap();
        assert!(matches!(
            library.inspect_selected_disc_cue(&copy.id, &copy.sha256, true).await,
            Err(Error::InvalidEmulatorContent(message)) if message.starts_with("The CUE sheet changed")
        ));
    }
}

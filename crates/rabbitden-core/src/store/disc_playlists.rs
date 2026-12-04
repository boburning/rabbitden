use super::ra_identity::{ProbeSource, probe_source};
use crate::{
    Error, Library, Result,
    scanner::{read_verified_copy, verify_copy_fingerprint},
};
use serde::Serialize;
use std::{
    collections::HashMap,
    path::{Component, Path, PathBuf},
};

const MAX_PLAYLIST_BYTES: usize = 64 * 1024;
const MAX_MEMBERS: usize = 64;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscPlaylistReview {
    pub copy_id: String,
    pub sha256: String,
    pub members: Vec<DiscPlaylistMember>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscPlaylistMember {
    pub disc_number: usize,
    pub line_number: usize,
    pub relative_path: Option<String>,
    pub reference: DiscReference,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verification: Option<DiscMemberVerification>,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscMemberVerification {
    Verified,
    Changed,
    Unavailable,
}

#[derive(Debug, Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum DiscReference {
    UnusablePath,
    UnsupportedFormat,
    Unindexed,
    RecordedMissing { copy_id: String, sha256: String },
    RecordedPresent { copy_id: String, sha256: String },
}

struct Reference {
    line: usize,
    target: Option<String>,
}

#[derive(PartialEq, Eq)]
struct IndexedMember {
    relative_path: String,
    id: String,
    sha256: String,
    availability: String,
    size_bytes: i64,
}

impl Library {
    /// Read a scanned M3U and look up its local disc references in the same folder's inventory.
    pub async fn inspect_disc_playlist(&self, copy_id: &str) -> Result<DiscPlaylistReview> {
        self.review_disc_playlist(copy_id, false).await
    }

    /// Also verify the current bytes of each indexed playlist reference.
    pub async fn verify_disc_playlist_members(&self, copy_id: &str) -> Result<DiscPlaylistReview> {
        self.review_disc_playlist(copy_id, true).await
    }

    async fn review_disc_playlist(
        &self,
        copy_id: &str,
        verify_members: bool,
    ) -> Result<DiscPlaylistReview> {
        let mut read = self.pool.acquire().await?;
        let source = probe_source(&mut read, copy_id)
            .await?
            .filter(|source| source.availability == "present")
            .ok_or_else(|| invalid("Choose a present playlist from the desktop library"))?;
        drop(read);
        let path = Path::new(&source.relative_path);
        if !has_extension(path, "m3u") {
            return Err(invalid("Choose an M3U playlist"));
        }
        let size = u64::try_from(source.size_bytes)
            .map_err(|_| Error::InvalidStoredValue("Negative playlist size".into()))?;
        if size > MAX_PLAYLIST_BYTES as u64 {
            return Err(invalid("Choose an M3U playlist of 64 KiB or less"));
        }
        let (source, references) = tokio::task::spawn_blocking(move || {
            let path = Path::new(&source.relative_path);
            let bytes = read_verified_copy(
                Path::new(&source.locator),
                path,
                size,
                &source.sha256,
                MAX_PLAYLIST_BYTES,
            )?
            .ok_or_else(changed)?;
            let references = parse_members(&bytes, path)?;
            Ok::<_, Error>((source, references))
        })
        .await??;

        let paths = references
            .iter()
            .filter_map(|entry| entry.target.as_deref())
            .filter(|target| disc_format(target))
            .collect::<Vec<_>>();
        let paths_json = serde_json::to_string(&paths)?;
        let indexed = self.playlist_index(copy_id, &source, &paths_json).await?;
        let (indexed, verification) = if verify_members {
            let playlist = source.clone();
            let (indexed, verification) = tokio::task::spawn_blocking(move || {
                let root = Path::new(&playlist.locator);
                let mut verification = HashMap::new();
                for member in &indexed {
                    let size = u64::try_from(member.size_bytes)
                        .map_err(|_| Error::InvalidStoredValue("Negative disc size".into()))?;
                    let result = match verify_copy_fingerprint(
                        root,
                        Path::new(&member.relative_path),
                        size,
                        &member.sha256,
                    ) {
                        Ok(true) => DiscMemberVerification::Verified,
                        Ok(false) => DiscMemberVerification::Changed,
                        Err(_) => DiscMemberVerification::Unavailable,
                    };
                    verification.insert(member.relative_path.clone(), result);
                }
                if !verify_copy_fingerprint(
                    root,
                    Path::new(&playlist.relative_path),
                    size,
                    &playlist.sha256,
                )? {
                    return Err(changed());
                }
                Ok((indexed, verification))
            })
            .await??;
            if self.playlist_index(copy_id, &source, &paths_json).await? != indexed {
                return Err(invalid(
                    "The disc inventory changed. Review the playlist again",
                ));
            }
            (indexed, verification)
        } else {
            (indexed, HashMap::new())
        };
        let indexed = indexed
            .iter()
            .map(|member| (member.relative_path.as_str(), member))
            .collect::<HashMap<_, _>>();
        let members = references
            .into_iter()
            .enumerate()
            .map(|(index, entry)| {
                let reference = match entry.target.as_deref() {
                    None => DiscReference::UnusablePath,
                    Some(target) if !disc_format(target) => DiscReference::UnsupportedFormat,
                    Some(target) => match indexed.get(target) {
                        None => DiscReference::Unindexed,
                        Some(member) if member.availability == "present" => {
                            DiscReference::RecordedPresent {
                                copy_id: member.id.clone(),
                                sha256: member.sha256.clone(),
                            }
                        }
                        Some(member) => DiscReference::RecordedMissing {
                            copy_id: member.id.clone(),
                            sha256: member.sha256.clone(),
                        },
                    },
                };
                DiscPlaylistMember {
                    disc_number: index + 1,
                    line_number: entry.line,
                    verification: entry
                        .target
                        .as_ref()
                        .and_then(|target| verification.get(target).copied()),
                    relative_path: entry.target,
                    reference,
                }
            })
            .collect();
        Ok(DiscPlaylistReview {
            copy_id: copy_id.into(),
            sha256: source.sha256,
            members,
        })
    }

    async fn playlist_index(
        &self,
        copy_id: &str,
        source: &ProbeSource,
        paths_json: &str,
    ) -> Result<Vec<IndexedMember>> {
        let mut read = self.pool.begin().await?;
        if probe_source(&mut read, copy_id).await?.as_ref() != Some(source) {
            return Err(changed());
        }
        let rows = sqlx::query_as!(
            IndexedMember,
            "SELECT relative_path, id, sha256, availability, size_bytes FROM library_entries
             WHERE root_id = ? AND relative_path IN (SELECT value FROM json_each(?))
             ORDER BY relative_path",
            source.root_id,
            paths_json
        )
        .fetch_all(&mut *read)
        .await?;
        read.commit().await?;
        Ok(rows)
    }
}

fn parse_members(bytes: &[u8], path: &Path) -> Result<Vec<Reference>> {
    let text =
        std::str::from_utf8(bytes).map_err(|_| invalid("Save the playlist as UTF-8 text"))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let parent = path.parent().ok_or_else(changed)?;
    let members = text
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty() && !line.starts_with('#'))
        .take(MAX_MEMBERS + 1)
        .map(|(index, line)| Reference {
            line: index + 1,
            target: relative_target(parent, line),
        })
        .collect::<Vec<_>>();
    if members.is_empty() || members.len() > MAX_MEMBERS {
        return Err(invalid("List from 1 to 64 disc files in the playlist"));
    }
    Ok(members)
}

fn relative_target(parent: &Path, member: &str) -> Option<String> {
    if member.starts_with(['/', '\\'])
        || member.ends_with(['/', '\\'])
        || member.contains(':')
        || member.chars().any(char::is_control)
        || member.rsplit(['/', '\\']).next() == Some(".")
    {
        return None;
    }
    let mut relative = PathBuf::from(parent);
    for part in Path::new(member).components() {
        match part {
            Component::CurDir => (),
            Component::Normal(name) => relative.push(name),
            _ => return None,
        }
    }
    relative
        .to_str()
        .filter(|path| !path.is_empty())
        .map(str::to_owned)
}

fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension()
        .is_some_and(|value| value.eq_ignore_ascii_case(extension))
}

fn disc_format(target: &str) -> bool {
    let path = Path::new(target);
    has_extension(path, "cue") || has_extension(path, "chd")
}

fn invalid(message: &'static str) -> Error {
    Error::InvalidDiscPlaylist(message)
}

fn changed() -> Error {
    invalid("The playlist changed. Rescan its folder and review the playlist again")
}

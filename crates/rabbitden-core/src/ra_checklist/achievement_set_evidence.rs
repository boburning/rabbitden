use super::{
    RaChecklistKind, RaChecklistPreview, RaChecklistReference, invalid, preview_ra_checklist,
};
use crate::{Result, inspect_ra_public_game_set_page};
use serde::Serialize;
use std::{collections::HashSet, path::Path};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaAchievementChecklistSetReview {
    #[serde(flatten)]
    pub preview: RaChecklistPreview,
    pub saved_set: RaAchievementChecklistSetEvidence,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaAchievementChecklistSetEvidence {
    pub game_id: u32,
    pub set_id: u32,
    pub backing_game_id: u32,
    pub source_url: String,
    pub captured_at: String,
    pub page_sha256: String,
    #[serde(flatten)]
    pub membership: RaAchievementChecklistSetMatches,
}

#[derive(Debug, Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RaAchievementChecklistSetMatches {
    CaptureUnavailable,
    Complete {
        matched_achievement_ids: Vec<u32>,
        absent_achievement_ids: Vec<u32>,
    },
}

/// Compare the checklist IDs with an explicitly supplied public selected-set capture.
pub async fn preview_ra_achievement_checklist_in_saved_set(
    link: &str,
    path: impl AsRef<Path>,
    captured_at: &str,
) -> Result<RaAchievementChecklistSetReview> {
    let preview = preview_ra_checklist(link)?;
    if preview.kind != RaChecklistKind::Achievement {
        return Err(invalid(
            "Choose an achievement checklist link to compare with a saved set",
        ));
    }
    let saved = inspect_ra_public_game_set_page(path, captured_at).await?;
    let membership = if let Some(published) = saved.published_achievement_ids {
        let published: HashSet<_> = published
            .into_iter()
            .map(std::num::NonZeroU32::get)
            .collect();
        let mut seen = HashSet::new();
        let (matched_achievement_ids, absent_achievement_ids) = preview
            .groups
            .iter()
            .flat_map(|group| &group.references)
            .filter_map(|reference| match reference {
                RaChecklistReference::Achievement { achievement_id } => Some(*achievement_id),
                _ => None,
            })
            .filter(|id| seen.insert(*id))
            .partition(|id| published.contains(id));
        RaAchievementChecklistSetMatches::Complete {
            matched_achievement_ids,
            absent_achievement_ids,
        }
    } else {
        RaAchievementChecklistSetMatches::CaptureUnavailable
    };
    Ok(RaAchievementChecklistSetReview {
        preview,
        saved_set: RaAchievementChecklistSetEvidence {
            game_id: saved.game.game_id,
            set_id: saved.selected_set_id,
            backing_game_id: saved.backing_game_id,
            source_url: saved.game.source_url,
            captured_at: saved.game.captured_at,
            page_sha256: saved.game.page_sha256,
            membership,
        },
    })
}

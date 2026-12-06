use super::{
    RaChecklistKind, RaChecklistPreview, RaChecklistReference, invalid, preview_ra_checklist,
};
#[cfg(feature = "ra-public-html")]
use crate::inspect_ra_public_game_set_page;
use crate::{LibraryLocation, Result};
use serde::Serialize;
#[cfg(feature = "ra-public-html")]
use std::path::Path;
use std::{collections::HashSet, num::NonZeroU32};

#[cfg(feature = "ra-public-html")]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaAchievementChecklistSetReview {
    #[serde(flatten)]
    pub preview: RaChecklistPreview,
    pub saved_set: RaAchievementChecklistSetEvidence,
}

#[cfg(feature = "ra-public-html")]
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
#[serde(rename_all = "camelCase")]
pub struct RaSavedAchievementChecklistSetReview {
    #[serde(flatten)]
    pub preview: RaChecklistPreview,
    pub game_id: NonZeroU32,
    pub set_id: NonZeroU32,
    pub saved_set: Option<RaSavedAchievementChecklistSetEvidence>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaSavedAchievementChecklistSetEvidence {
    pub backing_game_id: Option<u32>,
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

impl LibraryLocation {
    /// Compare a checklist with one exact route in the existing saved workspace.
    pub async fn preview_ra_achievement_checklist_in_stored_set(
        &self,
        link: &str,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
    ) -> Result<RaSavedAchievementChecklistSetReview> {
        let preview = achievement_checklist(link)?;
        let saved_set = self
            .ra_saved_public_set_achievements(game_id, set_id)
            .await?
            .map(|saved| {
                let route = saved.route;
                RaSavedAchievementChecklistSetEvidence {
                    backing_game_id: route
                        .has_observed_backing_game()
                        .then_some(route.backing_game_id),
                    source_url: route.source_url,
                    captured_at: route.captured_at,
                    page_sha256: route.page_sha256,
                    membership: compare_membership(&preview, saved.published_achievement_ids),
                }
            });
        Ok(RaSavedAchievementChecklistSetReview {
            preview,
            game_id,
            set_id,
            saved_set,
        })
    }
}

/// Compare the checklist IDs with an explicitly supplied public selected-set capture.
#[cfg(feature = "ra-public-html")]
pub async fn preview_ra_achievement_checklist_in_saved_set(
    link: &str,
    path: impl AsRef<Path>,
    captured_at: &str,
) -> Result<RaAchievementChecklistSetReview> {
    let preview = achievement_checklist(link)?;
    let saved = inspect_ra_public_game_set_page(path, captured_at).await?;
    let membership = compare_membership(&preview, saved.published_achievement_ids);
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

fn achievement_checklist(link: &str) -> Result<RaChecklistPreview> {
    let preview = preview_ra_checklist(link)?;
    if preview.kind != RaChecklistKind::Achievement {
        return Err(invalid(
            "Choose an achievement checklist link to compare with a saved set",
        ));
    }
    Ok(preview)
}

fn compare_membership(
    preview: &RaChecklistPreview,
    published: Option<Vec<NonZeroU32>>,
) -> RaAchievementChecklistSetMatches {
    let Some(published) = published else {
        return RaAchievementChecklistSetMatches::CaptureUnavailable;
    };
    let published: HashSet<_> = published.into_iter().map(NonZeroU32::get).collect();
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
}

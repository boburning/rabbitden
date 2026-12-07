use super::{RaPlayerGoal, RaPlayerGoalKind, read_goal, require_goal_selection};
use crate::{
    Error, LibraryLocation, PlayMode, RaAchievementProgressSource, RaAchievementType, Result,
    schema,
    store::{
        ra_account_game_progress::{
            GoalProgressEntry, QualifiedSetProgress, RaSavedSetProgressEvidence,
            RaSavedSetProgressGap, qualify_saved_set_progress,
        },
        ra_public_set_routes::route_database_path,
        ra_subset_preferences::saved_account,
    },
};
use serde::Serialize;
use sqlx::SqliteConnection;
use std::num::NonZeroU32;

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RaPlayerGoalAssessment {
    NoGoal,
    Unavailable {
        goal: RaPlayerGoal,
        reason: RaPlayerGoalEvidenceGap,
        set_evidence: Option<RaPlayerGoalSetEvidence>,
        progress_source: Option<RaAchievementProgressSource>,
    },
    Assessed {
        goal: RaPlayerGoal,
        set_evidence: RaPlayerGoalSetEvidence,
        progress_source: RaAchievementProgressSource,
        #[cfg_attr(feature = "bindings", specta(type = u32))]
        remaining_required: usize,
        win_condition_remaining: bool,
        requirements_met: bool,
    },
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RaPlayerGoalEvidenceGap {
    TargetUnavailable,
    PublishedMembershipUnavailable,
    BackingGameUnavailable,
    ProgressDetailsUnavailable,
    PublishedMembershipMismatch,
    PublishedCatalogMismatch,
    UnlockCountsMismatch,
    AchievementTypesUnavailable,
    NoBeatRequirements,
}

#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPlayerGoalSetEvidence {
    pub backing_game_id: Option<NonZeroU32>,
    pub source_url: String,
    pub captured_at: String,
    pub page_sha256: String,
}

impl LibraryLocation {
    /// Assess an explicit goal against qualified saved data without opening for updates.
    pub async fn ra_player_goal_assessment(
        &self,
        account: Option<&str>,
        game_id: NonZeroU32,
    ) -> Result<RaPlayerGoalAssessment> {
        self.read_ra_player_goal_assessment(account, None, game_id)
            .await
    }

    /// Assess only the profile that remains selected when the read starts.
    pub async fn ra_selected_player_goal_assessment(
        &self,
        expected_account: &str,
        game_id: NonZeroU32,
    ) -> Result<RaPlayerGoalAssessment> {
        self.read_ra_player_goal_assessment(None, Some(expected_account), game_id)
            .await
    }

    async fn read_ra_player_goal_assessment(
        &self,
        account: Option<&str>,
        expected_account: Option<&str>,
        game_id: NonZeroU32,
    ) -> Result<RaPlayerGoalAssessment> {
        let path = route_database_path(self)?;
        let pool = schema::open_read_only(&path).await?;
        let mut read = pool.begin().await?;
        if !schema::inspect_workspace(&mut read, &path).await? {
            return Err(Error::InvalidWorkspaceSchema(
                "Open this workspace in RAbbitDen to update it before assessing a saved goal.",
            ));
        }
        if let Some(expected) = expected_account {
            require_goal_selection(&mut read, expected).await?;
        }
        let account = saved_account(&mut read, account.or(expected_account)).await?;
        let assessment = match read_goal(&mut read, &account, game_id).await? {
            Some(goal) => assess(&mut read, goal).await?,
            None => RaPlayerGoalAssessment::NoGoal,
        };
        read.commit().await?;
        pool.close().await;
        Ok(assessment)
    }
}

async fn assess(read: &mut SqliteConnection, goal: RaPlayerGoal) -> Result<RaPlayerGoalAssessment> {
    use RaPlayerGoalEvidenceGap as Gap;

    if !goal.target_available {
        return Ok(unavailable(goal, Gap::TargetUnavailable, None, None));
    }
    match qualify_saved_set_progress(read, &goal.account_ulid, goal.game_id, goal.set_id, 1).await?
    {
        QualifiedSetProgress::Unavailable {
            reason,
            set_evidence,
            progress_source,
        } => Ok(unavailable(
            goal,
            reason.into(),
            set_evidence.map(Into::into),
            progress_source,
        )),
        QualifiedSetProgress::Matched {
            set_evidence,
            progress_source,
            entries,
            ..
        } => {
            let set_evidence = RaPlayerGoalSetEvidence::from(set_evidence);
            let (remaining_required, win_condition_remaining) = match remaining(&goal, &entries) {
                Ok(remaining) => remaining,
                Err(gap) => {
                    return Ok(unavailable(
                        goal,
                        gap,
                        Some(set_evidence),
                        Some(progress_source),
                    ));
                }
            };
            Ok(RaPlayerGoalAssessment::Assessed {
                goal,
                set_evidence,
                progress_source,
                remaining_required,
                win_condition_remaining,
                requirements_met: remaining_required == 0 && !win_condition_remaining,
            })
        }
    }
}

impl From<RaSavedSetProgressGap> for RaPlayerGoalEvidenceGap {
    fn from(reason: RaSavedSetProgressGap) -> Self {
        match reason {
            RaSavedSetProgressGap::PublishedMembershipUnavailable => {
                Self::PublishedMembershipUnavailable
            }
            RaSavedSetProgressGap::BackingGameUnavailable => Self::BackingGameUnavailable,
            RaSavedSetProgressGap::ProgressDetailsUnavailable => Self::ProgressDetailsUnavailable,
            RaSavedSetProgressGap::PublishedMembershipMismatch => Self::PublishedMembershipMismatch,
            RaSavedSetProgressGap::PublishedCatalogMismatch => Self::PublishedCatalogMismatch,
            RaSavedSetProgressGap::UnlockCountsMismatch => Self::UnlockCountsMismatch,
        }
    }
}

impl From<RaSavedSetProgressEvidence> for RaPlayerGoalSetEvidence {
    fn from(evidence: RaSavedSetProgressEvidence) -> Self {
        Self {
            backing_game_id: evidence.backing_game_id,
            source_url: evidence.source_url,
            captured_at: evidence.captured_at,
            page_sha256: evidence.page_sha256,
        }
    }
}

fn unavailable(
    goal: RaPlayerGoal,
    reason: RaPlayerGoalEvidenceGap,
    set_evidence: Option<RaPlayerGoalSetEvidence>,
    progress_source: Option<RaAchievementProgressSource>,
) -> RaPlayerGoalAssessment {
    RaPlayerGoalAssessment::Unavailable {
        goal,
        reason,
        set_evidence,
        progress_source,
    }
}

fn remaining(
    goal: &RaPlayerGoal,
    entries: &[GoalProgressEntry],
) -> std::result::Result<(usize, bool), RaPlayerGoalEvidenceGap> {
    let earned = |entry: &GoalProgressEntry| match goal.mode {
        PlayMode::Casual => entry.casual_earned,
        PlayMode::Hardcore => entry.hardcore_earned,
    };
    if goal.kind != RaPlayerGoalKind::Beat {
        return Ok((entries.iter().filter(|entry| !earned(entry)).count(), false));
    }
    let mut has_progression = false;
    let mut has_win_condition = false;
    let mut remaining_progression = 0;
    let mut win_condition_earned = false;
    for entry in entries {
        match entry.achievement_type {
            Some(RaAchievementType::Progression) => {
                has_progression = true;
                remaining_progression += usize::from(!earned(entry));
            }
            Some(RaAchievementType::WinCondition) => {
                has_win_condition = true;
                win_condition_earned |= earned(entry);
            }
            Some(RaAchievementType::NoType | RaAchievementType::Missable) => {}
            None => return Err(RaPlayerGoalEvidenceGap::AchievementTypesUnavailable),
        }
    }
    if !has_progression && !has_win_condition {
        return Err(RaPlayerGoalEvidenceGap::NoBeatRequirements);
    }
    Ok((
        remaining_progression,
        has_win_condition && !win_condition_earned,
    ))
}

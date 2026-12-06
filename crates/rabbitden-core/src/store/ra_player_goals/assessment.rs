use super::{RaPlayerGoal, RaPlayerGoalKind, read_goal, require_goal_selection};
use crate::{
    Error, LibraryLocation, PlayMode, RaAchievementProgressSource, RaAchievementType, Result,
    schema,
    store::{
        ra_account_game_progress::{GoalProgressEntry, read_goal_progress_snapshot},
        ra_public_set_routes::{read_exact_published_route, route_database_path},
        ra_subset_preferences::saved_account,
    },
};
use jiff::Timestamp;
use serde::Serialize;
use sqlx::SqliteConnection;
use std::{collections::HashSet, num::NonZeroU32};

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
    let Some(saved) = read_exact_published_route(read, goal.game_id, goal.set_id).await? else {
        return Ok(unavailable(
            goal,
            Gap::PublishedMembershipUnavailable,
            None,
            None,
        ));
    };
    let route = saved.route;
    let backing_game_id = route
        .has_observed_backing_game()
        .then(|| {
            NonZeroU32::new(route.backing_game_id).ok_or_else(|| {
                Error::InvalidStoredValue("Invalid backing game for saved set route".into())
            })
        })
        .transpose()?;
    let set_evidence = RaPlayerGoalSetEvidence {
        backing_game_id,
        source_url: route.source_url,
        captured_at: route.captured_at,
        page_sha256: route.page_sha256,
    };
    let Some(backing_game_id) = backing_game_id else {
        return Ok(unavailable(
            goal,
            Gap::BackingGameUnavailable,
            Some(set_evidence),
            None,
        ));
    };
    let Some(ids) = saved
        .published_achievement_ids
        .filter(|ids| !ids.is_empty())
    else {
        return Ok(unavailable(
            goal,
            Gap::PublishedMembershipUnavailable,
            Some(set_evidence),
            None,
        ));
    };
    let expected_count = u32::try_from(ids.len())
        .map_err(|_| Error::InvalidStoredValue("Invalid saved public set membership".into()))?;
    if catalog_conflicts(read, &goal, expected_count, &set_evidence.captured_at).await? {
        return Ok(unavailable(
            goal,
            Gap::PublishedCatalogMismatch,
            Some(set_evidence),
            None,
        ));
    }
    let Some(progress) =
        read_goal_progress_snapshot(read, &goal.account_ulid, backing_game_id, expected_count)
            .await?
    else {
        return Ok(unavailable(
            goal,
            Gap::ProgressDetailsUnavailable,
            Some(set_evidence),
            None,
        ));
    };
    let Some(details) = progress.details else {
        return Ok(unavailable(
            goal,
            Gap::ProgressDetailsUnavailable,
            Some(set_evidence),
            Some(progress.source),
        ));
    };
    let published: HashSet<_> = ids.into_iter().collect();
    if details.published_total != expected_count
        || details.entries.len() != published.len()
        || !details
            .entries
            .iter()
            .all(|entry| published.contains(&entry.achievement_id))
    {
        return Ok(unavailable(
            goal,
            Gap::PublishedMembershipMismatch,
            Some(set_evidence),
            Some(progress.source),
        ));
    }
    let (casual, hardcore) = details
        .entries
        .iter()
        .fold((0, 0), |(casual, hardcore), entry| {
            (
                casual + u32::from(entry.casual_earned),
                hardcore + u32::from(entry.hardcore_earned),
            )
        });
    if casual != details.unlocked_achievements || hardcore != details.hardcore_unlocks {
        return Ok(unavailable(
            goal,
            Gap::UnlockCountsMismatch,
            Some(set_evidence),
            Some(progress.source),
        ));
    }
    let (remaining_required, win_condition_remaining) = match remaining(&goal, &details.entries) {
        Ok(remaining) => remaining,
        Err(gap) => {
            return Ok(unavailable(
                goal,
                gap,
                Some(set_evidence),
                Some(progress.source),
            ));
        }
    };
    Ok(RaPlayerGoalAssessment::Assessed {
        goal,
        set_evidence,
        progress_source: progress.source,
        remaining_required,
        win_condition_remaining,
        requirements_met: remaining_required == 0 && !win_condition_remaining,
    })
}

async fn catalog_conflicts(
    read: &mut SqliteConnection,
    goal: &RaPlayerGoal,
    expected_count: u32,
    route_captured_at: &str,
) -> Result<bool> {
    let game_id = i64::from(goal.game_id.get());
    let set_id = i64::from(goal.set_id.get());
    let catalog = sqlx::query!(
        "SELECT sets.published_achievements, captures.captured_at
         FROM ra_game_sets AS sets
         JOIN ra_game_set_captures AS captures ON captures.game_id = sets.game_id
         WHERE sets.game_id = ? AND sets.set_id = ?",
        game_id,
        set_id,
    )
    .fetch_one(read)
    .await?;
    let parse = |value: &str| {
        value.parse::<Timestamp>().map_err(|_| {
            Error::InvalidStoredValue("Invalid saved achievement set capture time".into())
        })
    };
    Ok(parse(&catalog.captured_at)? >= parse(route_captured_at)?
        && catalog.published_achievements != i64::from(expected_count))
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

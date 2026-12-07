use super::{GoalProgressEntry, RaOfficialAward, read_game_progress, read_goal_progress_snapshot};
use crate::{
    Error, LibraryLocation, RaAchievementProgressSource, RaCatalogSourceKind, RaGameOwnership,
    RaGameSet, RaOwnerState, Result, schema,
    store::{
        ra_game_index::read_game_ownership,
        ra_game_sets::read_game_sets,
        ra_public_set_routes::{read_exact_published_route, route_database_path},
        ra_subset_preferences::saved_account,
    },
};
use jiff::Timestamp;
use serde::Serialize;
use sqlx::{Sqlite, SqliteConnection, SqlitePool, Transaction};
use std::{collections::HashSet, num::NonZeroU32};

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaSavedGameSetProgress {
    pub game_id: u32,
    pub account_ulid: String,
    pub catalog: Option<RaSavedGameSetProgressCatalog>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaSavedGameSetProgressCatalog {
    pub source_url: String,
    pub captured_at: String,
    pub capture_sha256: String,
    pub source_kind: RaCatalogSourceKind,
    pub sets: Vec<RaSavedSetProgress>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaSavedSetProgress {
    #[serde(flatten)]
    pub set: RaGameSet,
    #[serde(flatten)]
    pub progress: RaSavedSetProgressState,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RaSavedSetProgressState {
    Unavailable {
        reason: RaSavedSetProgressGap,
        set_evidence: Option<RaSavedSetProgressEvidence>,
        progress_source: Option<RaAchievementProgressSource>,
    },
    Captured {
        set_evidence: RaSavedSetProgressEvidence,
        progress_source: RaAchievementProgressSource,
        captured_published_total: u32,
        unlocked_achievements: u32,
        hardcore_unlocks: u32,
        highest_award: Option<RaOfficialAward>,
    },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaSavedCopySetProgress {
    #[serde(flatten)]
    pub game_ownership: RaGameOwnership,
    #[serde(flatten)]
    pub state: RaSavedCopySetProgressState,
}

#[derive(Debug, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RaSavedCopySetProgressState {
    OwnershipUnavailable,
    AccountUnavailable,
    Resolved { progress: RaSavedGameSetProgress },
}

impl LibraryLocation {
    /// Read saved account progress for each canonical set in the parent game's saved catalog.
    pub async fn ra_saved_game_set_progress(
        &self,
        account: Option<&str>,
        game_id: NonZeroU32,
    ) -> Result<RaSavedGameSetProgress> {
        self.read_saved_game_set_progress(account, None, game_id)
            .await
    }

    /// Read saved set progress only while the expected account remains selected.
    pub async fn ra_selected_game_set_progress(
        &self,
        expected_account: &str,
        game_id: NonZeroU32,
    ) -> Result<RaSavedGameSetProgress> {
        self.read_saved_game_set_progress(None, Some(expected_account), game_id)
            .await
    }

    async fn read_saved_game_set_progress(
        &self,
        account: Option<&str>,
        expected_account: Option<&str>,
        game_id: NonZeroU32,
    ) -> Result<RaSavedGameSetProgress> {
        let (pool, mut read) = self.open_saved_set_progress_read().await?;
        let account_ulid = saved_account(&mut read, account).await?;
        if expected_account.is_some_and(|expected| expected != account_ulid) {
            return Err(Error::InvalidRaAccountIdentifier(
                "The selected RetroAchievements profile changed. Reload saved set progress.",
            ));
        }
        let result = build_saved_game_set_progress(&mut read, account_ulid, game_id).await?;
        read.commit().await?;
        pool.close().await;
        Ok(result)
    }

    /// Review saved set progress using the indexed owner of the selected copy.
    pub async fn ra_saved_copy_set_progress(
        &self,
        copy_id: &str,
        system_id: NonZeroU32,
        account: Option<&str>,
    ) -> Result<RaSavedCopySetProgress> {
        use RaSavedCopySetProgressState as State;

        let (pool, mut read) = self.open_saved_set_progress_read().await?;
        let game_ownership = read_game_ownership(&mut read, copy_id, system_id.get()).await?;
        let state = match &game_ownership.ownership {
            RaOwnerState::Matched { game } => {
                let game_id = NonZeroU32::new(game.game_id).ok_or_else(|| {
                    Error::InvalidStoredValue("Invalid owning game in the saved index".into())
                })?;
                match saved_account(&mut read, account).await {
                    Err(Error::InvalidRaAccountIdentifier(_)) if account.is_none() => {
                        State::AccountUnavailable
                    }
                    result => State::Resolved {
                        progress: build_saved_game_set_progress(&mut read, result?, game_id)
                            .await?,
                    },
                }
            }
            _ => State::OwnershipUnavailable,
        };
        read.commit().await?;
        pool.close().await;
        Ok(RaSavedCopySetProgress {
            game_ownership,
            state,
        })
    }

    async fn open_saved_set_progress_read(
        &self,
    ) -> Result<(SqlitePool, Transaction<'static, Sqlite>)> {
        let path = route_database_path(self)?;
        let pool = schema::open_read_only(&path).await?;
        let mut read = pool.begin().await?;
        if !schema::inspect_workspace(&mut read, &path).await? {
            return Err(Error::InvalidWorkspaceSchema(
                "Open this workspace in RAbbitDen to update it before reviewing saved set progress.",
            ));
        }
        Ok((pool, read))
    }
}

async fn build_saved_game_set_progress(
    read: &mut SqliteConnection,
    account_ulid: String,
    game_id: NonZeroU32,
) -> Result<RaSavedGameSetProgress> {
    let catalog = if let Some(saved) = read_game_sets(read, game_id.get()).await? {
        let mut sets = Vec::with_capacity(saved.sets.len());
        for set in saved.sets {
            let set_id = NonZeroU32::new(set.set_id).ok_or_else(|| {
                Error::InvalidStoredValue("Invalid set ID in saved game catalog".into())
            })?;
            let evidence =
                qualify_saved_set_progress(read, &account_ulid, game_id, set_id, 0).await?;
            sets.push(RaSavedSetProgress {
                set,
                progress: saved_set_progress(read, &account_ulid, evidence).await?,
            });
        }
        Some(RaSavedGameSetProgressCatalog {
            source_url: saved.source_url,
            captured_at: saved.captured_at,
            capture_sha256: saved.capture_sha256,
            source_kind: saved.source_kind,
            sets,
        })
    } else {
        None
    };
    Ok(RaSavedGameSetProgress {
        game_id: game_id.get(),
        account_ulid,
        catalog,
    })
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum RaSavedSetProgressGap {
    PublishedMembershipUnavailable,
    BackingGameUnavailable,
    ProgressDetailsUnavailable,
    PublishedMembershipMismatch,
    PublishedCatalogMismatch,
    UnlockCountsMismatch,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "bindings", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RaSavedSetProgressEvidence {
    pub backing_game_id: Option<NonZeroU32>,
    pub source_url: String,
    pub captured_at: String,
    pub page_sha256: String,
}

pub(in crate::store) enum QualifiedSetProgress {
    Unavailable {
        reason: RaSavedSetProgressGap,
        set_evidence: Option<RaSavedSetProgressEvidence>,
        progress_source: Option<RaAchievementProgressSource>,
    },
    Matched {
        set_evidence: RaSavedSetProgressEvidence,
        progress_source: RaAchievementProgressSource,
        entries: Vec<GoalProgressEntry>,
        published_total: u32,
        unlocked_achievements: u32,
        hardcore_unlocks: u32,
    },
}

async fn saved_set_progress(
    read: &mut SqliteConnection,
    account: &str,
    evidence: QualifiedSetProgress,
) -> Result<RaSavedSetProgressState> {
    match evidence {
        QualifiedSetProgress::Unavailable {
            reason,
            set_evidence,
            progress_source,
        } => Ok(RaSavedSetProgressState::Unavailable {
            reason,
            set_evidence,
            progress_source,
        }),
        QualifiedSetProgress::Matched {
            set_evidence,
            progress_source,
            published_total,
            unlocked_achievements,
            hardcore_unlocks,
            ..
        } => {
            // Qualification already read this account/game snapshot in the same transaction.
            let backing_game_id = set_evidence.backing_game_id.ok_or_else(|| {
                Error::InvalidStoredValue("Missing qualified RetroAchievements backing game".into())
            })?;
            let saved = read_game_progress(read, account.to_owned(), backing_game_id.get())
                .await?
                .ok_or_else(|| {
                    Error::InvalidStoredValue("Missing qualified RetroAchievements progress".into())
                })?;
            Ok(RaSavedSetProgressState::Captured {
                set_evidence,
                progress_source,
                captured_published_total: published_total,
                unlocked_achievements,
                hardcore_unlocks,
                highest_award: saved.highest_award,
            })
        }
    }
}

pub(in crate::store) async fn qualify_saved_set_progress(
    read: &mut SqliteConnection,
    account: &str,
    game_id: NonZeroU32,
    set_id: NonZeroU32,
    minimum_published: usize,
) -> Result<QualifiedSetProgress> {
    use RaSavedSetProgressGap as Gap;

    let Some(saved) = read_exact_published_route(read, game_id, set_id).await? else {
        return Ok(unavailable(Gap::PublishedMembershipUnavailable, None, None));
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
    let set_evidence = RaSavedSetProgressEvidence {
        backing_game_id,
        source_url: route.source_url,
        captured_at: route.captured_at,
        page_sha256: route.page_sha256,
    };
    let Some(backing_game_id) = backing_game_id else {
        return Ok(unavailable(
            Gap::BackingGameUnavailable,
            Some(set_evidence),
            None,
        ));
    };
    let Some(ids) = saved
        .published_achievement_ids
        .filter(|ids| ids.len() >= minimum_published)
    else {
        return Ok(unavailable(
            Gap::PublishedMembershipUnavailable,
            Some(set_evidence),
            None,
        ));
    };
    let expected_count = u32::try_from(ids.len())
        .map_err(|_| Error::InvalidStoredValue("Invalid saved public set membership".into()))?;
    if catalog_conflicts(
        read,
        game_id,
        set_id,
        expected_count,
        &set_evidence.captured_at,
    )
    .await?
    {
        return Ok(unavailable(
            Gap::PublishedCatalogMismatch,
            Some(set_evidence),
            None,
        ));
    }
    let Some(progress) =
        read_goal_progress_snapshot(read, account, backing_game_id, expected_count).await?
    else {
        return Ok(unavailable(
            Gap::ProgressDetailsUnavailable,
            Some(set_evidence),
            None,
        ));
    };
    let Some(details) = progress.details else {
        return Ok(unavailable(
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
            Gap::UnlockCountsMismatch,
            Some(set_evidence),
            Some(progress.source),
        ));
    }
    Ok(QualifiedSetProgress::Matched {
        set_evidence,
        progress_source: progress.source,
        entries: details.entries,
        published_total: details.published_total,
        unlocked_achievements: casual,
        hardcore_unlocks: hardcore,
    })
}

async fn catalog_conflicts(
    read: &mut SqliteConnection,
    game_id: NonZeroU32,
    set_id: NonZeroU32,
    expected_count: u32,
    route_captured_at: &str,
) -> Result<bool> {
    let game_id = i64::from(game_id.get());
    let set_id = i64::from(set_id.get());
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
    reason: RaSavedSetProgressGap,
    set_evidence: Option<RaSavedSetProgressEvidence>,
    progress_source: Option<RaAchievementProgressSource>,
) -> QualifiedSetProgress {
    QualifiedSetProgress::Unavailable {
        reason,
        set_evidence,
        progress_source,
    }
}

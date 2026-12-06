use super::{Object, RaPublicGameSetMembership};
use serde::{Deserialize, de::IgnoredAny};
use std::{collections::HashSet, num::NonZeroU32};

#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum LoadedGameSets {
    Selected([Object<LoadedSet>; 1]),
    Unavailable(IgnoredAny),
}

impl LoadedGameSets {
    pub(super) fn published_ids(
        self,
        selected_set_id: u32,
        memberships: &[RaPublicGameSetMembership],
    ) -> Option<Vec<NonZeroU32>> {
        let Self::Selected([Object(loaded)]) = self else {
            return None;
        };
        let Object(set) = loaded.achievement_set;
        let membership = memberships.iter().find(|membership| {
            membership.set_id == selected_set_id && membership.relationship_id == loaded.id
        })?;
        if set.id != selected_set_id
            || set.achievements_published != membership.published_achievements
            || usize::try_from(membership.published_achievements).ok()? != set.achievements.len()
        {
            return None;
        }
        let ids: Vec<_> = set
            .achievements
            .into_iter()
            .map(|Object(achievement)| achievement.id)
            .collect();
        let distinct = ids.iter().copied().collect::<HashSet<_>>();
        (ids.len() == distinct.len()).then_some(ids)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LoadedSet {
    id: u32,
    achievement_set: Object<LoadedSetData>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LoadedSetData {
    id: u32,
    achievements_published: u32,
    achievements: Vec<Object<AchievementId>>,
}

#[derive(Deserialize)]
struct AchievementId {
    id: NonZeroU32,
}

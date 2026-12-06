use super::{Object, RaPublicGameSetMembership, valid_game_title};
use serde::{Deserialize, Serialize, de::IgnoredAny};
use std::{
    collections::{HashMap, HashSet},
    num::NonZeroU32,
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPublicAchievementGroups {
    pub groups: Vec<RaPublicAchievementGroup>,
    pub ungrouped_achievement_ids: Vec<NonZeroU32>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaPublicAchievementGroup {
    pub group_id: NonZeroU32,
    pub label: String,
    pub order: u32,
    pub published_achievement_ids: Vec<NonZeroU32>,
}

pub(super) struct PublishedSet {
    pub ids: Vec<NonZeroU32>,
    pub grouping: Option<RaPublicAchievementGroups>,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum LoadedGameSets {
    Selected([Object<LoadedSet>; 1]),
    Unavailable(IgnoredAny),
}

impl LoadedGameSets {
    pub(super) fn published(
        self,
        selected_set_id: u32,
        memberships: &[RaPublicGameSetMembership],
    ) -> Option<PublishedSet> {
        let Self::Selected([Object(loaded)]) = self else {
            return None;
        };
        let membership = memberships.iter().find(|membership| {
            membership.set_id == selected_set_id && membership.relationship_id == loaded.id
        })?;
        let Object(set) = loaded.achievement_set;
        let (identity, ids, grouping): (_, Vec<_>, _) = match set {
            LoadedSetData::WithGroups(set) => {
                let ids = set.achievements.iter().map(|row| row.0.id).collect();
                let grouping = qualify_groups(set.achievement_groups, set.achievements);
                (set.identity, ids, grouping)
            }
            LoadedSetData::Membership(set) => {
                let ids = set.achievements.into_iter().map(|row| row.0.id).collect();
                (set.identity, ids, None)
            }
        };
        if identity.id != selected_set_id
            || identity.achievements_published != membership.published_achievements
            || usize::try_from(membership.published_achievements).ok()? != ids.len()
            || ids.iter().copied().collect::<HashSet<_>>().len() != ids.len()
        {
            return None;
        }
        Some(PublishedSet { ids, grouping })
    }
}

fn qualify_groups(
    rows: Vec<Object<GroupRow>>,
    achievements: Vec<Object<GroupedAchievement>>,
) -> Option<RaPublicAchievementGroups> {
    let mut by_id = HashMap::with_capacity(rows.len());
    let mut groups = Vec::with_capacity(rows.len());
    for Object(row) in rows {
        if !valid_game_title(&row.label)
            || by_id
                .insert(row.id, (groups.len(), row.achievement_count))
                .is_some()
        {
            return None;
        }
        groups.push(RaPublicAchievementGroup {
            group_id: row.id,
            label: row.label,
            order: row.order_column,
            published_achievement_ids: Vec::new(),
        });
    }
    let mut ungrouped_achievement_ids = Vec::new();
    for Object(achievement) in achievements {
        if let Some(group_id) = achievement.group_id {
            let &(index, _) = by_id.get(&group_id)?;
            groups[index].published_achievement_ids.push(achievement.id);
        } else {
            ungrouped_achievement_ids.push(achievement.id);
        }
    }
    // Missing assignments can otherwise look like ungrouped achievements. The
    // counts accompanying the groups must agree with the loaded published rows.
    for (index, count) in by_id.into_values() {
        if groups[index].published_achievement_ids.len() != usize::try_from(count).ok()? {
            return None;
        }
    }
    groups.sort_by_key(|group| group.order);
    Some(RaPublicAchievementGroups {
        groups,
        ungrouped_achievement_ids,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LoadedSet {
    id: u32,
    achievement_set: Object<LoadedSetData>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum LoadedSetData {
    WithGroups(SetWithGroups),
    Membership(SetMembership),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SetWithGroups {
    #[serde(flatten)]
    identity: SetIdentity,
    achievement_groups: Vec<Object<GroupRow>>,
    achievements: Vec<Object<GroupedAchievement>>,
}

#[derive(Deserialize)]
struct SetMembership {
    #[serde(flatten)]
    identity: SetIdentity,
    achievements: Vec<Object<AchievementId>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SetIdentity {
    id: u32,
    achievements_published: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GroupRow {
    id: NonZeroU32,
    label: String,
    order_column: u32,
    achievement_count: u32,
}

#[derive(Deserialize)]
struct AchievementId {
    id: NonZeroU32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GroupedAchievement {
    id: NonZeroU32,
    group_id: Option<NonZeroU32>,
}

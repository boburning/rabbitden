use super::ra_account_profile::normalize_ulid;
use crate::{Error, Library, RaSetKind, Result};
use serde::Serialize;
use sqlx::SqliteConnection;
use std::num::NonZeroU32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RaSubsetChoice {
    Include,
    Exclude,
}

impl RaSubsetChoice {
    fn opted_in(self) -> bool {
        self == Self::Include
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RaSubsetChoiceSource {
    GameOverride,
    AccountDefault,
    ChallengeOptIn,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaEffectiveSubsetChoice {
    pub choice: RaSubsetChoice,
    pub source: RaSubsetChoiceSource,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaSubsetDefault {
    pub account_ulid: String,
    pub bonus_choice: Option<RaSubsetChoice>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaSubsetPreference {
    pub account_ulid: String,
    pub game_id: NonZeroU32,
    pub set_id: NonZeroU32,
    pub catalog_kind: Option<RaSetKind>,
    pub bonus_default: Option<RaSubsetChoice>,
    pub game_override: Option<RaSubsetChoice>,
    pub effective: Option<RaEffectiveSubsetChoice>,
}

impl Library {
    /// Read the local Bonus set default for a saved account.
    pub async fn ra_subset_default(&self, account_ulid: &str) -> Result<RaSubsetDefault> {
        let account_ulid = validate_account(account_ulid)?;
        let choice = sqlx::query_scalar!(
            "SELECT defaults.include_bonus AS 'include_bonus?'
             FROM ra_account_profiles AS profiles
             LEFT JOIN ra_account_subset_defaults AS defaults USING (account_ulid)
             WHERE profiles.account_ulid = ?",
            account_ulid
        )
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(unknown_account)?;
        Ok(RaSubsetDefault {
            account_ulid,
            bonus_choice: saved_choice(choice)?,
        })
    }

    pub async fn save_ra_subset_default(
        &self,
        account_ulid: &str,
        choice: Option<RaSubsetChoice>,
    ) -> Result<()> {
        let account_ulid = validate_account(account_ulid)?;
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        require_saved_account(&mut write, &account_ulid).await?;
        if let Some(choice) = choice {
            let include_bonus = choice.opted_in();
            sqlx::query!(
                "INSERT INTO ra_account_subset_defaults (account_ulid, include_bonus) VALUES (?, ?)
                 ON CONFLICT(account_ulid) DO UPDATE SET include_bonus = excluded.include_bonus",
                account_ulid,
                include_bonus
            )
            .execute(&mut *write)
            .await?;
        } else {
            sqlx::query!(
                "DELETE FROM ra_account_subset_defaults WHERE account_ulid = ?",
                account_ulid
            )
            .execute(&mut *write)
            .await?;
        }
        write.commit().await?;
        Ok(())
    }

    /// Read local choices and the current catalog role for one account, game and set.
    pub async fn ra_subset_preference(
        &self,
        account_ulid: &str,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
    ) -> Result<RaSubsetPreference> {
        let account_ulid = validate_account(account_ulid)?;
        let stored_game_id = i64::from(game_id.get());
        let stored_set_id = i64::from(set_id.get());
        let row = sqlx::query!(
            "SELECT defaults.include_bonus AS 'include_bonus?', choices.opted_in AS 'opted_in?',
                    catalog.source_type AS 'source_type?'
             FROM ra_account_profiles AS profiles
             LEFT JOIN ra_account_subset_defaults AS defaults USING (account_ulid)
             LEFT JOIN ra_game_subset_choices AS choices
                 ON choices.account_ulid = profiles.account_ulid AND choices.game_id = ? AND choices.set_id = ?
             LEFT JOIN ra_game_sets AS catalog ON catalog.game_id = ? AND catalog.set_id = ?
             WHERE profiles.account_ulid = ?",
            stored_game_id,
            stored_set_id,
            stored_game_id,
            stored_set_id,
            account_ulid
        )
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(unknown_account)?;
        let bonus_default = saved_choice(row.include_bonus)?;
        let game_override = saved_choice(row.opted_in)?;
        let catalog_kind = row
            .source_type
            .as_deref()
            .map(|kind| {
                RaSetKind::from_source(kind).ok_or_else(|| {
                    Error::InvalidStoredValue("Invalid saved achievement-set type".into())
                })
            })
            .transpose()?;
        let effective = effective_choice(catalog_kind, bonus_default, game_override);
        Ok(RaSubsetPreference {
            account_ulid,
            game_id,
            set_id,
            catalog_kind,
            bonus_default,
            game_override,
            effective,
        })
    }

    pub async fn save_ra_subset_choice(
        &self,
        account_ulid: &str,
        game_id: NonZeroU32,
        set_id: NonZeroU32,
        choice: Option<RaSubsetChoice>,
    ) -> Result<()> {
        let account_ulid = validate_account(account_ulid)?;
        let game_id = i64::from(game_id.get());
        let set_id = i64::from(set_id.get());
        let mut write = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        require_saved_account(&mut write, &account_ulid).await?;
        if let Some(choice) = choice {
            let opted_in = choice.opted_in();
            let updated = sqlx::query!(
                "INSERT INTO ra_game_subset_choices (account_ulid, game_id, set_id, opted_in)
                 SELECT ?, game_id, set_id, ? FROM ra_game_sets
                 WHERE game_id = ? AND set_id = ? AND source_type IN ('bonus', 'challenge')
                 ON CONFLICT(account_ulid, game_id, set_id) DO UPDATE SET opted_in = excluded.opted_in",
                account_ulid,
                opted_in,
                game_id,
                set_id
            ).execute(&mut *write).await?;
            if updated.rows_affected() == 0 {
                return Err(Error::InvalidRaSubsetChoice);
            }
        } else {
            sqlx::query!(
                "DELETE FROM ra_game_subset_choices WHERE account_ulid = ? AND game_id = ? AND set_id = ?",
                account_ulid, game_id, set_id
            ).execute(&mut *write).await?;
        }
        write.commit().await?;
        Ok(())
    }
}

fn effective_choice(
    kind: Option<RaSetKind>,
    bonus_default: Option<RaSubsetChoice>,
    game_override: Option<RaSubsetChoice>,
) -> Option<RaEffectiveSubsetChoice> {
    use RaSubsetChoiceSource::{AccountDefault, ChallengeOptIn, GameOverride};
    let (choice, source) = match (kind, bonus_default, game_override) {
        (Some(RaSetKind::Bonus | RaSetKind::Challenge), _, Some(choice)) => (choice, GameOverride),
        (Some(RaSetKind::Challenge), _, None) => (RaSubsetChoice::Exclude, ChallengeOptIn),
        (Some(RaSetKind::Bonus), Some(choice), None) => (choice, AccountDefault),
        _ => return None,
    };
    Some(RaEffectiveSubsetChoice { choice, source })
}

pub(super) fn validate_account(account_ulid: &str) -> Result<String> {
    normalize_ulid(account_ulid).ok_or(Error::InvalidRaAccountIdentifier(
        "Choose a stable RetroAchievements account ULID",
    ))
}

fn unknown_account() -> Error {
    Error::InvalidRaAccountIdentifier("Save this RetroAchievements profile first")
}

pub(super) async fn require_saved_account(
    connection: &mut SqliteConnection,
    account_ulid: &str,
) -> Result<()> {
    let known = sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM ra_account_profiles WHERE account_ulid = ?) AS 'known!: bool'",
        account_ulid
    ).fetch_one(connection).await?;
    if known {
        Ok(())
    } else {
        Err(unknown_account())
    }
}

pub(super) async fn saved_account(
    connection: &mut SqliteConnection,
    account: Option<&str>,
) -> Result<String> {
    let account = match account {
        Some(account) => validate_account(account)?,
        None => {
            sqlx::query_scalar!("SELECT account_ulid FROM ra_account_selection WHERE singleton = 1")
                .fetch_optional(&mut *connection)
                .await?
                .ok_or(Error::InvalidRaAccountIdentifier(
                    "Choose a saved RetroAchievements profile or provide its account ULID.",
                ))?
        }
    };
    if normalize_ulid(&account).as_deref() != Some(account.as_str()) {
        return Err(Error::InvalidStoredValue(
            "Invalid saved RetroAchievements profile identifier".into(),
        ));
    }
    require_saved_account(connection, &account).await?;
    Ok(account)
}

fn saved_choice(value: Option<i64>) -> Result<Option<RaSubsetChoice>> {
    match value {
        None => Ok(None),
        Some(0) => Ok(Some(RaSubsetChoice::Exclude)),
        Some(1) => Ok(Some(RaSubsetChoice::Include)),
        Some(_) => Err(Error::InvalidStoredValue(
            "Invalid saved achievement subset preference".into(),
        )),
    }
}

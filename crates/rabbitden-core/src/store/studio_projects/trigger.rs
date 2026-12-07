use crate::{Error, Result, store::private_notes::read_notes_file};
use rabbitden_rcheevos::{
    VERSION,
    trigger::{MAX_TRIGGER_BYTES, TriggerCheck, TriggerCheckError, validate_trigger},
};
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioTriggerCheck {
    pub engine_version: &'static str,
    #[serde(flatten)]
    pub status: StudioTriggerStatus,
}

#[derive(Debug, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum StudioTriggerStatus {
    Valid,
    SyntaxError { message: String },
    ValidationFinding { message: String },
}

/// Check one local trigger using the pinned authoring rules without a workspace or console map.
pub async fn validate_studio_trigger_file(path: &Path) -> Result<StudioTriggerCheck> {
    let path = path.to_owned();
    tokio::task::spawn_blocking(move || check_trigger(&read_trigger(&path)?)).await?
}

pub(super) fn read_trigger(path: &Path) -> Result<String> {
    const TOO_LARGE: &str = "Choose a trigger text file of at most 4 KiB";
    let mut definition = read_notes_file(path, TOO_LARGE, Error::InvalidStudioProject)?;
    if definition.len() > MAX_TRIGGER_BYTES {
        return Err(Error::InvalidStudioProject(TOO_LARGE));
    }
    if let Some(expression) = definition
        .strip_suffix("\r\n")
        .or_else(|| definition.strip_suffix('\n'))
    {
        definition.truncate(expression.len());
    }
    Ok(definition)
}

pub(super) fn check_trigger(expression: &str) -> Result<StudioTriggerCheck> {
    let status = match validate_trigger(expression) {
        Ok(TriggerCheck::Valid) => StudioTriggerStatus::Valid,
        Ok(TriggerCheck::SyntaxError(message)) => StudioTriggerStatus::SyntaxError { message },
        Ok(TriggerCheck::ValidationFinding(message)) => {
            StudioTriggerStatus::ValidationFinding { message }
        }
        Err(TriggerCheckError::InvalidInput) => {
            return Err(Error::InvalidStudioProject(
                "Use one nonempty ASCII line of serialized trigger text",
            ));
        }
        Err(TriggerCheckError::Unavailable) => {
            return Err(Error::InvalidStudioProject(
                "The rcheevos trigger check is unavailable",
            ));
        }
    };
    Ok(StudioTriggerCheck {
        engine_version: VERSION,
        status,
    })
}

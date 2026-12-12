use crate::{AccessError, team::Team, validation};
use bochi_ai_wire_keys::{KeyStatus, VirtualKeyData, VirtualKeyInfoFieldsData};
use chrono::Utc;
pub(crate) fn validate_key(key: &VirtualKeyData) -> Result<(), AccessError> {
    validation::id(&key.id)?;
    validation::label(&key.key_alias)?;
    validation::id(&key.team_id)?;
    if let Some(id) = &key.user_id {
        validation::id(id)?
    }
    validation::models(&key.models)?;
    crate::budget::amount(key.max_budget)?;
    if let Some(id) = &key.budget_id {
        validation::id(id)?
    }
    Ok(())
}
pub fn key_status(key: &VirtualKeyInfoFieldsData) -> KeyStatus {
    KeyStatus::derive(key.revoked, key.blocked, key.expires.flatten(), Utc::now())
}
pub(crate) fn grants(key: &VirtualKeyData, team: &Team) -> Result<Vec<String>, AccessError> {
    if !KeyStatus::of(key, Utc::now()).is_usable() || team.blocked {
        return Err(AccessError::Forbidden);
    }
    Ok(bochi_ai_guards::effective_models(&key.models, &team.models))
}

use crate::{AccessError, validation};
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_session::ConsoleRole;
use sea_orm::DatabaseTransaction;
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Member {
    pub user_id: String,
    pub role: ConsoleRole,
}
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Team {
    pub team_id: String,
    pub team_alias: String,
    pub models: Vec<String>,
    pub max_budget: Option<f64>,
    pub budget_id: Option<String>,
    #[serde(default)]
    pub members_with_roles: Vec<Member>,
    #[serde(default)]
    pub blocked: bool,
}
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct User {
    pub user_id: String,
    pub user_role: ConsoleRole,
    pub team_id: Option<String>,
    #[serde(default)]
    pub disabled: bool,
    #[serde(default)]
    pub user_email: Option<String>,
    #[serde(default)]
    pub user_alias: Option<String>,
}
impl Team {
    pub fn validate(&self) -> Result<(), AccessError> {
        validation::id(&self.team_id)?;
        validation::label(&self.team_alias)?;
        validation::models(&self.models)?;
        crate::budget::amount(self.max_budget)?;
        if let Some(id) = &self.budget_id {
            validation::id(id)?
        }
        if self.members_with_roles.len() > 4096 {
            return Err(AccessError::Invalid("member count"));
        }
        let mut users = std::collections::BTreeSet::new();
        for member in &self.members_with_roles {
            validation::id(&member.user_id)?;
            if member.role == ConsoleRole::GatewayAdmin || !users.insert(&member.user_id) {
                return Err(AccessError::Invalid("team membership"));
            }
        }
        Ok(())
    }
}
impl User {
    pub fn validate(&self) -> Result<(), AccessError> {
        validation::id(&self.user_id)?;
        if let Some(team) = &self.team_id {
            validation::id(team)?
        }
        if let Some(email) = &self.user_email {
            validation::email(email)?
        }
        if let Some(name) = &self.user_alias {
            validation::label(name)?
        }
        Ok(())
    }
}

/// Keep `teams.members_with_roles` synchronized with a user's team and role inside one transaction.
pub(crate) async fn sync_team_membership_in(
    store: &RecordStore,
    tx: &DatabaseTransaction,
    user_id: &str,
    old_team: Option<&str>,
    new_team: Option<&str>,
    role: &ConsoleRole,
) -> Result<(), AccessError> {
    if old_team != new_team
        && let Some(prev_id) = old_team
        && let Some(row) = store.get_in(tx, "teams", prev_id).await?
    {
        let mut team: Team = validation::decode(row.data)?;
        let before = team.members_with_roles.len();
        team.members_with_roles.retain(|m| m.user_id != user_id);
        if team.members_with_roles.len() != before {
            team.validate()?;
            store
                .put_in(tx, "teams", prev_id, json!(team), Some(row.version))
                .await?;
        }
    }
    if let Some(next_id) = new_team {
        let row = store
            .get_in(tx, "teams", next_id)
            .await?
            .ok_or(AccessError::Invalid("team"))?;
        let mut team: Team = validation::decode(row.data)?;
        let existing = team
            .members_with_roles
            .iter_mut()
            .find(|m| m.user_id == user_id);
        let changed = match existing {
            Some(member) => match role {
                ConsoleRole::GatewayAdmin => false,
                next_role if member.role != *next_role => {
                    member.role = next_role.clone();
                    true
                }
                _ => false,
            },
            None => {
                let team_role = match role {
                    ConsoleRole::GatewayAdmin => ConsoleRole::TeamAdmin,
                    other => other.clone(),
                };
                team.members_with_roles.push(Member {
                    user_id: user_id.into(),
                    role: team_role,
                });
                true
            }
        };
        if changed {
            team.validate()?;
            store
                .put_in(tx, "teams", next_id, json!(team), Some(row.version))
                .await?;
        }
    }
    Ok(())
}

/// Synchronize team membership from a saved user record inside the caller's write transaction.
pub async fn sync_user_team_in(
    store: &RecordStore,
    tx: &DatabaseTransaction,
    user_id: &str,
    old_team: Option<&str>,
    user_data: &serde_json::Value,
) -> Result<(), AccessError> {
    let user: User = validation::decode(user_data.clone())?;
    sync_team_membership_in(
        store,
        tx,
        user_id,
        old_team,
        user.team_id.as_deref(),
        &user.user_role,
    )
    .await
}

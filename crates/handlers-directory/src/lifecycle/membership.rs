use super::DirectoryBody;
use crate::Membership;
use axum::{Json, extract::State};
use bochi_ai_access::{AccessError, validate_id, validate_record};
use bochi_ai_handlers_shared::StoredDocument;
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_directory::{
    TeamData, TeamMemberDeleteData, TeamMemberRole, TeamMemberStoreData, TeamMemberUpdateData,
};
use bochi_ai_wire_meta::RecordData;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

pub trait MembershipChange: DeserializeOwned + Send + 'static {
    const OPERATION: Membership;
    fn ids(&self) -> (&str, &str);
    fn role(&self) -> Option<TeamMemberRole>;
}
impl MembershipChange for TeamMemberStoreData {
    const OPERATION: Membership = Membership::Add;
    fn ids(&self) -> (&str, &str) {
        (&self.team_id, &self.member.user_id)
    }
    fn role(&self) -> Option<TeamMemberRole> {
        Some(self.member.role)
    }
}
impl MembershipChange for TeamMemberUpdateData {
    const OPERATION: Membership = Membership::Update;
    fn ids(&self) -> (&str, &str) {
        (&self.team_id, &self.member.user_id)
    }
    fn role(&self) -> Option<TeamMemberRole> {
        Some(self.member.role)
    }
}
impl MembershipChange for TeamMemberDeleteData {
    const OPERATION: Membership = Membership::Delete;
    fn ids(&self) -> (&str, &str) {
        (&self.team_id, &self.user_id)
    }
    fn role(&self) -> Option<TeamMemberRole> {
        None
    }
}

pub async fn member<T: MembershipChange>(
    State(store): State<RecordStore>,
    Json(body): Json<DirectoryBody<T>>,
) -> Result<Json<StoredDocument<TeamData>>, AccessError> {
    let operation = T::OPERATION;
    let (team, user) = if let Some(parsed) = &body.typed {
        parsed.ids()
    } else {
        let team = body.raw["team_id"]
            .as_str()
            .ok_or(AccessError::Invalid("team"))?;
        let user = body.raw["member"]["user_id"]
            .as_str()
            .or(body.raw["user_id"].as_str())
            .ok_or(AccessError::Invalid("user"))?;
        (team, user)
    };
    let role = body.typed.as_ref().and_then(MembershipChange::role);
    let row = change(&store, team, user, operation, role, None).await?;
    Ok(Json(
        StoredDocument::checked(row.data).map_err(|_| AccessError::Storage)?,
    ))
}

pub(crate) async fn change(
    store: &RecordStore,
    team: &str,
    user: &str,
    operation: Membership,
    role: Option<TeamMemberRole>,
    versions: Option<bochi_ai_wire_directory::native::MembershipVersions>,
) -> Result<RecordData, AccessError> {
    validate_id(team)?;
    validate_id(user)?;
    let tx = store.begin_write().await?;
    let row: RecordData = store
        .get_in(&tx, "teams", team)
        .await?
        .ok_or(AccessError::Missing)?;
    if versions.is_some_and(|v| v.team_version != row.version) {
        return Err(AccessError::Conflict);
    }
    if row.data["blocked"] == true {
        return Err(AccessError::Forbidden);
    }
    let mut data = row.data;
    let rows = data["members_with_roles"]
        .as_array_mut()
        .ok_or(AccessError::Storage)?;
    let existing = rows.iter().position(|m| m["user_id"] == user);
    let user_row = store
        .get_in(&tx, "users", user)
        .await?
        .ok_or(AccessError::Missing)?;
    if versions.is_some_and(|v| v.user_version != user_row.version) {
        return Err(AccessError::Conflict);
    }
    let mut user_data = user_row.data;
    if operation == Membership::Delete {
        let index = existing.ok_or(AccessError::Missing)?;
        rows.remove(index);
        if user_data["team_id"] == team {
            user_data["team_id"] = Value::Null;
        }
    } else {
        let role = role.ok_or(AccessError::Invalid("team role"))?;
        let member = json!({"user_id":user,"role":role});
        if user_data["team_id"]
            .as_str()
            .is_some_and(|current| current != team)
        {
            return Err(AccessError::Conflict);
        }
        if let Some(index) = existing {
            if operation == Membership::Add {
                return Err(AccessError::Conflict);
            }
            rows[index] = member;
        } else {
            if operation == Membership::Update {
                return Err(AccessError::Missing);
            }
            rows.push(member);
        }
        user_data["team_id"] = json!(team);
        if user_data["user_role"] != "gateway_admin" {
            user_data["user_role"] = json!(role)
        }
    }
    validate_record("teams", &data)?;
    validate_record("users", &user_data)?;
    let output = store
        .put_in(&tx, "teams", team, data, Some(row.version))
        .await?;
    store
        .put_in(&tx, "users", user, user_data, Some(user_row.version))
        .await?;
    tx.commit().await?;
    Ok(output)
}

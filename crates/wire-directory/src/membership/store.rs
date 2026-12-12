use super::{TeamMemberDeleteData, TeamMemberGrantData, TeamMemberRole};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Deserialize)]
#[serde(try_from = "Value")]
pub struct TeamMemberStoreData {
    pub team_id: String,
    pub member: TeamMemberGrantData,
}

impl TryFrom<Value> for TeamMemberStoreData {
    type Error = &'static str;

    fn try_from(value: Value) -> Result<Self, Self::Error> {
        let role = match value["member"]["role"].as_str() {
            Some(role) => TeamMemberRole::deserialize(Value::String(role.to_owned()))
                .map_err(|_| "team role")?,
            None => TeamMemberRole::Member,
        };
        let TeamMemberDeleteData { team_id, user_id } = value.try_into()?;
        Ok(Self {
            team_id,
            member: TeamMemberGrantData { user_id, role },
        })
    }
}

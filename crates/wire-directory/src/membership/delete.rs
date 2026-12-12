use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Deserialize)]
#[serde(try_from = "Value")]
pub struct TeamMemberDeleteData {
    pub team_id: String,
    pub user_id: String,
}

impl TryFrom<Value> for TeamMemberDeleteData {
    type Error = &'static str;

    fn try_from(value: Value) -> Result<Self, Self::Error> {
        let team_id = value["team_id"].as_str().ok_or("team")?;
        let user_id = value["member"]["user_id"]
            .as_str()
            .or_else(|| value["user_id"].as_str())
            .ok_or("user")?;
        Ok(Self {
            team_id: team_id.to_owned(),
            user_id: user_id.to_owned(),
        })
    }
}

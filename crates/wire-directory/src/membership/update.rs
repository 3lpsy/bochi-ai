use super::{TeamMemberGrantData, TeamMemberStoreData};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(from = "TeamMemberStoreData")]
pub struct TeamMemberUpdateData {
    pub team_id: String,
    pub member: TeamMemberGrantData,
}

impl From<TeamMemberStoreData> for TeamMemberUpdateData {
    fn from(data: TeamMemberStoreData) -> Self {
        Self {
            team_id: data.team_id,
            member: data.member,
        }
    }
}

use super::TeamMemberRole;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct TeamMemberGrantData {
    pub user_id: String,
    pub role: TeamMemberRole,
}

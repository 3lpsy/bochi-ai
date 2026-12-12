use super::TeamEditFields;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct TeamUpdateData {
    pub team_id: String,
    #[serde(flatten)]
    pub fields: TeamEditFields,
}

use super::TeamEditFields;
use bochi_ai_wire_meta::deserialize_present;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct TeamStoreData {
    #[serde(
        default,
        deserialize_with = "deserialize_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub team_id: Option<String>,
    #[serde(flatten)]
    pub fields: TeamEditFields,
}

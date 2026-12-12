use crate::TeamMemberData;
use bochi_ai_wire_meta::deserialize_present;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TeamData {
    pub name: String,
    pub models: Vec<String>,
    pub max_budget_micros: Option<i64>,
    pub budget_id: Option<String>,
    pub blocked: bool,
    pub members: Vec<TeamMemberData>,
}
impl bochi_ai_wire_meta::RecordFields for TeamData {}
impl bochi_ai_wire_meta::ResponsableData for TeamData {}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TeamEditData {
    #[serde(
        default,
        deserialize_with = "deserialize_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub models: Option<Vec<String>>,
    #[serde(flatten)]
    pub options: TeamOptionsData,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TeamStoreFields {
    pub models: Vec<String>,
    #[serde(flatten)]
    pub options: TeamOptionsData,
}
#[derive(Default, Serialize, Deserialize)]
pub struct TeamOptionsData {
    #[serde(
        default,
        deserialize_with = "deserialize_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub name: Option<String>,
    #[serde(
        default,
        deserialize_with = "deserialize_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub max_budget_micros: Option<Option<i64>>,
    #[serde(
        default,
        deserialize_with = "deserialize_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub budget_id: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "deserialize_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub blocked: Option<bool>,
}

pub type TeamStoreData = bochi_ai_wire_meta::RecordStoreData<TeamStoreFields>;
pub type TeamUpdateData = bochi_ai_wire_meta::RecordUpdateData<TeamEditData>;

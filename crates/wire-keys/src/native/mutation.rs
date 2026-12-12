use bochi_ai_wire_meta::deserialize_present;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

// An omitted field keeps its current value. An explicit null clears the optional value.
#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VirtualKeyOptionsData {
    #[serde(
        default,
        deserialize_with = "deserialize_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub key_alias: Option<String>,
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
    pub user_id: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "deserialize_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub blocked: Option<bool>,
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
    pub expires_at: Option<Option<DateTime<Utc>>>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VirtualKeyStoreData {
    pub team_id: String,
    pub models: Vec<String>,
    #[serde(flatten)]
    pub options: VirtualKeyOptionsData,
}
#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VirtualKeyEditFields {
    #[serde(
        default,
        deserialize_with = "deserialize_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub team_id: Option<String>,
    #[serde(
        default,
        deserialize_with = "deserialize_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub models: Option<Vec<String>>,
    #[serde(flatten)]
    pub options: VirtualKeyOptionsData,
}
impl From<VirtualKeyStoreData> for VirtualKeyEditFields {
    fn from(input: VirtualKeyStoreData) -> Self {
        Self {
            team_id: Some(input.team_id),
            models: Some(input.models),
            options: input.options,
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VirtualKeyUpdateData {
    pub version: i64,
    pub data: VirtualKeyEditFields,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VirtualKeyRotateData {
    pub version: i64,
}

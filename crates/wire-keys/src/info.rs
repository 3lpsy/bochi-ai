use bochi_ai_wire_meta::deserialize_present;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
pub struct VirtualKeyInfoData {
    pub key: Option<String>,
    pub info: VirtualKeyDetailsData,
}

#[derive(Deserialize, Serialize)]
pub struct VirtualKeyDetailsData {
    #[serde(flatten)]
    pub key_data: VirtualKeyInfoFieldsData,
    pub status: crate::KeyStatus,
    pub spend: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_hash: Option<String>,
}
impl bochi_ai_wire_meta::ResponsableData for VirtualKeyInfoData {}

// Persisted keys can omit optional fields. The info endpoint retains explicit nulls.
#[derive(Deserialize, Serialize)]
pub struct VirtualKeyInfoFieldsData {
    pub id: String,
    pub key_alias: String,
    pub team_id: String,
    pub models: Vec<String>,
    pub blocked: bool,
    pub revoked: bool,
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
    pub max_budget: Option<Option<f64>>,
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
    pub expires: Option<Option<DateTime<Utc>>>,
    #[serde(
        default,
        deserialize_with = "deserialize_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub created_at: Option<Option<DateTime<Utc>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret_hint: Option<String>,
}

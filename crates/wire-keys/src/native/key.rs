use bochi_ai_wire_meta::ResponsableData;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct VirtualKeyData {
    pub key_id: String,
    pub key_alias: String,
    pub team_id: String,
    pub user_id: Option<String>,
    pub models: Vec<String>,
    pub max_budget_micros: Option<i64>,
    pub budget_id: Option<String>,
    pub expires_at: Option<DateTime<Utc>>,
    pub created_at: Option<DateTime<Utc>>,
    pub blocked: bool,
    pub revoked: bool,
    /// Derived from `revoked`, `expires_at` and `blocked`; clients never compute it.
    pub status: crate::KeyStatus,
    /// The bearer's scheme and last four characters, such as `sk-…91c2`.
    pub secret_hint: Option<String>,
}
impl From<crate::VirtualKeyData> for VirtualKeyData {
    fn from(key: crate::VirtualKeyData) -> Self {
        Self {
            status: crate::KeyStatus::of(&key, Utc::now()),
            secret_hint: key.secret_hint,
            key_id: key.id,
            key_alias: key.key_alias,
            team_id: key.team_id,
            user_id: key.user_id,
            models: key.models,
            max_budget_micros: key.max_budget.map(|usd| (usd * 1_000_000.0).round() as i64),
            budget_id: key.budget_id,
            expires_at: key.expires,
            created_at: key.created_at,
            blocked: key.blocked,
            revoked: key.revoked,
        }
    }
}
impl ResponsableData for VirtualKeyData {}

#[derive(Serialize, Deserialize)]
pub struct VirtualKeyInfoData {
    #[serde(default)]
    pub credential_fingerprint: Option<String>,
    pub version: i64,
    pub data: VirtualKeyData,
    pub spend_micros: i64,
}
impl ResponsableData for VirtualKeyInfoData {}

#[derive(Serialize, Deserialize)]
pub struct VirtualKeyIssuedData {
    pub key_id: String,
    pub version: i64,
    pub secret: String,
}
impl ResponsableData for VirtualKeyIssuedData {}

#[derive(Serialize, Deserialize)]
pub struct VirtualKeyRevisionData {
    pub key_id: String,
    pub version: i64,
}
impl ResponsableData for VirtualKeyRevisionData {}

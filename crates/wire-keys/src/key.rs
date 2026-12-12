use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct VirtualKeyData {
    pub id: String,
    pub user_id: Option<String>,
    pub key_alias: String,
    pub team_id: String,
    pub models: Vec<String>,
    pub max_budget: Option<f64>,
    pub budget_id: Option<String>,
    pub expires: Option<DateTime<Utc>>,
    #[serde(default)]
    pub created_at: Option<DateTime<Utc>>,
    pub blocked: bool,
    pub revoked: bool,
    /// Set when a secret is minted. Keys minted before hints existed have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret_hint: Option<String>,
}

impl bochi_ai_wire_meta::ResponsableData for VirtualKeyData {}

use super::VirtualKeyData;
use crate::KeyStatus;
use bochi_ai_wire_meta::ResponsableData;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// `GET /api/admin/keys` query. Unknown parameters are rejected.
#[derive(Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct VirtualKeyListParams {
    pub page: usize,
    pub page_size: usize,
    pub search: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub team_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<KeyStatus>,
    /// Keys capped by this budget policy.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub budget_id: Option<String>,
    /// Keys owned by this user.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
}
impl Default for VirtualKeyListParams {
    fn default() -> Self {
        Self {
            page: 1,
            page_size: 50,
            search: String::new(),
            team_id: None,
            status: None,
            budget_id: None,
            user_id: None,
        }
    }
}
impl VirtualKeyListParams {
    pub fn is_valid(&self) -> bool {
        (1..=1_000_000).contains(&self.page)
            && (1..=100).contains(&self.page_size)
            && self.search.len() <= 128
            && !self.search.chars().any(char::is_control)
            && [&self.team_id, &self.budget_id, &self.user_id]
                .into_iter()
                .flatten()
                .all(|id| !id.is_empty() && id.len() <= 128)
    }
}

/// One key list row: the key plus what the table shows without a per-row read.
#[derive(Clone, Serialize, Deserialize)]
pub struct VirtualKeyRowData {
    #[serde(flatten)]
    pub key: VirtualKeyData,
    /// Spend in the current calendar month (UTC), in micro-USD.
    pub spend_micros: i64,
    /// The tighter of the key's own cap and its budget policy's cap, in micro-USD.
    pub budget_limit_micros: Option<i64>,
    /// The newest request still kept by request retention.
    pub last_used_at: Option<DateTime<Utc>>,
}
impl ResponsableData for VirtualKeyRowData {}

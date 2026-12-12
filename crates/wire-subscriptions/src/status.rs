use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuotaWindowData {
    pub label: String,
    pub remaining_percent: f64,
    pub reset_at: i64,
    #[serde(default)]
    pub model_family: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubscriptionHealthData {
    pub expires_at: Option<i64>,
    pub checked_at: Option<i64>,
    pub cooldown_until: i64,
    pub refresh_alert: bool,
    pub expiry_warning: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubscriptionStatusData {
    pub id: String,
    pub windows: Vec<QuotaWindowData>,
    pub has_credential: bool,
    #[serde(default)]
    pub needs_sign_in: bool,
    pub last_error: Option<String>,
    #[serde(flatten)]
    pub health: Option<SubscriptionHealthData>,
}
impl SubscriptionStatusData {
    pub fn is_signin_required(&self) -> bool {
        self.needs_sign_in || !self.has_credential
    }
}

#[derive(Serialize, Deserialize)]
pub struct SubscriptionQuotaData {
    pub windows: Vec<QuotaWindowData>,
}

impl bochi_ai_wire_meta::ResponsableData for SubscriptionStatusData {}
impl bochi_ai_wire_meta::ResponsableData for SubscriptionQuotaData {}

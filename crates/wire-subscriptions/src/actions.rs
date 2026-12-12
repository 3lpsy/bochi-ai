use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum SubscriptionRefreshData {
    Refreshed,
}
impl bochi_ai_wire_meta::ResponsableData for SubscriptionRefreshData {}

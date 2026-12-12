use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BrowserRumConfigData {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    pub rum: Option<BrowserRumOptionsData>,
}
impl bochi_ai_wire_meta::ResponsableData for BrowserRumConfigData {}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BrowserRumOptionsData {
    pub enabled: bool,
    pub organization: String,
    pub client_token: String,
    pub site: String,
    pub service: String,
    pub env: String,
    pub session_sample_rate: u8,
    pub version: String,
}

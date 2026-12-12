use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ProviderConnectionTestData {
    Connected,
}
impl bochi_ai_wire_meta::ResponsableData for ProviderConnectionTestData {}

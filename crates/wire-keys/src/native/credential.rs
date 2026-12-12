use super::VirtualKeyStoreData;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ManagedVirtualKeyCredentialUpdateData {
    pub version: i64,
    pub secret: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<VirtualKeyStoreData>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_secret: Option<String>,
}

#[derive(Deserialize, Serialize)]
pub struct ManagedVirtualKeyCredentialData {
    pub key_id: String,
    pub version: i64,
    pub credential_fingerprint: String,
}
impl bochi_ai_wire_meta::ResponsableData for ManagedVirtualKeyCredentialData {}

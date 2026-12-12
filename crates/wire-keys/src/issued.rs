use crate::VirtualKeyData;
use serde::{Deserialize, Serialize};

/// Issuance and rotation return the new bearer once. The lookup response carries its hash.
#[derive(Deserialize, Serialize)]
pub struct VirtualKeyIssuedData {
    #[serde(flatten)]
    pub key_data: VirtualKeyData,
    pub key: String,
    pub token: String,
    pub key_hash: String,
}
impl bochi_ai_wire_meta::ResponsableData for VirtualKeyIssuedData {}

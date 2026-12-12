use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
pub struct VirtualKeyReferenceData {
    pub key: String,
}

#[derive(Deserialize, Serialize)]
pub struct VirtualKeyDeleteData {
    pub keys: Vec<String>,
}

#[derive(Deserialize, Serialize)]
pub struct VirtualKeyInfoParams {
    pub key: Option<String>,
}

#[derive(Deserialize, Serialize)]
pub struct VirtualKeyDeleteResultData {
    pub deleted_keys: Vec<String>,
}
impl bochi_ai_wire_meta::ResponsableData for VirtualKeyDeleteResultData {}

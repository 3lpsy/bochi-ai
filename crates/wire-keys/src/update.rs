use crate::VirtualKeyFields;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VirtualKeyUpdateData {
    pub key: String,
    #[serde(flatten)]
    pub fields: VirtualKeyFields,
}

use super::UserEditFields;
use bochi_ai_wire_meta::deserialize_present;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct UserStoreData {
    #[serde(
        default,
        deserialize_with = "deserialize_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub user_id: Option<String>,
    #[serde(flatten)]
    pub fields: UserEditFields,
}

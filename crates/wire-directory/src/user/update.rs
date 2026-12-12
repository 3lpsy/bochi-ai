use super::UserEditFields;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct UserUpdateData {
    pub user_id: String,
    #[serde(flatten)]
    pub fields: UserEditFields,
}

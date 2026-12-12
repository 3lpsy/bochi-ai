mod store;
pub use store::UserStoreData;
mod update;
pub use update::UserUpdateData;
mod edit_fields;
pub use edit_fields::UserEditFields;
mod delete;
pub use delete::UserDeleteData;

use bochi_ai_wire_session::ConsoleRole;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Serialize, Deserialize)]
pub struct UserData {
    pub user_id: String,
    pub user_role: ConsoleRole,
    pub team_id: Option<String>,
    #[serde(default)]
    pub disabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_email: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_alias: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_sign_in_at: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}
impl bochi_ai_wire_meta::ResponsableData for UserData {}

#[derive(Serialize, Deserialize)]
pub struct UserInfoData<T = UserData> {
    pub user_id: String,
    pub user_info: T,
}
impl bochi_ai_wire_meta::ResponsableData for UserInfoData {}

#[derive(Serialize, Deserialize)]
pub struct UserListData<T = UserData> {
    pub users: Vec<T>,
    pub total: u64,
    pub total_pages: u64,
    pub page: usize,
}
impl bochi_ai_wire_meta::ResponsableData for UserListData {}

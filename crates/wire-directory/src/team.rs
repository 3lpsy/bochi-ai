mod store;
pub use store::TeamStoreData;
mod update;
pub use update::TeamUpdateData;
mod edit_fields;
pub use edit_fields::TeamEditFields;
mod delete;
pub use delete::TeamDeleteData;

use bochi_ai_wire_session::ConsoleRole;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Serialize, Deserialize)]
pub struct TeamInfoData<T = TeamData> {
    pub team_id: String,
    pub team_info: T,
}
impl bochi_ai_wire_meta::ResponsableData for TeamInfoData {}

#[derive(Serialize, Deserialize)]
pub struct TeamData {
    pub team_id: String,
    pub team_alias: String,
    pub models: Vec<String>,
    pub max_budget: Option<f64>,
    pub budget_id: Option<String>,
    #[serde(default)]
    pub members_with_roles: Vec<TeamMemberData>,
    #[serde(default)]
    pub blocked: bool,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}
impl bochi_ai_wire_meta::ResponsableData for TeamData {}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TeamMemberData {
    pub user_id: String,
    pub role: ConsoleRole,
}

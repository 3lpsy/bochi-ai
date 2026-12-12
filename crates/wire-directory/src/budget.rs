mod store;
pub use store::BudgetStoreData;
mod update;
pub use update::BudgetUpdateData;
mod edit_fields;
pub use edit_fields::BudgetEditFields;
mod delete;
pub use delete::BudgetDeleteData;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Serialize, Deserialize)]
pub struct BudgetData {
    pub budget_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget_alias: Option<String>,
    pub max_budget: Option<f64>,
    pub soft_budget: Option<f64>,
    #[serde(default)]
    pub archived: bool,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}
impl bochi_ai_wire_meta::ResponsableData for BudgetData {}

use super::BudgetEditFields;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct BudgetUpdateData {
    pub budget_id: String,
    #[serde(flatten)]
    pub fields: BudgetEditFields,
}

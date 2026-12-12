use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
pub enum BudgetDeleteData {
    Many { budget_ids: Vec<String> },
    One { budget_id: String },
}

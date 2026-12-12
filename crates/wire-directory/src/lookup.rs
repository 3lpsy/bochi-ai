use bochi_ai_wire_meta::NumberedPageParams;
use serde::{Deserialize, Serialize};

#[derive(Default, Serialize, Deserialize)]
pub struct DirectoryListParams {
    pub team_id: Option<String>,
    pub user_id: Option<String>,
    pub key_alias: Option<String>,
    pub return_full_object: Option<bool>,
    #[serde(flatten)]
    pub page: NumberedPageParams,
}

#[derive(Serialize, Deserialize)]
pub struct TeamInfoParams {
    pub team_id: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub struct UserInfoParams {
    pub user_id: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
pub enum BudgetInfoRequestData<T = String> {
    Many { budgets: Vec<T> },
    One { budget_id: T },
}

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BudgetPreviewParams {
    pub key: String,
    pub estimate_micros: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetPreviewData {
    pub allowed: bool,
    pub key_spent_micros: i64,
    pub key_held_micros: i64,
    pub team_spent_micros: i64,
    pub team_held_micros: i64,
    pub key_limit_micros: Option<i64>,
    pub team_limit_micros: Option<i64>,
}

impl bochi_ai_wire_meta::ResponsableData for BudgetPreviewData {}

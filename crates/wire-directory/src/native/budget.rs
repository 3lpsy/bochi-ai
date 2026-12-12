use bochi_ai_wire_meta::deserialize_present;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BudgetData {
    #[serde(default)]
    pub name: Option<String>,
    /// Spend against the caps resets on this period's boundary.
    #[serde(default)]
    pub period: BudgetPeriod,
    pub max_budget_micros: Option<i64>,
    pub soft_budget_micros: Option<i64>,
    pub archived: bool,
}

/// Meters reset at the start of each calendar month in UTC; no other period exists yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BudgetPeriod {
    #[default]
    Monthly,
}
impl bochi_ai_wire_meta::RecordFields for BudgetData {}
impl bochi_ai_wire_meta::ResponsableData for BudgetData {}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BudgetEditData {
    #[serde(
        default,
        deserialize_with = "deserialize_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub name: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "deserialize_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub max_budget_micros: Option<Option<i64>>,
    #[serde(
        default,
        deserialize_with = "deserialize_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub soft_budget_micros: Option<Option<i64>>,
    #[serde(
        default,
        deserialize_with = "deserialize_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub archived: Option<bool>,
}

pub type BudgetStoreData = bochi_ai_wire_meta::RecordStoreData<BudgetEditData>;
pub type BudgetUpdateData = bochi_ai_wire_meta::RecordUpdateData<BudgetEditData>;

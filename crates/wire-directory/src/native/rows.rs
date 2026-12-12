use super::{BudgetData, TeamData};
use bochi_ai_wire_meta::RecordFields;
use serde::{Deserialize, Serialize};

/// A team plus its spend, so the list needs no per-row read.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TeamRowData {
    #[serde(flatten)]
    pub team: TeamData,
    /// Spend in the current calendar month (UTC), in micro-USD.
    pub spend_micros: i64,
}
impl RecordFields for TeamRowData {}
impl bochi_ai_wire_meta::ResponsableData for TeamRowData {}

/// A budget policy plus what it caps. The policy caps each key and team on its own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BudgetRowData {
    #[serde(flatten)]
    pub budget: BudgetData,
    /// Unrevoked keys that cite this budget.
    pub keys: u64,
    pub teams: u64,
    /// The highest current-month spend of any one capped key or team, in micro-USD.
    pub top_spend_micros: i64,
}
impl RecordFields for BudgetRowData {}
impl bochi_ai_wire_meta::ResponsableData for BudgetRowData {}

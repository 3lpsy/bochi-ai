use bochi_ai_webui_kit_table::TableRow;
use bochi_ai_wire_policy::{TeamPolicyConfigData, TeamPolicyData};
use std::collections::BTreeMap;

/// One policy with its team's name resolved, so cells stay plain functions.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PolicyRow {
    pub id: String,
    pub version: i64,
    pub team: String,
    pub limits: TeamPolicyConfigData,
}

impl TableRow for PolicyRow {
    fn key(&self) -> String {
        self.id.clone()
    }
}

impl PolicyRow {
    pub(crate) fn new(record: TeamPolicyData, teams: &BTreeMap<String, String>) -> Self {
        Self {
            team: teams
                .get(&record.id)
                .cloned()
                .unwrap_or_else(|| record.id.clone()),
            id: record.id,
            version: record.version,
            limits: record.data,
        }
    }
}

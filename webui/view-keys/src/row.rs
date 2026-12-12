use bochi_ai_webui_kit_table::TableRow;
use bochi_ai_wire_keys::{KeyStatus, native::VirtualKeyRowData};
use bochi_ai_wire_meta::RecordData;
use chrono::{DateTime, Utc};
use std::collections::BTreeMap;

/// Everything one key row shows, resolved before rendering so cells stay plain functions.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct KeyRow {
    pub id: String,
    pub version: i64,
    pub alias: String,
    pub team_id: String,
    pub team: String,
    pub status: KeyStatus,
    pub hint: Option<String>,
    pub spend_micros: i64,
    pub limit_micros: Option<i64>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub expires_at: Option<DateTime<Utc>>,
}

impl TableRow for KeyRow {
    fn key(&self) -> String {
        self.id.clone()
    }
}

impl KeyRow {
    pub(crate) fn new(
        record: RecordData<VirtualKeyRowData>,
        teams: &BTreeMap<String, String>,
    ) -> Self {
        let row = record.data;
        let key = row.key;
        Self {
            team: teams
                .get(&key.team_id)
                .cloned()
                .unwrap_or_else(|| key.team_id.clone()),
            id: key.key_id,
            version: record.version,
            alias: key.key_alias,
            team_id: key.team_id,
            status: key.status,
            hint: key.secret_hint,
            spend_micros: row.spend_micros,
            limit_micros: row.budget_limit_micros,
            last_used_at: row.last_used_at,
            expires_at: key.expires_at,
        }
    }
}

/// `*` grants whatever the team grants; say so instead of showing the wildcard.
pub(crate) fn model_labels(models: &[String]) -> Vec<String> {
    if models.iter().any(|m| m == "*" || m == "all-team-models") {
        vec!["All team models".into()]
    } else {
        models.to_vec()
    }
}

use bochi_ai_webui_kit_core::{Chips, Id, SpendMeter, StatusBadge, Tone};
use bochi_ai_webui_kit_table::{Column, TableRow};
use bochi_ai_webui_paths::Resource;
use bochi_ai_wire_directory::native::TeamRowData;
use bochi_ai_wire_meta::RecordData;
use dioxus::prelude::*;

/// What one team row shows.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TeamRow {
    pub id: String,
    pub version: i64,
    pub name: String,
    pub members: usize,
    pub models: Vec<String>,
    pub spend_micros: i64,
    pub limit_micros: Option<i64>,
    pub archived: bool,
}
impl TableRow for TeamRow {
    fn key(&self) -> String {
        self.id.clone()
    }
}
impl From<RecordData<TeamRowData>> for TeamRow {
    fn from(record: RecordData<TeamRowData>) -> Self {
        let team = record.data.team;
        Self {
            name: display_name(&team.name, &record.id),
            id: record.id,
            version: record.version,
            members: team.members.len(),
            models: model_labels(&team.models),
            spend_micros: record.data.spend_micros,
            limit_micros: team.max_budget_micros,
            archived: team.blocked,
        }
    }
}

pub(crate) fn display_name(name: &str, id: &str) -> String {
    if name.trim().is_empty() {
        id.to_owned()
    } else {
        name.to_owned()
    }
}
/// `*` grants every model the gateway serves.
pub(crate) fn model_labels(models: &[String]) -> Vec<String> {
    if models.iter().any(|m| m == "*") {
        vec!["All models".into()]
    } else {
        models.to_vec()
    }
}
pub(crate) fn status(archived: bool) -> (Tone, &'static str) {
    if archived {
        (Tone::Neutral, "Archived")
    } else {
        (Tone::Good, "Active")
    }
}

pub(crate) fn columns() -> Vec<Column<TeamRow>> {
    vec![
        Column::new("team", "Team", |row: &TeamRow| {
            rsx! {
                div { class: "cell-stack",
                    Link { class: "row-title", to: Resource::Teams.detail(&row.id), "{row.name}" }
                    Id { value: row.id.clone() }
                }
            }
        }),
        Column::new(
            "members",
            "Members",
            |row: &TeamRow| rsx! { "{row.members}" },
        )
        .end(),
        Column::new("models", "Model grants", |row: &TeamRow| {
            rsx! {
                Chips { items: row.models.clone(), mono: true }
            }
        }),
        Column::new("spend", "Spend this month", |row: &TeamRow| {
            rsx! {
                SpendMeter { used: row.spend_micros, limit: row.limit_micros }
            }
        }),
        Column::new("status", "Status", |row: &TeamRow| {
            let (tone, label) = status(row.archived);
            rsx! { StatusBadge { tone, label } }
        }),
    ]
}

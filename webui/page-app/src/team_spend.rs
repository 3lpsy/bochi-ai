use bochi_ai_webui_format::{money, number};
use bochi_ai_webui_kit_core::{EmptyState, IconName, StatusBadge, Time, Tone};
use bochi_ai_webui_kit_table::{Column, DataTable, Pager, TableRow, use_query_state};
use bochi_ai_wire_usage::SpendEntryData;
use chrono::{DateTime, Utc};
use dioxus::prelude::*;

const PAGE_SIZE: usize = 20;
const MAX_PAGE: usize = 1_000_000;

#[derive(Clone, PartialEq)]
struct SpendRow(SpendEntryData);
impl TableRow for SpendRow {
    fn key(&self) -> String {
        self.0.request_id.clone()
    }
}

fn at(row: &SpendRow) -> Option<DateTime<Utc>> {
    row.0
        .created_at
        .as_deref()
        .and_then(|at| DateTime::parse_from_rfc3339(at).ok())
        .map(|at| at.to_utc())
}

fn columns() -> Vec<Column<SpendRow>> {
    vec![
        Column::new(
            "time",
            "Time",
            |row: &SpendRow| rsx! { Time { at: at(row) } },
        ),
        Column::new("model", "Model", |row: &SpendRow| {
            rsx! { code { {bochi_ai_webui_format::or_empty(row.0.model.as_deref())} } }
        }),
        Column::new("status", "Status", |row: &SpendRow| match row.0.status {
            Some(code @ 200..300) => rsx! { StatusBadge { tone: Tone::Good, label: "{code}" } },
            Some(code) => rsx! { StatusBadge { tone: Tone::Bad, label: "{code}" } },
            None => rsx! { StatusBadge { tone: Tone::Neutral, label: "Pending" } },
        }),
        Column::new(
            "tokens",
            "Tokens",
            |row: &SpendRow| rsx! { {number(row.0.total_tokens)} },
        )
        .end(),
        Column::new(
            "spend",
            "Cost",
            |row: &SpendRow| rsx! { {money(row.0.spend_micros)} },
        )
        .end(),
    ]
}

/// A team admin's recent team requests with their cost.
#[component]
pub(crate) fn TeamSpend() -> Element {
    let mut page = use_query_state("spend_page", 1_usize);
    let current_page = move || page().clamp(1, MAX_PAGE);
    let mut report =
        use_resource(move || bochi_ai_webui_client_usage::spend(current_page(), PAGE_SIZE));
    let (rows, total, error) = match &*report.read() {
        None => (None, 0, None),
        Some(Err(e)) => (None, 0, Some(e.to_string())),
        Some(Ok(v)) => (
            Some(v.items.iter().cloned().map(SpendRow).collect()),
            v.total,
            None,
        ),
    };
    rsx! {
        h2 { class: "section-title", "Team requests" }
        DataTable {
            error,
            onretry: move |_| report.restart(),
            label: "Team requests",
            columns: columns(),
            rows,
            empty: rsx! { EmptyState { title: "No team requests yet", body: "Requests made with the team's keys show here.", icon: IconName::Info } },
        }
        Pager { page: current_page(), page_size: PAGE_SIZE, total, onpage: move |n: usize| page.set(n.clamp(1, MAX_PAGE)) }
    }
}

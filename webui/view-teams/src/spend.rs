use bochi_ai_webui_client::{ApiError, get_with_params};
use bochi_ai_webui_format::{money, number};
use bochi_ai_webui_kit_core::{EmptyState, Id, SpendMeter, Time};
use bochi_ai_webui_kit_table::{Column, DataTable, Pager, TableRow, use_query_state};
use bochi_ai_wire_usage::{SpendEntryData, SpendReportData, SpendReportParams};
use chrono::{DateTime, Utc};
use dioxus::prelude::*;

const PAGE_SIZE: usize = 25;

#[derive(Clone, Debug, PartialEq)]
struct Charge {
    id: String,
    at: Option<DateTime<Utc>>,
    key: Option<String>,
    model: String,
    tokens: i64,
    cost: i64,
}
impl TableRow for Charge {
    fn key(&self) -> String {
        self.id.clone()
    }
}
impl From<SpendEntryData> for Charge {
    fn from(entry: SpendEntryData) -> Self {
        Self {
            at: entry.created_at.as_deref().and_then(|t| t.parse().ok()),
            key: entry.key_id,
            model: entry.model.unwrap_or_default(),
            tokens: entry.total_tokens,
            cost: entry.spend_micros,
            id: entry.request_id,
        }
    }
}

async fn charges(team_id: String, page: usize) -> Result<SpendReportData, ApiError> {
    let params = SpendReportParams {
        team_id: Some(team_id),
        page,
        page_size: PAGE_SIZE,
        ..Default::default()
    };
    get_with_params("/api/spend", &params).await
}

/// The spend tab: this month against the limit, then the team's charges, newest first.
#[component]
pub(crate) fn TeamSpend(id: String, spend: i64, limit: Option<i64>) -> Element {
    let mut page = use_query_state("spend_page", 1_usize);
    let team = use_signal(|| id.clone());
    let mut report = use_resource(move || charges(team(), page()));
    let (total, error, rows) = match &*report.read() {
        None => (0, None, None),
        Some(Err(e)) => (0, Some(e.to_string()), None),
        Some(Ok(r)) => (
            r.total,
            None,
            Some(
                r.items
                    .iter()
                    .cloned()
                    .map(Charge::from)
                    .collect::<Vec<_>>(),
            ),
        ),
    };
    rsx! {
        div { class: "panel-grid",
            section { class: "panel stat",
                h2 { "Spend this month" }
                SpendMeter { used: spend, limit }
                p { class: "muted", "Counts every key of the team. Resets on the first of the month (UTC)." }
            }
        }
        DataTable {
            error,
            onretry: move |_| report.restart(),
            label: "Charges",
            columns: columns(),
            rows,
            empty: rsx! { EmptyState { title: "No charges yet", body: "Requests made with the team's keys appear here with their cost." } },
        }
        Pager { page: page(), page_size: PAGE_SIZE, total, onpage: move |n| page.set(n) }
    }
}

fn columns() -> Vec<Column<Charge>> {
    vec![
        Column::new("at", "Time", |c: &Charge| rsx! { Time { at: c.at } }),
        Column::new("key", "Key", |c: &Charge| match &c.key {
            Some(key) => rsx! { Id { value: key.clone() } },
            None => rsx! { span { class: "muted", {bochi_ai_webui_format::EMPTY} } },
        }),
        Column::new("model", "Model", |c: &Charge| rsx! { code { "{c.model}" } }),
        Column::new(
            "tokens",
            "Tokens",
            |c: &Charge| rsx! { "{number(c.tokens)}" },
        )
        .end(),
        Column::new("cost", "Cost", |c: &Charge| rsx! { "{money(c.cost)}" }).end(),
    ]
}

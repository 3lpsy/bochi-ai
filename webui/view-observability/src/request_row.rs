use super::lookups::Names;
use bochi_ai_webui_format::{EMPTY, PLAN_NOTE, charge, number};
use bochi_ai_webui_kit_core::{Id, StatusBadge, Time};
use bochi_ai_webui_kit_table::{Column, TableRow};
use bochi_ai_wire_usage::RequestLogSummaryData;
use chrono::{DateTime, Utc};
use dioxus::prelude::*;

/// One request log row with the key's alias and team's name resolved.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RequestRow {
    pub id: String,
    pub at: Option<DateTime<Utc>>,
    pub model: Option<String>,
    pub key_id: Option<String>,
    pub key: Option<String>,
    pub team: Option<String>,
    pub outcome: Option<String>,
    pub status: Option<i64>,
    pub input: Option<i64>,
    pub output: Option<i64>,
    pub spend: Option<i64>,
    pub plan: bool,
    pub duration: Option<i64>,
}

impl TableRow for RequestRow {
    fn key(&self) -> String {
        self.id.clone()
    }
}

impl RequestRow {
    pub(crate) fn new(row: RequestLogSummaryData, names: &Names) -> Self {
        Self {
            key: row.key.as_deref().map(|id| names.key(id)),
            team: row.team.as_deref().map(|id| names.team(id)),
            id: row.request_id,
            at: row.created_at,
            model: row.model,
            key_id: row.key,
            outcome: row.outcome,
            status: row.status,
            input: row.input_tokens,
            output: row.output_tokens,
            spend: row.spend_micros,
            plan: row.served_by_plan,
            duration: row.duration_ms,
        }
    }
}

pub(crate) fn columns() -> Vec<Column<RequestRow>> {
    vec![
        Column::new("time", "Time", |r: &RequestRow| rsx! { Time { at: r.at } }),
        Column::new("model", "Model", |r: &RequestRow| {
            text(r.model.as_deref(), true)
        }),
        Column::new("key", "Key", key),
        Column::new("team", "Team", |r: &RequestRow| {
            text(r.team.as_deref(), false)
        }),
        Column::new("status", "Status", status),
        Column::new("tokens", "Tokens", tokens).end().low(),
        Column::new("cost", "Cost", |r: &RequestRow| match r.spend {
            Some(micros) => {
                rsx! { span { title: if r.plan { PLAN_NOTE }, "{charge(micros, r.plan)}" } }
            }
            None => text(None, false),
        })
        .end(),
        Column::new("duration", "Duration", |r: &RequestRow| match r.duration {
            Some(ms) => rsx! { "{duration(ms)}" },
            None => text(None, false),
        })
        .end()
        .low(),
    ]
}

fn text(value: Option<&str>, mono: bool) -> Element {
    match value.filter(|v| !v.is_empty()) {
        Some(v) if mono => rsx! { code { class: "mono-cell", "{v}" } },
        Some(v) => rsx! { "{v}" },
        None => rsx! { span { class: "muted", "{EMPTY}" } },
    }
}

fn key(row: &RequestRow) -> Element {
    match (&row.key, &row.key_id) {
        (Some(alias), Some(id)) if alias != id => rsx! { span { title: "{id}", "{alias}" } },
        (_, Some(id)) => rsx! { Id { value: id.clone() } },
        _ => text(None, false),
    }
}

fn status(row: &RequestRow) -> Element {
    let (tone, label) = bochi_ai_webui_request_outcome::badge(row.outcome.as_deref(), row.status);
    rsx! {
        span { class: "status-cell",
            StatusBadge { tone, label }
            if let Some(code) = row.status {
                span { class: "muted", "{code}" }
            }
        }
    }
}

fn tokens(row: &RequestRow) -> Element {
    match (row.input, row.output) {
        (None, None) => text(None, false),
        (i, o) => rsx! {
            span { title: "Input → output tokens",
                "{number(i.unwrap_or(0))} "
                span { class: "muted", "→" }
                " {number(o.unwrap_or(0))}"
            }
        },
    }
}

/// "840 ms" under a second, "2.4 s" above, "3m 05s" past a minute.
pub(crate) fn duration(ms: i64) -> String {
    match ms {
        ..1_000 => format!("{ms} ms"),
        1_000..60_000 => format!("{:.1} s", ms as f64 / 1_000.0),
        _ => format!("{}m {:02}s", ms / 60_000, (ms % 60_000) / 1_000),
    }
}

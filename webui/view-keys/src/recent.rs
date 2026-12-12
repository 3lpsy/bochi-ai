use bochi_ai_webui_client_usage::request_logs;
use bochi_ai_webui_format::{PLAN_NOTE, charge, number};
use bochi_ai_webui_kit_core::{EmptyState, Time};
use bochi_ai_webui_kit_table::{Column, DataTable, TableRow};
use bochi_ai_webui_paths::{Resource, with_query};
use bochi_ai_webui_request_outcome::OutcomeBadge;
use bochi_ai_wire_usage::{RequestLogListParams, RequestLogSummaryData};
use dioxus::prelude::*;

#[derive(Clone, Debug, PartialEq)]
struct Recent(RequestLogSummaryData);

impl TableRow for Recent {
    fn key(&self) -> String {
        self.0.request_id.clone()
    }
}

/// The key's last 10 requests, each opening in the request log, and a link to all of them.
#[component]
pub(crate) fn RecentRequests(key_id: String) -> Element {
    let key = use_signal(|| key_id.clone());
    let mut list = use_resource(move || async move {
        let params = RequestLogListParams {
            page_size: 10,
            key: Some(key()),
            ..Default::default()
        };
        request_logs(&params).await
    });
    let (error, rows) = match &*list.read() {
        None => (None, None),
        Some(Err(e)) => (Some(e.to_string()), None),
        Some(Ok(page)) => (
            None,
            Some(page.items.iter().cloned().map(Recent).collect::<Vec<_>>()),
        ),
    };
    // The log widens its range for a filtered link, so an older request still shows.
    let all = with_query(&Resource::Requests.list(), &[("key", key_id.as_str())]);
    let all_rows = all.clone();
    rsx! {
        div { class: "section-bar",
            h2 { class: "section-title", "Recent requests" }
            Link { class: "button", to: all, "View all requests" }
        }
        DataTable {
            error,
            onretry: move |_| list.restart(),
            label: "Recent requests",
            columns: columns(),
            rows,
            onopen: move |row: Recent| { navigator().push(with_query(&all_rows, &[("request", row.0.request_id.as_str())])); },
            empty: rsx! { EmptyState { title: "No requests yet", body: "Requests made with this key appear here." } },
        }
    }
}

fn columns() -> Vec<Column<Recent>> {
    vec![
        Column::new(
            "time",
            "Time",
            |r: &Recent| rsx! { Time { at: r.0.created_at } },
        ),
        Column::new(
            "model",
            "Model",
            |r: &Recent| rsx! { code { class: "mono-cell", {r.0.model.clone().unwrap_or_default()} } },
        ),
        Column::new(
            "status",
            "Status",
            |r: &Recent| rsx! { OutcomeBadge { outcome: r.0.outcome.clone(), status: r.0.status } },
        ),
        Column::new("tokens", "Tokens", |r: &Recent| {
            let total = r.0.input_tokens.unwrap_or(0) + r.0.output_tokens.unwrap_or(0);
            rsx! { "{number(total)}" }
        })
        .end(),
        Column::new(
            "cost",
            "Cost",
            |r: &Recent| {
                let plan = r.0.served_by_plan;
                rsx! { span { title: if plan { PLAN_NOTE }, {charge(r.0.spend_micros.unwrap_or(0), plan)} } }
            },
        )
        .end(),
    ]
}

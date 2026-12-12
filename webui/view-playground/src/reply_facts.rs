use bochi_ai_webui_client_usage::request_detail;
use bochi_ai_webui_format::{charge, number};
use bochi_ai_webui_paths::{Resource, with_query};
use bochi_ai_wire_usage::RequestLogDetailData;
use dioxus::prelude::*;

const TRIES: u32 = 5;
const WAIT_MS: u32 = 800;

/// Tokens and cost of one reply, from its request log entry, and a link to that entry.
/// The gateway records a request as it finishes, so the first reads may find it still open.
#[component]
pub(crate) fn ReplyFacts(request_id: String) -> Element {
    let id = request_id.clone();
    let facts = use_resource(move || {
        let id = id.clone();
        async move { settled(&id).await }
    });
    let link = with_query(
        &Resource::Requests.list(),
        &[("request", request_id.as_str())],
    );
    let line = facts.read().clone().flatten().map(|row| summary(&row));
    rsx! {
        div { class: "chat-facts muted",
            if let Some(line) = line { span { "{line}" } }
            Link { to: link, "View request" }
        }
    }
}

async fn settled(id: &str) -> Option<RequestLogDetailData> {
    let mut last = None;
    for attempt in 0..TRIES {
        if attempt > 0 {
            gloo_timers::future::TimeoutFuture::new(WAIT_MS).await;
        }
        if let Ok(row) = request_detail(id).await {
            if row.data.outcome.is_some() {
                return Some(row.data);
            }
            last = Some(row.data);
        }
    }
    last
}

/// "1,204 in · 318 out · $0.0123", leaving out what the gateway did not record.
fn summary(row: &RequestLogDetailData) -> String {
    let mut parts = Vec::new();
    if let Some(n) = row.input_tokens {
        parts.push(format!("{} in", number(n)));
    }
    if let Some(n) = row.output_tokens {
        parts.push(format!("{} out", number(n)));
    }
    if let Some(micros) = row.spend_micros {
        parts.push(charge(micros, row.served_by_plan));
    }
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::summary;
    use bochi_ai_wire_usage::RequestLogDetailData;

    #[test]
    fn the_summary_lists_only_recorded_facts() {
        let mut row = RequestLogDetailData::default();
        assert_eq!(summary(&row), "");
        row.input_tokens = Some(1204);
        row.output_tokens = Some(318);
        row.spend_micros = Some(12_300);
        assert_eq!(
            summary(&row),
            format!(
                "1,204 in · 318 out · {}",
                bochi_ai_webui_format::money(12_300)
            )
        );
        (row.spend_micros, row.served_by_plan) = (Some(0), true);
        assert_eq!(summary(&row), "1,204 in · 318 out · Plan");
    }
}

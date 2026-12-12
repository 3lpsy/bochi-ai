use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_usage::request_logs;
use bochi_ai_webui_format::{PLAN_NOTE, charge, number};
use bochi_ai_webui_kit_core::{ErrorState, Skeleton, Time, now};
use bochi_ai_webui_paths::{Resource, with_param, with_query};
use bochi_ai_wire_usage::{
    RequestLogListParams, RequestLogSummaryData, RequestLogTotalsData, RequestOutcomeFilter,
};
use dioxus::prelude::*;

/// Whose traffic the panel counts.
#[derive(Clone, Debug, PartialEq)]
pub enum UsageScope {
    Account(String),
    Model(String),
}

impl UsageScope {
    fn params(&self) -> RequestLogListParams {
        let mut params = RequestLogListParams::default();
        match self {
            Self::Account(id) => params.account = Some(id.clone()),
            Self::Model(id) => params.model = Some(id.clone()),
        }
        params
    }
    fn filter(&self) -> (&'static str, &str) {
        match self {
            Self::Account(id) => ("account", id),
            Self::Model(id) => ("model", id),
        }
    }
}

struct Usage {
    requests: u64,
    failed: u64,
    totals: RequestLogTotalsData,
    last_failure: Option<RequestLogSummaryData>,
}

// Two counts over the last day; the failed page's first row is the newest failure.
async fn load(scope: UsageScope) -> Result<Usage, ApiError> {
    let all = RequestLogListParams {
        page_size: 1,
        since: Some(now() - chrono::Duration::hours(24)),
        ..scope.params()
    };
    let failed = RequestLogListParams {
        outcome: Some(RequestOutcomeFilter::Failed),
        ..all.clone()
    };
    let (all, failed) = (request_logs(&all).await?, request_logs(&failed).await?);
    Ok(Usage {
        requests: all.total,
        totals: all.totals,
        failed: failed.total,
        last_failure: failed.items.into_iter().next(),
    })
}

/// The account's or model's last 24 hours of traffic, like CLIProxyAPI's per-credential counts.
#[component]
pub fn DayUsage(scope: UsageScope) -> Element {
    // Reacts to a new scope, so moving between two models' pages reloads the counts.
    let current = scope.clone();
    let mut loaded = use_resource(use_reactive!(|current| load(current)));
    // The log opens on the same 24 hours the counts cover.
    let (name, value) = scope.filter();
    let all = with_query(
        &Resource::Requests.list(),
        &[(name, value), ("range", "24h")],
    );
    let failures = with_param(&all, "status", Some("failed"));
    let read = loaded.read();
    let usage = match &*read {
        None => return rsx! { div { class: "facts-row", for _ in 0..5 { div { Skeleton {} } } } },
        Some(Err(error)) => {
            return rsx! { ErrorState { message: error.to_string(), onretry: move |_| loaded.restart() } };
        }
        Some(Ok(usage)) => usage,
    };
    let rate = match usage.requests {
        0 => "No requests".to_owned(),
        n => format!("{:.1}% failed", usage.failed as f64 * 100.0 / n as f64),
    };
    let sums = usage.totals;
    // Plan traffic costs nothing, so a zero spend with plan requests reads "Plan".
    let plan = sums.plan_requests > 0;
    rsx! {
        div { class: "usage-panel",
            dl { class: "facts-row",
                div { dt { "Requests, last 24 hours" } dd { class: "stat-value", "{number(usage.requests as i64)}" } }
                div { dt { "Failed, last 24 hours" } dd { class: "stat-value", "{number(usage.failed as i64)}" } dd { class: "muted", "{rate}" } }
                div { dt { "Tokens, last 24 hours" }
                    dd { class: "stat-value", "{number(sums.input_tokens + sums.output_tokens)}" }
                    dd { class: "muted", {tokens_note(&sums)} }
                }
                div { dt { "Spend, last 24 hours" }
                    dd { class: "stat-value", title: if plan { PLAN_NOTE }, "{charge(sums.spend_micros, plan)}" }
                    if let Some(note) = plan_note(&sums, usage.requests) { dd { class: "muted", "{note}" } }
                }
                div { dt { "Last failure" }
                    dd {
                        match &usage.last_failure {
                            Some(row) => rsx! {
                                Link { to: with_query(&Resource::Requests.list(), &[("request", row.request_id.as_str())]),
                                    {row.outcome.clone().unwrap_or_else(|| "Failed".into())}
                                    if let Some(status) = row.status { " · HTTP {status}" }
                                }
                                " "
                                Time { at: row.created_at }
                            },
                            None => rsx! { span { class: "muted", "None in the last 24 hours" } },
                        }
                    }
                }
            }
            div { class: "page-actions",
                Link { class: "button", to: all, "View requests" }
                if usage.failed > 0 {
                    Link { class: "button", to: failures, "View failures" }
                }
            }
        }
    }
}

/// "1,200 in · 340 out".
fn tokens_note(sums: &RequestLogTotalsData) -> String {
    format!(
        "{} in · {} out",
        number(sums.input_tokens),
        number(sums.output_tokens)
    )
}

/// How much of the traffic a subscription plan covered, when some but not all of it was.
fn plan_note(sums: &RequestLogTotalsData, requests: u64) -> Option<String> {
    let plan = sums.plan_requests.max(0) as u64;
    (plan > 0 && (plan < requests || sums.spend_micros > 0)).then(|| {
        format!(
            "{} of {} on a plan",
            number(plan as i64),
            number(requests as i64)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sums(spend_micros: i64, plan_requests: i64) -> RequestLogTotalsData {
        RequestLogTotalsData {
            input_tokens: 1_200,
            output_tokens: 340,
            spend_micros,
            plan_requests,
        }
    }

    #[test]
    fn tokens_read_in_and_out() {
        assert_eq!(tokens_note(&sums(0, 0)), "1,200 in · 340 out");
    }

    #[test]
    fn the_plan_note_appears_only_for_mixed_traffic() {
        assert_eq!(plan_note(&sums(0, 0), 10), None, "metered only");
        assert_eq!(plan_note(&sums(0, 10), 10), None, "plan only reads Plan");
        assert_eq!(
            plan_note(&sums(250_000, 4), 1_010).as_deref(),
            Some("4 of 1,010 on a plan")
        );
    }
}

use super::{decision, lookups::Names, request_detail::ServedBy, request_row::duration};
use bochi_ai_webui_format::{EMPTY, PLAN_NOTE, absolute_time, charge, number};
use bochi_ai_webui_kit_core::{StatusBadge, Time};
use bochi_ai_webui_paths::{Resource, with_query};
use bochi_ai_wire_usage::RequestLogDetailData;
use dioxus::prelude::*;

/// The stored facts of one request. Names replace IDs where a lookup knows them.
#[component]
pub(crate) fn RequestFacts(
    id: String,
    row: RequestLogDetailData,
    names: Names,
    served: Option<ServedBy>,
    #[props(default = true)] show_capture_link: bool,
) -> Element {
    let (tone, label) = bochi_ai_webui_request_outcome::badge(row.outcome.as_deref(), row.status);
    let reason = row
        .outcome
        .as_deref()
        .and_then(bochi_ai_webui_request_outcome::explanation);
    let count = |v: Option<i64>| v.map(number).unwrap_or_else(|| EMPTY.into());
    let total = match (row.input_tokens, row.output_tokens) {
        (None, None) => None,
        (i, o) => Some(i.unwrap_or(0) + o.unwrap_or(0)),
    };
    let key = row
        .key
        .clone()
        .map(|id| (Resource::Keys.detail(&id), names.key(&id)));
    let team = row
        .team
        .clone()
        .map(|id| (Resource::Teams.detail(&id), names.team(&id)));
    let model = row
        .model
        .clone()
        .map(|id| (Resource::Models.detail(&id), id));
    // The drawer's own read names the record; the page's lookup covers it while that loads.
    let served = served.map(|s| (s.to, s.label)).or_else(|| {
        let id = row.account.clone().filter(|a| !a.is_empty())?;
        Some(match names.routes.get(&id) {
            Some(route) => (route.detail(&id), route.name.clone()),
            None => (String::new(), id),
        })
    });
    let steps = row
        .decisions
        .iter()
        .map(|step| decision::parse(step, &names))
        .collect::<Vec<_>>();
    rsx! {
        div { class: "drawer-status",
            StatusBadge { tone, label }
            if let Some(code) = row.status { span { class: "muted", "HTTP {code}" } }
            if let Some(at) = row.created_at {
                span { class: "muted", title: "{absolute_time(at)}", Time { at: Some(at) } }
            }
        }
        if let Some(reason) = reason {
            p { class: "notice bad", "{reason}" }
        }
        h3 { class: "drawer-section", "Request" }
        dl { class: "settings-list",
            div { dt { "Model" } dd { {link(model, true)} } }
            if let Some(upstream) = row.upstream_model.as_deref().filter(|u| Some(*u) != row.model.as_deref()) {
                div { dt { "Upstream model" } dd { {code(Some(upstream))} } }
            }
            div { dt { "Virtual key" } dd { {link(key, false)} } }
            div { dt { "Team" } dd { {link(team, false)} } }
            div { dt { "Served by" } dd { {link(served, false)} } }
            div { dt { "Endpoint" } dd { {code(row.path.as_deref())} } }
            div { dt { "Client" } dd { {code(row.client.as_deref())} } }
            if let Some(session) = row.session_id.as_deref() {
                div { dt { "Session" } dd { {code(Some(session))} } }
            }
        }
        h3 { class: "drawer-section", "Usage" }
        dl { class: "settings-list",
            div { dt { "Duration" } dd { {row.duration_ms.map(duration).unwrap_or_else(|| EMPTY.into())} } }
            div { dt { "Time to first token" } dd { title: "Streamed replies only",
                {row.ttft_ms.map(duration).unwrap_or_else(|| EMPTY.into())}
            } }
            div { dt { "Input tokens" } dd { "{count(row.input_tokens)}" } }
            div { dt { "Cached input" } dd { "{count(row.cached_tokens)}" } }
            div { dt { "Output tokens" } dd { "{count(row.output_tokens)}" } }
            div { dt { "Total tokens" } dd { "{count(total)}" } }
            div { dt { "Cost" } dd {
                span { title: if row.served_by_plan { PLAN_NOTE },
                    {row.spend_micros.map(|m| charge(m, row.served_by_plan)).unwrap_or_else(|| EMPTY.into())}
                }
                if row.estimated_charge {
                    span { class: "muted", title: "Tokens were not reported, so the reserved amount was charged.", " estimated" }
                }
            } }
        }
        if !row.decisions.is_empty() {
            h3 { class: "drawer-section", "Routing" }
            ol { class: "decisions",
                for (i, step) in steps.iter().enumerate() {
                    li { key: "{i}",
                        if let Some((id, route)) = step.subject {
                            Link { to: route.detail(id), title: "{id}", "{route.name}" }
                            ": "
                        }
                        "{step.text}"
                    }
                }
            }
        }
        if show_capture_link {
            h3 { class: "drawer-section", "Request and response" }
            p { class: "muted drawer-note",
                "When full request logging is enabled, "
                Link { to: with_query("/requests/full", &[("capture", &id)]), "open the captured bodies" }
                " for this request."
            }
        }
    }
}

/// A link with its label, plain text when there is no target, or a dash when unknown.
fn link(target: Option<(String, String)>, mono: bool) -> Element {
    match target {
        Some((to, label)) if !to.is_empty() => rsx! {
            Link { class: if mono { "mono-cell" } else { "" }, to, "{label}" }
        },
        Some((_, label)) => rsx! { "{label}" },
        None => rsx! { span { class: "muted", "{EMPTY}" } },
    }
}

fn code(value: Option<&str>) -> Element {
    match value.filter(|v| !v.is_empty()) {
        Some(v) => rsx! { code { class: "mono-cell", "{v}" } },
        None => rsx! { span { class: "muted", "{EMPTY}" } },
    }
}

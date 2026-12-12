use super::headroom::Headroom;
use super::leaders::Leaders;
use super::summary::{error_rate, leaders, month_start, totals};
use bochi_ai_webui_client_records::lookups;
use bochi_ai_webui_format::{money, number};
use bochi_ai_webui_kit_core::{ErrorState, Icon, IconName, PageHeader, StatCard, StatGrid, now};
use bochi_ai_webui_kit_form::{Choice, Segmented};
use bochi_ai_webui_paths::{Resource, param, with_param};
use dioxus::prelude::*;
use std::collections::BTreeMap;

const WINDOWS: [(u32, &str, &str); 3] = [
    (60, "1h", "last hour"),
    (360, "6h", "last 6 hours"),
    (1440, "24h", "last 24 hours"),
];

/// `/`: this month's spend and leaders, live traffic for a short window, and subscription headroom.
/// The window drives only the traffic cards, so each card names its own range.
#[component]
pub fn Overview() -> Element {
    let window = use_memo(move || {
        let range = param(&router().full_route_string(), "range");
        WINDOWS
            .iter()
            .copied()
            .find(|w| Some(w.1) == range.as_deref())
            .unwrap_or(WINDOWS[2])
    });
    let mut traffic = use_resource(move || bochi_ai_webui_client_usage::overview(window().0));
    let mut month = use_resource(|| async {
        let today = now().date_naive();
        bochi_ai_webui_client_usage::usage(month_start(today), today).await
    });
    let aliases = use_resource(|| async {
        lookups::all_keys(None).await.map(|rows| {
            rows.into_iter()
                .map(|row| (row.data.key.key_id, row.data.key.key_alias))
                .collect::<BTreeMap<_, _>>()
        })
    });
    let span = window().2;
    let live = traffic
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned();
    let rows = month
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .map(|u| u.rows.clone());
    let month_totals = rows.as_deref().map(totals);
    let models = rows.as_deref().map(|rows| leaders(rows, |r| &r.model, 5));
    let top_keys = rows.as_deref().map(|rows| leaders(rows, |r| &r.key, 5));
    let names = aliases
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned()
        .unwrap_or_default();
    let failure = traffic
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().err().map(ToString::to_string))
        .or_else(|| {
            month
                .read()
                .as_ref()
                .and_then(|r| r.as_ref().err().map(ToString::to_string))
        });
    rsx! {
        PageHeader {
            title: "Overview",
            subtitle: format!("Spend and leaders for this month. Traffic for the {span}."),
            actions: rsx! {
                Segmented {
                    label: "Traffic window",
                    value: window().1.to_owned(),
                    options: WINDOWS.iter().map(|w| Choice::new(w.1, w.1)).collect::<Vec<_>>(),
                    onchange: move |v: String| {
                        navigator().replace(with_param(&history().current_route(), "range", (v != "24h").then_some(v.as_str())));
                    },
                }
                button {
                    class: "icon-button",
                    r#type: "button",
                    title: "Refresh",
                    aria_label: "Refresh",
                    onclick: move |_| {
                        traffic.restart();
                        month.restart();
                    },
                    Icon { name: IconName::Rotate }
                }
            },
        }
        if let Some(message) = failure {
            ErrorState { message, onretry: move |_| { traffic.restart(); month.restart(); } }
        }
        StatGrid {
            StatCard {
                label: "Spend this month",
                value: month_totals.as_ref().map(|t| money(t.spend_micros)),
                note: "Metered providers only",
            }
            StatCard {
                label: format!("Spend, {span}"),
                value: live.as_ref().map(|t| money(t.spend_micros)),
                note: "Metered providers only",
            }
            StatCard {
                label: format!("Requests, {span}"),
                value: live.as_ref().map(|t| number(t.requests)),
                note: month_totals.as_ref().map(|t| format!("{} this month", number(t.requests))),
            }
            StatCard {
                label: format!("Error rate, {span}"),
                value: live.as_ref().map(|t| error_rate(t.requests, t.successful)),
                note: live.as_ref().map(|t| format!("{} failed", number(t.requests - t.successful))),
            }
            StatCard {
                label: format!("Tokens, {span}"),
                value: live.as_ref().map(|t| number(t.input_tokens + t.output_tokens)),
                note: live.as_ref().map(|t| format!("{} in · {} out", number(t.input_tokens), number(t.output_tokens))),
            }
        }
        super::traffic::Traffic { data: live, span }
        div { class: "overview-grid",
            Leaders {
                title: "Top models this month",
                noun: "Model",
                more: "/usage",
                rows: models,
                label: move |id: String| (id.clone(), Some(Resource::Models.detail(&id))),
            }
            Leaders {
                title: "Top keys this month",
                noun: "Key",
                more: "/usage",
                rows: top_keys,
                label: move |id: String| (names.get(&id).cloned().unwrap_or_else(|| id.clone()), Some(Resource::Keys.detail(&id))),
            }
            Headroom {}
        }
    }
}

use super::label::window_label;
use super::named::Named;
use bochi_ai_webui_kit_core::{Icon, IconName, now};
use chrono::{DateTime, Days};
use dioxus::prelude::*;

/// Every window reset in a seven-day range, earliest first, with week paging.
#[component]
pub(crate) fn Timeline(accounts: Vec<Named>, query: String) -> Element {
    let today = now().date_naive();
    let mut start = use_signal(|| today);
    let end = start() + Days::new(6);
    let mut resets = accounts
        .iter()
        .filter(|a| a.matches(&query))
        .flat_map(|a| {
            a.status
                .windows
                .iter()
                .map(move |w| (a.status.id.clone(), a.name.clone(), w))
        })
        .filter_map(|(id, name, w)| {
            let at = DateTime::from_timestamp(w.reset_at, 0)?;
            (start()..=end)
                .contains(&at.date_naive())
                .then(|| (at, id, name, window_label(&w.label), w.remaining_percent))
        })
        .collect::<Vec<_>>();
    resets.sort_by_key(|(at, ..)| *at);
    let range = format!("{} – {} UTC", start().format("%d %b"), end.format("%d %b"));
    rsx! {
        div { class: "section-head",
            h2 { class: "section-title", "Resets" }
            div { class: "page-actions",
                span { class: "muted", {range} }
                button { class: "icon-button", r#type: "button", aria_label: "Previous week", onclick: move |_| start.set(start() - Days::new(7)),
                    span { class: "flip", Icon { name: IconName::ChevronRight } }
                }
                button { class: "button", r#type: "button", onclick: move |_| start.set(today), "This week" }
                button { class: "icon-button", r#type: "button", aria_label: "Next week", onclick: move |_| start.set(start() + Days::new(7)),
                    Icon { name: IconName::ChevronRight }
                }
            }
        }
        if resets.is_empty() {
            p { class: "muted", "No windows reset in this week." }
        } else {
            div { class: "table-wrap",
                table { class: "data-table", aria_label: "Resets",
                    thead { tr { th { scope: "col", "When" } th { scope: "col", "Account" } th { scope: "col", "Window" } th { scope: "col", class: "end", "Left now" } } }
                    tbody {
                        for (at, id, name, label, left) in resets {
                            tr { key: "{id}-{label}-{at.timestamp()}",
                                td { time { datetime: at.to_rfc3339(), {at.format("%a %d %b · %H:%M").to_string()} } }
                                td { "{name}" }
                                td { "{label}" }
                                td { class: "end", "{left:.0}%" }
                            }
                        }
                    }
                }
            }
        }
    }
}

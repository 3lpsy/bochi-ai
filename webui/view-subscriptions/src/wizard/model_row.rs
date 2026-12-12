use super::candidates::{Candidate, Standing};
use bochi_ai_webui_kit_core::{Icon, IconName, StatusBadge, Tone};
use bochi_ai_webui_kit_form::Checkbox;
use bochi_ai_webui_kit_table::{MenuItem, OverflowMenu};
use dioxus::prelude::*;
use std::collections::HashMap;

/// What a row's action does to an existing model.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Move {
    /// Route the model to this pool.
    Here,
    /// Route it here and keep this provider as the pool's metered fallback.
    Fallback(String),
    /// Leave it on its pool and create this plan-suffixed copy here.
    Copy(String),
}

/// One model: a box for a new one, its route and one action for one that exists.
#[component]
pub(super) fn Row(
    candidate: Candidate,
    standing: Standing,
    names: HashMap<String, String>,
    plan_alias: Option<String>,
    fallback: Option<String>,
    ready: bool,
    checked: bool,
    busy: bool,
    ontoggle: EventHandler<bool>,
    onedit: EventHandler<()>,
    onmove: EventHandler<Move>,
) -> Element {
    let c = candidate;
    let name_of = |target: &str| {
        names
            .get(target)
            .cloned()
            .unwrap_or_else(|| target.to_owned())
    };
    let label = rsx! {
        span { class: "cell-stack",
            strong { "{c.name}" }
            span { class: "muted mono", "{c.id}" }
        }
    };
    match standing {
        Standing::New if ready => rsx! {
            Checkbox { checked, disabled: busy, onchange: move |on| ontoggle.call(on), {label} }
        },
        // No preset gives its limits, or the pool's fallback needs prices it lacks.
        Standing::New => {
            let action = if c.limits.is_some() {
                "Set prices"
            } else {
                "Set limits"
            };
            rsx! {
                {label}
                button { r#type: "button", class: "button small", disabled: busy, onclick: move |_| onedit.call(()),
                    Icon { name: IconName::Pencil } "{action}"
                }
            }
        }
        Standing::OnPool(alias) => rsx! {
            span { class: "cell-stack",
                strong { "{c.name}" }
                span { class: "muted mono", "{alias}" }
            }
            StatusBadge { tone: Tone::Good, label: "On this pool" }
        },
        Standing::Elsewhere(target) if target.starts_with("pool:") => {
            let place = name_of(&target);
            rsx! {
                span { class: "cell-stack",
                    strong { "{c.name}" }
                    span { class: "muted", "Served by the {place} pool" }
                }
                if let Some(alias) = plan_alias {
                    button { r#type: "button", class: "button small", disabled: busy,
                        title: "Keeps {c.id} on {place} and adds a copy on this pool.",
                        onclick: move |_| onmove.call(Move::Copy(alias.clone())),
                        Icon { name: IconName::Plus } "Add as {alias}"
                    }
                }
            }
        }
        Standing::Elsewhere(target) => {
            let place = name_of(&target);
            let items = fallback
                .map(|provider| {
                    let label = format!("Route here, {place} as fallback");
                    vec![MenuItem::new(label, IconName::Plus, move |_| {
                        onmove.call(Move::Fallback(provider.clone()));
                    })]
                })
                .unwrap_or_default();
            rsx! {
                span { class: "cell-stack",
                    strong { "{c.name}" }
                    span { class: "muted", "Uses {place}" }
                }
                div { class: "row-actions",
                    button { r#type: "button", class: "button small", disabled: busy, onclick: move |_| onmove.call(Move::Here), "Route here" }
                    if !items.is_empty() {
                        OverflowMenu { label: "More for {c.id}", items }
                    }
                }
            }
        }
    }
}

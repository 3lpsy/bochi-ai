use bochi_ai_webui_format::money;
use bochi_ai_webui_kit_core::Chips;
use bochi_ai_webui_paths::Resource;
use dioxus::prelude::*;

/// The settings tab: what the team form edits, read-only.
#[component]
pub(crate) fn Settings(
    id: String,
    name: String,
    models: Vec<String>,
    limit: Option<i64>,
    budget: Option<(String, String)>,
) -> Element {
    rsx! {
        dl { class: "settings-list",
            div { dt { "Name" } dd { "{name}" } }
            div { dt { "Model grants" } dd { Chips { items: models, max: 20, mono: true } } }
            div { dt { "Monthly limit" } dd { {limit.map_or_else(|| "No limit".into(), money)} } }
            div { dt { "Budget" } dd {
                match budget {
                    Some((budget_id, shown)) => rsx! { Link { to: Resource::Budgets.detail(&budget_id), "{shown}" } },
                    None => rsx! { "None" },
                }
            } }
        }
        Link { class: "button", to: Resource::Teams.edit(&id), "Edit settings" }
    }
}

use super::row::ProviderRow;
use bochi_ai_webui_kit_core::{Chip, Id, StatusBadge, Tone};
use bochi_ai_webui_kit_table::Column;
use bochi_ai_webui_paths::Resource;
use dioxus::prelude::*;

pub(crate) fn columns() -> Vec<Column<ProviderRow>> {
    vec![
        Column::new("provider", "Provider", provider).sorted(|a, b| a.name.cmp(&b.name)),
        Column::new("type", "Type", |row: &ProviderRow| rsx! { "{row.catalog}" })
            .sorted(|a, b| a.catalog.cmp(&b.catalog)),
        Column::new("endpoint", "Endpoint", endpoint).low(),
        Column::new(
            "access",
            "Access",
            |row: &ProviderRow| rsx! { "{row.access}" },
        ),
        Column::new("billing", "Billing", billing).sorted(|a, b| a.metered.cmp(&b.metered)),
        Column::new("status", "Status", status).sorted(|a, b| b.enabled.cmp(&a.enabled)),
    ]
}

fn provider(row: &ProviderRow) -> Element {
    rsx! {
        div { class: "cell-stack",
            Link { class: "row-title", to: Resource::Providers.detail(&row.id), "{row.name}" }
            Id { value: row.id.clone() }
        }
    }
}

fn endpoint(row: &ProviderRow) -> Element {
    match &row.base_url {
        Some(url) => rsx! { code { class: "cell-url", title: "{url}", "{url}" } },
        None => rsx! { span { class: "muted", "Built in" } },
    }
}

fn billing(row: &ProviderRow) -> Element {
    rsx! { Chip { label: if row.metered { "Metered" } else { "Flat" } } }
}

pub(crate) fn status(row: &ProviderRow) -> Element {
    if row.enabled {
        rsx! { StatusBadge { tone: Tone::Good, label: "Enabled" } }
    } else {
        rsx! { StatusBadge { tone: Tone::Neutral, label: "Disabled" } }
    }
}

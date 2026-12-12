use super::{
    presets::capability_label,
    row::ModelRow,
    target::TargetKind,
    units::{per_million, tokens},
};
use bochi_ai_webui_kit_core::{Chips, StatusBadge};
use bochi_ai_webui_kit_table::Column;
use bochi_ai_webui_paths::Resource;
use dioxus::prelude::*;

pub(crate) fn columns() -> Vec<Column<ModelRow>> {
    vec![
        Column::new("model", "Model", model).sorted(|a, b| a.id.cmp(&b.id)),
        Column::new("target", "Target", target).sorted(|a, b| a.target_name.cmp(&b.target_name)),
        Column::new(
            "context",
            "Context",
            |row: &ModelRow| rsx! { "{tokens(row.model.max_input_tokens)}" },
        )
        .sorted(|a, b| a.model.max_input_tokens.cmp(&b.model.max_input_tokens))
        .end(),
        Column::new(
            "output",
            "Max output",
            |row: &ModelRow| rsx! { "{tokens(row.model.max_output_tokens)}" },
        )
        .sorted(|a, b| a.model.max_output_tokens.cmp(&b.model.max_output_tokens))
        .end(),
        Column::new("input", "Input / 1M", |row: &ModelRow| {
            price(row, row.model.input_micros_per_million)
        })
        .sorted(|a, b| {
            a.model
                .input_micros_per_million
                .cmp(&b.model.input_micros_per_million)
        })
        .end(),
        Column::new("output-price", "Output / 1M", |row: &ModelRow| {
            price(row, row.model.output_micros_per_million)
        })
        .sorted(|a, b| {
            a.model
                .output_micros_per_million
                .cmp(&b.model.output_micros_per_million)
        })
        .end(),
        Column::new("capabilities", "Capabilities", |row: &ModelRow| {
            rsx! {
                Chips { items: row.model.capabilities.iter().map(|c| capability_label(*c).to_string()).collect::<Vec<_>>() }
            }
        }),
        Column::new("status", "Status", |row: &ModelRow| {
            let (tone, label) = row.health.badge();
            rsx! { StatusBadge { tone, label } }
        })
        .sorted(|a, b| a.health.badge().1.cmp(b.health.badge().1)),
    ]
}

fn model(row: &ModelRow) -> Element {
    rsx! {
        div { class: "cell-stack",
            Link { class: "row-title", to: Resource::Models.detail(&row.id), "{row.id}" }
            code { class: "cell-sub", title: "Upstream model", "{row.model.upstream_model}" }
        }
    }
}

fn target(row: &ModelRow) -> Element {
    let Some(target) = &row.target else {
        return rsx! { span { class: "muted", "{row.target_name}" } };
    };
    let (kind, to) = match target.kind() {
        TargetKind::Provider => ("Provider", Resource::Providers.detail(target.id())),
        TargetKind::Pool => ("Pool", Resource::Pools.detail(target.id())),
    };
    rsx! {
        div { class: "cell-stack",
            Link { class: "row-link", to, onclick: move |e: MouseEvent| e.stop_propagation(), "{row.target_name}" }
            span { class: "cell-sub", "{kind}" }
        }
    }
}

fn price(row: &ModelRow, micros: i64) -> Element {
    if row.is_covered() {
        rsx! { span { class: "muted", title: "Covered by the subscription", "Subscription" } }
    } else if micros == 0 {
        rsx! { span { class: "muted", "{per_million(micros)}" } }
    } else {
        rsx! { "{per_million(micros)}" }
    }
}

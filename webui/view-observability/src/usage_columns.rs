use super::usage_report::GroupRow;
use bochi_ai_webui_format::{charge, number};
use bochi_ai_webui_kit_core::Id;
use bochi_ai_webui_kit_table::Column;
use dioxus::prelude::*;

pub(crate) fn columns(label: &'static str) -> Vec<Column<GroupRow>> {
    vec![
        Column::new("group", label, name).sorted(|a, b| a.name.cmp(&b.name)),
        Column::new(
            "requests",
            "Requests",
            |r: &GroupRow| rsx! { "{number(r.requests)}" },
        )
        .sorted(|a, b| a.requests.cmp(&b.requests))
        .end(),
        Column::new(
            "input",
            "Input tokens",
            |r: &GroupRow| rsx! { "{number(r.input)}" },
        )
        .sorted(|a, b| a.input.cmp(&b.input))
        .end(),
        Column::new(
            "output",
            "Output tokens",
            |r: &GroupRow| rsx! { "{number(r.output)}" },
        )
        .sorted(|a, b| a.output.cmp(&b.output))
        .end(),
        Column::new(
            "spend",
            "Spend",
            |r: &GroupRow| rsx! { "{charge(r.spend, r.plan > 0)}" },
        )
        .sorted(|a, b| a.spend.cmp(&b.spend))
        .end(),
        Column::new("share", "Share", share)
            .sorted(|a, b| a.share.total_cmp(&b.share))
            .end(),
    ]
}

fn name(row: &GroupRow) -> Element {
    if row.name == row.id {
        return rsx! { code { class: "mono-cell", "{row.name}" } };
    }
    rsx! {
        div { class: "cell-stack",
            span { class: "row-name", "{row.name}" }
            Id { value: row.id.clone() }
        }
    }
}

fn share(row: &GroupRow) -> Element {
    rsx! {
        span { class: "share-cell",
            span { class: "meter", i { style: "width:{row.share:.1}%" } }
            "{row.share:.0}%"
        }
    }
}

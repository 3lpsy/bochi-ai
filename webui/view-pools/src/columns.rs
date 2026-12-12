use super::row::PoolRow;
use bochi_ai_webui_kit_core::Id;
use bochi_ai_webui_kit_table::Column;
use bochi_ai_webui_paths::Resource;
use dioxus::prelude::*;

pub(crate) fn columns() -> Vec<Column<PoolRow>> {
    vec![
        Column::new("pool", "Pool", pool).sorted(|a, b| a.name.cmp(&b.name)),
        Column::new(
            "provider",
            "Provider",
            |row: &PoolRow| rsx! { "{row.provider}" },
        )
        .sorted(|a, b| a.provider.cmp(&b.provider)),
        Column::new("plan", "Plan", |row: &PoolRow| rsx! { "{row.plan}" })
            .sorted(|a, b| a.plan.cmp(b.plan)),
        Column::new(
            "strategy",
            "Balancing",
            |row: &PoolRow| rsx! { "{row.strategy}" },
        ),
        Column::new(
            "members",
            "Accounts",
            |row: &PoolRow| rsx! { "{row.members}" },
        )
        .sorted(|a, b| a.members.cmp(&b.members))
        .end(),
        Column::new("fallback", "Fallback", fallback),
    ]
}

fn pool(row: &PoolRow) -> Element {
    rsx! {
        div { class: "cell-stack",
            Link { class: "row-title", to: Resource::Pools.detail(&row.id), "{row.name}" }
            if row.name != row.id {
                Id { value: row.id.clone() }
            }
        }
    }
}

fn fallback(row: &PoolRow) -> Element {
    match &row.fallback {
        Some(name) => rsx! { "{name}" },
        None => rsx! { span { class: "muted", "None" } },
    }
}

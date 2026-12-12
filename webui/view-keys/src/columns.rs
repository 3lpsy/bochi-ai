use super::{row::KeyRow, status::StatusView};
use bochi_ai_webui_format::money;
use bochi_ai_webui_kit_core::{Id, SpendMeter, StatusBadge, Time};
use bochi_ai_webui_kit_table::Column;
use bochi_ai_webui_paths::Resource;
use dioxus::prelude::*;

/// The key table's columns. `with_team` drops the team column where the page is one team's.
pub(crate) fn columns(with_team: bool) -> Vec<Column<KeyRow>> {
    let mut columns = vec![Column::new("key", "Key", key)];
    if with_team {
        columns.push(Column::new("team", "Team", |row: &KeyRow| rsx! { "{row.team}" }).low());
    }
    columns.extend([
        Column::new("status", "Status", status),
        Column::new("secret", "Secret", secret).low(),
        Column::new("spend", "Spend this month", |row: &KeyRow| {
            match row.limit_micros.filter(|cap| *cap > 0) {
                Some(cap) => rsx! { SpendMeter { used: row.spend_micros, limit: Some(cap) } },
                // An empty track reads as 0% of a cap, so an uncapped key shows text only.
                None => rsx! { div { class: "spend", span { {money(row.spend_micros)} span { class: "muted", " · No limit" } } } },
            }
        }),
        Column::new(
            "used",
            "Last used",
            |row: &KeyRow| rsx! { Time { at: row.last_used_at, never: "Never" } },
        )
        .low(),
        Column::new(
            "expires",
            "Expires",
            |row: &KeyRow| rsx! { Time { at: row.expires_at, never: "Never" } },
        )
        .low(),
    ]);
    columns
}

fn key(row: &KeyRow) -> Element {
    rsx! {
        div { class: "cell-stack",
            Link { class: "row-title", to: Resource::Keys.detail(&row.id), "{row.alias}" }
            Id { value: row.id.clone() }
        }
    }
}

fn status(row: &KeyRow) -> Element {
    rsx! { StatusBadge { tone: row.status.tone(), label: row.status.label() } }
}

fn secret(row: &KeyRow) -> Element {
    match &row.hint {
        Some(hint) => {
            rsx! { span { class: "hint-mono", title: "The secret's prefix and last four characters", "{hint}" } }
        }
        None => rsx! { span { class: "muted", {bochi_ai_webui_format::EMPTY} } },
    }
}

use super::row::PolicyRow;
use bochi_ai_webui_format::number;
use bochi_ai_webui_kit_core::{Id, StatusBadge, Tone};
use bochi_ai_webui_kit_table::Column;
use bochi_ai_webui_paths::Resource;
use dioxus::prelude::*;

pub(crate) fn columns() -> Vec<Column<PolicyRow>> {
    vec![
        Column::new("team", "Team", team).sorted(|a, b| a.team.cmp(&b.team)),
        Column::new(
            "rpm",
            "Requests / min",
            |r: &PolicyRow| rsx! { {limit(r.limits.rpm)} },
        )
        .sorted(|a, b| cap(a.limits.rpm).cmp(&cap(b.limits.rpm)))
        .end(),
        Column::new(
            "tpm",
            "Tokens / min",
            |r: &PolicyRow| rsx! { {limit(r.limits.tpm)} },
        )
        .sorted(|a, b| cap(a.limits.tpm).cmp(&cap(b.limits.tpm)))
        .end(),
        Column::new(
            "concurrency",
            "Concurrent",
            |r: &PolicyRow| rsx! { {limit(r.limits.concurrency)} },
        )
        .sorted(|a, b| cap(a.limits.concurrency).cmp(&cap(b.limits.concurrency)))
        .end(),
        Column::new(
            "retries",
            "Retries",
            |r: &PolicyRow| rsx! { "{r.limits.retries}" },
        )
        .end(),
        Column::new("hosted", "Hosted fallback", |r: &PolicyRow| {
            switch(r.limits.allow_hosted)
        }),
        Column::new("guard", "Credential guard", |r: &PolicyRow| {
            switch(r.limits.guard_credentials)
        }),
    ]
}

fn team(row: &PolicyRow) -> Element {
    rsx! {
        div { class: "cell-stack",
            Link { class: "row-title", to: Resource::Policies.detail(&row.id), "{row.team}" }
            Id { value: row.id.clone() }
        }
    }
}

/// On and Off read faster than Yes and No in a column of switches.
pub(crate) fn switch(on: bool) -> Element {
    if on {
        rsx! { StatusBadge { tone: Tone::Good, label: "On" } }
    } else {
        rsx! { StatusBadge { tone: Tone::Neutral, label: "Off" } }
    }
}

/// A limit for people: the number, or "Unlimited" when the policy sets none.
pub(crate) fn limit(value: Option<u32>) -> String {
    value.map_or_else(|| "Unlimited".into(), |n| number(n.into()))
}

/// Sorts an unset limit above every number.
fn cap(value: Option<u32>) -> u32 {
    value.unwrap_or(u32::MAX)
}

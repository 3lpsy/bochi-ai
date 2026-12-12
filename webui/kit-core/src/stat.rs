use super::Skeleton;
use dioxus::prelude::*;

/// One headline number: a label, the value (a skeleton while `None`) and an optional muted note.
/// Put cards in a `StatGrid`, which wraps to two columns on phones.
#[component]
pub fn StatCard(label: String, value: Option<String>, note: Option<String>) -> Element {
    rsx! {
        div { class: "panel stat-card",
            p { class: "stat-label", "{label}" }
            p { class: "stat-value",
                match value {
                    Some(value) => rsx! { "{value}" },
                    None => rsx! { Skeleton { width: "60%" } },
                }
            }
            if let Some(note) = note {
                p { class: "stat-note", "{note}" }
            }
        }
    }
}

/// The row of `StatCard`s at the top of a page.
#[component]
pub fn StatGrid(children: Element) -> Element {
    rsx! { div { class: "stat-grid", {children} } }
}

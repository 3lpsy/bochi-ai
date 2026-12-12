use super::{MenuItem, OverflowMenu};
use bochi_ai_webui_kit_core::{Icon, IconName};
use dioxus::prelude::*;

/// The trailing cell of a row: a pencil linking to the edit page and an overflow menu.
/// Clicks here never open the row.
#[component]
pub fn RowActions(
    /// The row's name, so screen readers hear "Edit workbench" instead of "Edit".
    name: String,
    edit: Option<String>,
    #[props(default)] menu: Vec<MenuItem>,
) -> Element {
    rsx! {
        div { class: "row-actions", onclick: move |event| event.stop_propagation(),
            if let Some(to) = edit {
                Link { class: "icon-button", to, title: "Edit", aria_label: "Edit {name}",
                    Icon { name: IconName::Pencil }
                }
            }
            if !menu.is_empty() {
                OverflowMenu { label: format!("More actions for {name}"), items: menu }
            }
        }
    }
}

use super::{MenuItem, OverflowMenu};
use bochi_ai_webui_kit_core::Icon;
use dioxus::prelude::*;

/// A detail header's actions: `secondary` buttons, the one `primary` (usually Edit) and the ⋯ menu.
/// Below 560px the secondary buttons fold into ⋯, so Edit and ⋯ always share one row.
#[component]
pub fn HeaderActions(
    #[props(default)] secondary: Vec<MenuItem>,
    primary: Option<Element>,
    /// Entries that always live in ⋯, such as Revoke or Delete.
    #[props(default)]
    menu: Vec<MenuItem>,
) -> Element {
    let folded = secondary.clone();
    let phone_only = menu.is_empty();
    rsx! {
        for item in secondary {
            button {
                key: "{item.label}",
                class: "button wide-only",
                r#type: "button",
                onclick: move |_| item.onselect.call(()),
                Icon { name: item.icon }
                "{item.label}"
            }
        }
        {primary}
        if !folded.is_empty() || !menu.is_empty() {
            OverflowMenu { label: "More actions", bordered: true, items: menu, phone_items: folded, phone_only }
        }
    }
}

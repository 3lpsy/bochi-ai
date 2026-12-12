use bochi_ai_webui_kit_core::{Icon, IconName};
use dioxus::prelude::*;

/// One entry of an overflow menu.
#[derive(Clone, PartialEq)]
pub struct MenuItem {
    pub label: String,
    pub icon: IconName,
    pub danger: bool,
    pub onselect: Callback<()>,
}

impl MenuItem {
    pub fn new(
        label: impl Into<String>,
        icon: IconName,
        onselect: impl FnMut(()) + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            icon,
            danger: false,
            onselect: Callback::new(onselect),
        }
    }
    /// Paints the entry red, for revoke and delete.
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
}

/// A "⋯" button that opens `items`. Rows use the bare icon; a detail header passes
/// `bordered` so it sits among the header's buttons. Destructive actions live here.
/// `phone_items` lead the menu only below 560px, where `HeaderActions` folds its buttons in.
#[component]
pub fn OverflowMenu(
    /// What screen readers hear, such as "More actions for workbench".
    label: String,
    items: Vec<MenuItem>,
    #[props(default)] phone_items: Vec<MenuItem>,
    #[props(default)] bordered: bool,
    /// Hides the whole button at wide widths when only `phone_items` fill it.
    #[props(default)]
    phone_only: bool,
) -> Element {
    let mut open = use_signal(|| false);
    let entries = phone_items
        .into_iter()
        .map(|item| (item, true))
        .chain(items.into_iter().map(|item| (item, false)));
    rsx! {
        div {
            class: if phone_only { "menu-anchor phone-only" } else { "menu-anchor" },
            onkeydown: move |event| {
                if open() && event.key() == Key::Escape {
                    event.prevent_default();
                    event.stop_propagation();
                    open.set(false);
                }
            },
            button {
                class: if bordered { "button more" } else { "icon-button" },
                r#type: "button",
                title: "More actions",
                aria_label: "{label}",
                aria_haspopup: "menu",
                aria_expanded: "{open}",
                onclick: move |_| open.toggle(),
                Icon { name: IconName::More }
            }
            if open() {
                div { class: "menu-scrim", onclick: move |_| open.set(false) }
                div { class: "menu", role: "menu",
                    for (item, phone) in entries {
                        button {
                            key: "{item.label}",
                            r#type: "button",
                            role: "menuitem",
                            class: match (item.danger, phone) {
                                (true, true) => "menu-item danger phone-only",
                                (true, false) => "menu-item danger",
                                (false, true) => "menu-item phone-only",
                                (false, false) => "menu-item",
                            },
                            onclick: move |_| {
                                open.set(false);
                                item.onselect.call(());
                            },
                            Icon { name: item.icon }
                            "{item.label}"
                        }
                    }
                }
            }
        }
    }
}

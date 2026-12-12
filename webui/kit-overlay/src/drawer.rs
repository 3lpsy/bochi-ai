use bochi_ai_webui_kit_core::{Icon, IconName};
use dioxus::prelude::*;

/// A sheet on the right for a record's detail or a simulation beside the list it came from.
#[component]
pub fn Drawer(title: String, onclose: EventHandler<()>, children: Element) -> Element {
    rsx! {
        dialog {
            class: "drawer",
            aria_label: "{title}",
            onmounted: move |event| super::dialog::show(&event),
            oncancel: move |event| {
                event.prevent_default();
                onclose.call(());
            },
            header { class: "modal-head",
                h2 { "{title}" }
                button {
                    class: "icon-button",
                    r#type: "button",
                    aria_label: "Close",
                    onclick: move |_| onclose.call(()),
                    Icon { name: IconName::Close }
                }
            }
            div { class: "drawer-body", {children} }
        }
    }
}

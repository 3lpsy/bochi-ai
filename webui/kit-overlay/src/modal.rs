use bochi_ai_webui_kit_core::{Icon, IconName};
use dioxus::prelude::*;

/// A centred dialog. Render it only while open; Escape and the close button call `onclose`.
#[component]
pub fn Modal(
    title: String,
    onclose: EventHandler<()>,
    children: Element,
    actions: Option<Element>,
    #[props(default)] wide: bool,
) -> Element {
    rsx! {
        dialog {
            class: if wide { "modal wide" } else { "modal" },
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
            div { class: "modal-body", {children} }
            if let Some(actions) = actions {
                footer { class: "modal-actions", {actions} }
            }
        }
    }
}

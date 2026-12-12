use super::catalog::Operation;
use bochi_ai_webui_kit_core::{Chip, Id};
use bochi_ai_webui_kit_overlay::Drawer;
use dioxus::prelude::*;

/// One operation's family, method and path, with a request line to copy into a client.
#[component]
pub(crate) fn OperationDrawer(op: Operation, onclose: EventHandler<()>) -> Element {
    let line = format!("{} {}", op.method, op.path);
    rsx! {
        Drawer { title: op.label.clone(), onclose,
            dl { class: "settings-list",
                div { dt { "API" } dd { "{op.family}" } }
                div { dt { "Method" } dd { span { class: "chip mono method", "{op.method}" } } }
                div { dt { "Path" } dd { Id { value: op.path.to_string(), head: 48 } } }
                div { dt { "Resource" } dd { Chip { label: op.resource.to_string() } } }
            }
            div { class: "snippet",
                span { class: "field-label", "Request line" }
                pre { "{line}" }
            }
            p { class: "field-help",
                "Model requests take a virtual key as a bearer token. "
                Link { to: "/playground", "Try a model in the playground" }
            }
        }
    }
}

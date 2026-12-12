use bochi_ai_webui_kit_core::PageHeader;
use dioxus::prelude::*;

#[component]
pub(super) fn RequestHeader(full: bool, actions: Element) -> Element {
    rsx! {
        div { class: "request-log-heading",
            PageHeader { title: "Request logs", subtitle: "Inspect gateway activity, token usage, and captured conversations.", actions }
            nav { class: "tabs", aria_label: "Request logs",
                Link { to: "/requests", class: if full { "tab" } else { "tab active" },
                    aria_current: (!full).then_some("page"), "Activity" }
                Link { to: "/requests/full", class: if full { "tab active" } else { "tab" },
                    aria_current: full.then_some("page"), "Full requests" }
            }
        }
    }
}

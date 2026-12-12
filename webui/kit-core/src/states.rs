use super::{Icon, IconName};
use dioxus::prelude::*;

/// What a list shows when it has no rows: what the resource is for and how to start.
#[component]
pub fn EmptyState(
    title: String,
    body: String,
    #[props(default = IconName::Info)] icon: IconName,
    action: Option<Element>,
) -> Element {
    rsx! {
        div { class: "empty-state",
            span { class: "empty-icon", Icon { name: icon, size: 20 } }
            strong { "{title}" }
            p { "{body}" }
            {action}
        }
    }
}

/// A failed load with the reason and a Retry button.
#[component]
pub fn ErrorState(message: String, onretry: EventHandler<()>) -> Element {
    rsx! {
        div { class: "error-state", role: "alert",
            Icon { name: IconName::Alert }
            span { "{message}" }
            button { r#type: "button", class: "button", onclick: move |_| onretry.call(()), "Retry" }
        }
    }
}

/// A grey placeholder bar while data loads.
#[component]
pub fn Skeleton(#[props(default = "100%".to_string())] width: String) -> Element {
    rsx! {
        span { class: "skeleton", style: "width:{width}" }
    }
}

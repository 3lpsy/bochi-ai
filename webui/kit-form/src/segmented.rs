use super::Choice;
use dioxus::prelude::*;

/// A row of toggle buttons for a small enum, such as expiry presets.
#[component]
pub fn Segmented(
    label: String,
    value: String,
    options: Vec<Choice>,
    onchange: EventHandler<String>,
) -> Element {
    rsx! {
        div { class: "segmented", role: "radiogroup", aria_label: "{label}",
            for choice in options {
                button {
                    key: "{choice.value}",
                    r#type: "button",
                    role: "radio",
                    aria_checked: "{choice.value == value}",
                    class: if choice.value == value { "segment active" } else { "segment" },
                    onclick: {
                        let picked = choice.value.clone();
                        move |_| onchange.call(picked.clone())
                    },
                    "{choice.label}"
                }
            }
        }
    }
}

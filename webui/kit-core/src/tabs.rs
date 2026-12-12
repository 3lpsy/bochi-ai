use dioxus::prelude::*;

/// A tab strip for detail pages. The caller owns which tab is active and renders its panel.
#[component]
pub fn Tabs(labels: Vec<&'static str>, active: usize, onselect: EventHandler<usize>) -> Element {
    rsx! {
        div { class: "tabs", role: "tablist",
            for (index, label) in labels.into_iter().enumerate() {
                button {
                    key: "{label}",
                    r#type: "button",
                    role: "tab",
                    aria_selected: "{index == active}",
                    class: if index == active { "tab active" } else { "tab" },
                    onclick: move |_| onselect.call(index),
                    "{label}"
                }
            }
        }
    }
}

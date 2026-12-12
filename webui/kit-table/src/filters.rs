use bochi_ai_webui_kit_core::{Icon, IconName};
use bochi_ai_webui_kit_form::{Choice, Select};
use dioxus::prelude::*;

/// The row above a table: search and filters on the left, a count on the right.
#[component]
pub fn FilterBar(children: Element, count: Option<String>) -> Element {
    rsx! {
        div { class: "filter-bar",
            div { class: "filters", {children} }
            if let Some(count) = count {
                span { class: "filter-count", "{count}" }
            }
        }
    }
}

#[component]
pub fn SearchInput(label: String, value: String, oninput: EventHandler<String>) -> Element {
    rsx! {
        label { class: "search",
            Icon { name: IconName::Search }
            input {
                r#type: "search",
                aria_label: "{label}",
                placeholder: "{label}",
                maxlength: 128,
                value: "{value}",
                oninput: move |event| oninput.call(event.value()),
            }
        }
    }
}

/// A filter-bar dropdown whose first option clears the filter. It is the kit's one `Select`.
#[component]
pub fn FilterSelect(
    label: String,
    /// Text of the "no filter" option, such as "All teams".
    all: String,
    value: String,
    options: Vec<(String, String)>,
    onchange: EventHandler<String>,
) -> Element {
    let id = format!("filter-{}", label.to_lowercase().replace(' ', "-"));
    let choices = options
        .into_iter()
        .map(|(key, text)| Choice::new(key, text))
        .collect::<Vec<_>>();
    rsx! {
        Select {
            id,
            value,
            options: choices,
            placeholder: all,
            compact: true,
            aria_label: label,
            onchange: move |v| onchange.call(v),
        }
    }
}

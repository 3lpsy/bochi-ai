use dioxus::prelude::*;

/// Label above the control, then help text, then the field's error. `id` must match the control's id.
#[component]
pub fn Field(
    label: String,
    id: String,
    help: Option<String>,
    error: Option<String>,
    #[props(default)] required: bool,
    children: Element,
) -> Element {
    let error = error.filter(|text| !text.is_empty());
    let class = if error.is_some() {
        "field invalid"
    } else {
        "field"
    };
    rsx! {
        div { class,
            label { class: "field-label", r#for: "{id}",
                "{label}"
                if !required {
                    span { class: "optional", "Optional" }
                }
            }
            {children}
            if let Some(help) = help {
                p { class: "field-help", id: "{id}-help", "{help}" }
            }
            if let Some(error) = error {
                p { class: "field-error", id: "{id}-error", role: "alert", "{error}" }
            }
        }
    }
}

use dioxus::prelude::*;

/// The console's one on/off control: a switch with its label beside it and optional help below.
#[component]
pub fn Switch(
    label: String,
    checked: bool,
    onchange: EventHandler<bool>,
    help: Option<String>,
    #[props(default)] disabled: bool,
) -> Element {
    let class = if help.is_some() {
        "switch-field"
    } else {
        "switch-field inline"
    };
    rsx! {
        label { class,
            input {
                r#type: "checkbox",
                role: "switch",
                checked,
                disabled,
                onchange: move |event| onchange.call(event.checked()),
            }
            span {
                strong { "{label}" }
                if let Some(help) = help {
                    small { "{help}" }
                }
            }
        }
    }
}

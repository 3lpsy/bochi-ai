use dioxus::prelude::*;

/// A checkbox with its label as children, for picking items from a list. On/off settings use `Switch`.
#[component]
pub fn Checkbox(
    checked: bool,
    onchange: EventHandler<bool>,
    #[props(default)] disabled: bool,
    children: Element,
) -> Element {
    rsx! {
        label { class: "check",
            input {
                r#type: "checkbox",
                checked,
                disabled,
                onchange: move |event| onchange.call(event.checked()),
            }
            {children}
        }
    }
}

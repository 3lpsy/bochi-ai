use super::count::grouped;
use dioxus::prelude::*;

#[component]
pub fn TextInput(
    id: String,
    value: String,
    oninput: EventHandler<String>,
    placeholder: Option<String>,
    #[props(default = 256)] maxlength: usize,
    #[props(default)] invalid: bool,
    #[props(default)] disabled: bool,
    #[props(default)] mono: bool,
) -> Element {
    rsx! {
        input {
            id: "{id}",
            class: if mono { "control mono" } else { "control" },
            r#type: "text",
            value: "{value}",
            placeholder: placeholder.unwrap_or_default(),
            maxlength: "{maxlength}",
            disabled,
            aria_invalid: "{invalid}",
            aria_describedby: "{id}-help {id}-error",
            oninput: move |event| oninput.call(event.value()),
        }
    }
}

/// A narrow whole-number input with its unit after it, such as "days". The text is shown exactly as
/// given; on blur a parsed count is regrouped through `oninput` ("128k" becomes "128,000"), so focus
/// never rewrites the field and a selection survives. Read it with `parse_count`.
#[component]
pub fn NumberInput(
    id: String,
    value: String,
    oninput: EventHandler<String>,
    /// The unit after the number, such as "days" or "per minute".
    suffix: Option<String>,
    placeholder: Option<String>,
    #[props(default)] invalid: bool,
    #[props(default)] disabled: bool,
) -> Element {
    let on_blur = {
        let value = value.clone();
        move |_| {
            let tidy = grouped(&value);
            if tidy != value {
                oninput.call(tidy);
            }
        }
    };
    rsx! {
        div { class: "adorned narrow",
            input {
                id: "{id}",
                class: "control",
                r#type: "text",
                inputmode: "numeric",
                autocomplete: "off",
                maxlength: 13,
                value: "{value}",
                placeholder: placeholder.unwrap_or_default(),
                disabled,
                aria_invalid: "{invalid}",
                aria_describedby: "{id}-help {id}-error",
                onblur: on_blur,
                oninput: move |event| oninput.call(event.value()),
            }
            if let Some(suffix) = suffix {
                span { class: "adornment end", "{suffix}" }
            }
        }
    }
}

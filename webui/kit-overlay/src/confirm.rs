use super::Modal;
use dioxus::prelude::*;

/// Asks before a consequential action. With `typed`, the operator must type that text first.
#[component]
pub fn ConfirmModal(
    title: String,
    body: String,
    confirm: String,
    onconfirm: EventHandler<()>,
    oncancel: EventHandler<()>,
    #[props(default)] danger: bool,
    #[props(default)] busy: bool,
    typed: Option<String>,
) -> Element {
    let mut entered = use_signal(String::new);
    let ready = typed.as_ref().is_none_or(|text| *entered.read() == *text);
    rsx! {
        Modal {
            title,
            onclose: move |_| oncancel.call(()),
            actions: rsx! {
                button { r#type: "button", class: "button", onclick: move |_| oncancel.call(()), "Cancel" }
                button {
                    r#type: "button",
                    class: if danger { "button danger" } else { "button primary" },
                    disabled: busy || !ready,
                    onclick: move |_| onconfirm.call(()),
                    "{confirm}"
                }
            },
            p { "{body}" }
            if let Some(text) = typed {
                label { class: "field",
                    span { class: "field-label", "Type " code { "{text}" } " to confirm" }
                    input {
                        r#type: "text",
                        autocomplete: "off",
                        value: "{entered}",
                        oninput: move |event| entered.set(event.value()),
                    }
                }
            }
        }
    }
}

use dioxus::prelude::*;

/// A Retry button for a lookup that failed; renders nothing while `error` is `None`.
/// `shown` adds the message for a control that cannot show it itself, such as a filter bar.
#[component]
pub fn LookupRetry(
    error: Option<String>,
    onretry: EventHandler<()>,
    #[props(default)] shown: bool,
) -> Element {
    let Some(message) = error else {
        return rsx! {};
    };
    rsx! {
        p { class: "field-error lookup-retry", role: "alert",
            if shown { "{message} " } else { span { class: "visually-hidden", "{message} " } }
            button { r#type: "button", class: "button small", onclick: move |_| onretry.call(()), "Retry" }
        }
    }
}

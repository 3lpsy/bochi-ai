use bochi_ai_webui_client_session::bootstrap;
use dioxus::prelude::*;

/// The bootstrap token form. A good token starts a short admin session and opens `next`, else the overview.
#[component]
pub(crate) fn BootstrapForm(submit: String, next: Option<String>) -> Element {
    let mut token = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    rsx! {
        form {
            class: "auth-form",
            novalidate: true,
            onsubmit: move |event| {
                event.prevent_default();
                let next = next.clone();
                async move {
                    if *busy.peek() {
                        return;
                    }
                    let credential = std::mem::take(&mut *token.write());
                    if credential.trim().is_empty() {
                        error.set(Some("Paste the bootstrap token.".into()));
                        return;
                    }
                    busy.set(true);
                    match bootstrap(credential.trim()).await {
                        Ok(()) => {
                            if let Some(window) = web_sys::window() {
                                let _ = window.location().replace(next.as_deref().unwrap_or("/"));
                            }
                        }
                        Err(bochi_ai_webui_client::ApiError::Unauthorized) => {
                            error.set(Some("That token does not match the server's.".into()))
                        }
                        Err(e) => error.set(Some(e.to_string())),
                    }
                    busy.set(false);
                }
            },
            div { class: if error().is_some() { "field invalid" } else { "field" },
                label { class: "field-label", r#for: "bootstrap-token", "Bootstrap token" }
                input {
                    id: "bootstrap-token",
                    r#type: "password",
                    autocomplete: "off",
                    spellcheck: false,
                    aria_describedby: "bootstrap-help",
                    value: "{token}",
                    oninput: move |e| {
                        token.set(e.value());
                        error.set(None);
                    },
                }
                p { class: "field-help", id: "bootstrap-help",
                    "The file named by "
                    code { "bootstrap_token_file" }
                    " in the server config."
                }
                if let Some(message) = error() {
                    p { class: "field-error", role: "alert", "{message}" }
                }
            }
            button { class: "button primary", r#type: "submit", disabled: busy(),
                if busy() { "Checking…" } else { "{submit}" }
            }
        }
    }
}

use bochi_ai_webui_client_records::pools;
use bochi_ai_webui_kit_core::{ErrorState, Icon, IconName, Skeleton};
use bochi_ai_webui_kit_form::{Field, TextInput};
use bochi_ai_wire_pools::PoolPreviewParams;
use dioxus::prelude::*;

/// Asks the gateway which account the next request would use, without moving its rotation.
#[component]
pub(crate) fn Preview(id: String) -> Element {
    let mut model = use_signal(String::new);
    let mut affinity = use_signal(String::new);
    let mut criteria = use_signal(|| (String::new(), String::new()));
    let mut preview = use_resource(move || {
        let (model, affinity) = criteria();
        let id = id.clone();
        let params = PoolPreviewParams {
            model: (!model.is_empty()).then_some(model),
            affinity: (!affinity.is_empty()).then_some(affinity),
        };
        async move { pools::preview(&id, &params).await }
    });
    rsx! {
        form { class: "preview-form", novalidate: true,
            onsubmit: move |event| {
                event.prevent_default();
                let next = (model().trim().to_owned(), affinity().trim().to_owned());
                if next == criteria() { preview.restart(); } else { criteria.set(next); }
            },
            div { class: "field-row",
                Field { label: "Upstream model", id: "preview-model", required: false, help: "Some quotas are per model family, such as Opus.",
                    TextInput { id: "preview-model", value: model(), mono: true, placeholder: "claude-opus-5-5", oninput: move |v| model.set(v) }
                }
                Field { label: "Session key", id: "preview-affinity", required: false, help: "Shows which account a pinned session stays on.",
                    TextInput { id: "preview-affinity", value: affinity(), maxlength: 1024, oninput: move |v| affinity.set(v) }
                }
            }
            div { button { class: "button", r#type: "submit", Icon { name: IconName::Play } "Preview routing" } }
        }
        match &*preview.read() {
            None => rsx! { Skeleton { width: "40%" } },
            Some(Err(error)) => rsx! { ErrorState { message: error.to_string(), onretry: move |_| preview.restart() } },
            Some(Ok(result)) => rsx! {
                div { class: if result.account.is_some() { "note good" } else { "note warn" },
                    Icon { name: if result.account.is_some() { IconName::Check } else { IconName::Alert } }
                    match (&result.account, result.metered) {
                        (Some(account), _) => rsx! { span { "Next request goes to " strong { "{account}" } } },
                        (None, true) => rsx! { span { "Every account is spent. The next request goes to the " strong { "metered fallback" } "." } },
                        (None, false) => rsx! { span { "No account can take the next request, and there is no fallback." } },
                    }
                }
                if !result.decisions.is_empty() {
                    ol { class: "decisions",
                        for item in result.decisions.iter() { li { "{item}" } }
                    }
                }
            },
        }
    }
}

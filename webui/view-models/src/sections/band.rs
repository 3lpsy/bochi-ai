use super::number::error;
use crate::draft::{BandDraft, ModelDraft};
use bochi_ai_webui_client::FieldErrors;
use bochi_ai_webui_kit_core::{Icon, IconName};
use bochi_ai_webui_kit_form::{Field, MoneyInput, NumberInput};
use dioxus::prelude::*;

/// Long-prompt pricing: added, changed or removed. Every token of a request over the threshold
/// bills at these rates, as Anthropic and OpenAI price long prompts.
#[component]
pub(crate) fn BandFields(form: Signal<ModelDraft>, errors: Signal<FieldErrors>) -> Element {
    let Some(band) = form.read().long_context.clone() else {
        return rsx! {
            button { r#type: "button", class: "button small", id: "model-long-context",
                onclick: move |_| form.write().long_context = Some(BandDraft::default()),
                Icon { name: IconName::Plus } "Add long-prompt pricing"
            }
        };
    };
    let mut edit = move |f: fn(&mut BandDraft, String), v: String| {
        if let Some(band) = form.write().long_context.as_mut() {
            f(band, v);
        }
    };
    let general = error(errors, "long_context");
    rsx! {
        fieldset { class: "band-fields", id: "model-long-context",
            legend { "Long prompts" }
            if let Some(message) = general {
                p { class: "field-error", role: "alert", "{message}" }
            }
            div { class: "field-row",
                Field { label: "Over", id: "model-band-threshold", error: error(errors, "long_context_threshold"), required: true,
                    help: "Prompt size, cached tokens included, where the band starts.",
                    NumberInput { id: "model-band-threshold", value: band.threshold.clone(), suffix: "tokens", placeholder: "272,000",
                        invalid: error(errors, "long_context_threshold").is_some(), oninput: move |v| edit(|b, v| b.threshold = v, v) }
                }
                Field { label: "Input", id: "model-band-input", error: error(errors, "long_context_input"), required: true,
                    MoneyInput { id: "model-band-input", value: band.input.clone(), placeholder: "0.00", suffix: "per 1M",
                        invalid: error(errors, "long_context_input").is_some(), oninput: move |v| edit(|b, v| b.input = v, v) }
                }
                Field { label: "Output", id: "model-band-output", error: error(errors, "long_context_output"), required: true,
                    MoneyInput { id: "model-band-output", value: band.output.clone(), placeholder: "0.00", suffix: "per 1M",
                        invalid: error(errors, "long_context_output").is_some(), oninput: move |v| edit(|b, v| b.output = v, v) }
                }
                Field { label: "Cached input", id: "model-band-cached", error: error(errors, "long_context_cached"), required: false,
                    MoneyInput { id: "model-band-cached", value: band.cached.clone(), placeholder: "0.00", suffix: "per 1M",
                        invalid: error(errors, "long_context_cached").is_some(), oninput: move |v| edit(|b, v| b.cached = v, v) }
                }
            }
            button { r#type: "button", class: "button small", onclick: move |_| form.write().long_context = None,
                Icon { name: IconName::Trash } "Remove long-prompt pricing"
            }
        }
    }
}

use super::number::error;
use crate::{draft::ModelDraft, units::tokens};
use bochi_ai_webui_client::FieldErrors;
use bochi_ai_webui_kit_form::{Field, FormSection, NumberInput};
use bochi_ai_wire_models::ModelPresetData;
use dioxus::prelude::*;

/// Token limits Bochi enforces before a request leaves the gateway.
#[component]
pub(crate) fn LimitsSection(
    form: Signal<ModelDraft>,
    errors: Signal<FieldErrors>,
    preset: Option<ModelPresetData>,
) -> Element {
    let draft = form.read().clone();
    // A route that allows less than the vendor (a ChatGPT sign-in) names its own cap.
    let listed = try_use_context::<super::ListedLimits>().and_then(|l| *l.0.read());
    let allows = |vendor: u32, route: Option<u32>| match route.filter(|r| *r < vendor) {
        Some(cap) => format!("This route allows {}.", tokens(cap)),
        None => match &preset {
            Some(p) => format!("{} allows {}.", p.name, tokens(vendor)),
            None => String::new(),
        },
    };
    let context_help = match &preset {
        Some(p) => format!(
            "Prompt and history together. {}",
            allows(p.max_input_tokens, listed.map(|l| l.0))
        ),
        None => "Prompt and history together. Bochi rejects longer requests before they reach the provider.".into(),
    };
    let output_help = match &preset {
        Some(p) => format!(
            "Cap per response. Budgets reserve the full cap, so keep it near what clients need. {}",
            allows(p.max_output_tokens, listed.map(|l| l.1))
        ),
        None => {
            "Cap per response. Budgets reserve the full cap, so keep it near what clients need."
                .into()
        }
    };
    rsx! {
        FormSection { title: "Limits", description: "Bochi enforces these before sending a request.",
            div { class: "field-row",
                Field { label: "Context window", id: "model-context", error: error(errors, "max_input_tokens"), help: context_help,
                    NumberInput { id: "model-context", value: draft.max_input.clone(), suffix: "tokens", placeholder: "128,000",
                        invalid: error(errors, "max_input_tokens").is_some(), oninput: move |v| form.write().max_input = v }
                }
                Field { label: "Max output", id: "model-output", error: error(errors, "max_output_tokens"), help: output_help,
                    NumberInput { id: "model-output", value: draft.max_output.clone(), suffix: "tokens", placeholder: "8,192",
                        invalid: error(errors, "max_output_tokens").is_some(), oninput: move |v| form.write().max_output = v }
                }
            }
        }
    }
}

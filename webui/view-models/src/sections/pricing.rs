use super::{band::BandFields, number::error};
use crate::{
    draft::ModelDraft,
    presets::{CAPABILITIES, capability_label},
    target::Target,
};
use bochi_ai_webui_client::FieldErrors;
use bochi_ai_webui_kit_core::{Icon, IconName};
use bochi_ai_webui_kit_form::{Field, FormSection, MoneyInput};
use dioxus::prelude::*;

/// List prices in USD per million tokens, and what the model can do.
#[component]
pub(crate) fn PricingSection(form: Signal<ModelDraft>, errors: Signal<FieldErrors>) -> Element {
    let draft = form.read().clone();
    let covered = draft.target().as_ref().is_some_and(Target::is_covered);
    rsx! {
        FormSection { title: "Pricing", description: "Usage, budgets and spend limits use these prices. Enter USD per million tokens.",
            if covered {
                div { class: "note",
                    Icon { name: IconName::Info }
                    span { strong { "Covered by the plan." } " Prices apply only when the pool's fallback serves, and a pool with a fallback needs them." }
                }
            }
            div { class: "field-row",
                Field { label: "Input", id: "model-input", error: error(errors, "input_micros_per_million"),
                    help: "Prompt tokens. Leave blank for a free local model.", required: false,
                    MoneyInput { id: "model-input", value: draft.input.clone(), placeholder: "0.00", suffix: "per 1M",
                        invalid: error(errors, "input_micros_per_million").is_some(), oninput: move |v| form.write().input = v }
                }
                Field { label: "Output", id: "model-output-price", error: error(errors, "output_micros_per_million"),
                    help: "Generated tokens, reasoning included.", required: false,
                    MoneyInput { id: "model-output-price", value: draft.output.clone(), placeholder: "0.00", suffix: "per 1M",
                        invalid: error(errors, "output_micros_per_million").is_some(), oninput: move |v| form.write().output = v }
                }
                Field { label: "Cached input", id: "model-cached", error: error(errors, "cached_input_micros_per_million"),
                    help: "Prompt tokens served from the provider's cache. Blank bills them as input.", required: false,
                    MoneyInput { id: "model-cached", value: draft.cached.clone(), placeholder: "0.00", suffix: "per 1M",
                        invalid: error(errors, "cached_input_micros_per_million").is_some(), oninput: move |v| form.write().cached = v }
                }
            }
            BandFields { form, errors }
            Field { label: "Capabilities", id: "model-capabilities", required: false,
                help: "What the model accepts beyond text. The playground and the model list show these.",
                div { class: "toggle-chips", id: "model-capabilities", role: "group",
                    for capability in CAPABILITIES {
                        button {
                            key: "{capability_label(capability)}",
                            r#type: "button",
                            class: "chip toggle",
                            aria_pressed: "{draft.capabilities.contains(&capability)}",
                            onclick: move |_| form.write().toggle(capability),
                            "{capability_label(capability)}"
                        }
                    }
                }
            }
        }
    }
}

use super::catalog::ModelFacts;
use bochi_ai_webui_kit_core::Disclosure;
use bochi_ai_webui_kit_form::{Choice, EntityPicker, Field, NumberInput, StepInput, Switch};
use bochi_ai_webui_lookup_retry::LookupRetry;
use bochi_ai_webui_provider_playground::{
    Conversation, ParamErrors, TEMPERATURE_MAX, TEMPERATURE_MIN, TEMPERATURE_STEP,
};
use dioxus::prelude::*;

/// The settings controls, shown in the side panel and again in the phone sheet. `prefix` keeps
/// the two copies' element IDs apart.
#[component]
pub(crate) fn SettingsFields(
    mut chat: Signal<Conversation>,
    models: Option<Vec<ModelFacts>>,
    keys: Option<Vec<Choice>>,
    errors: ParamErrors,
    prefix: &'static str,
    /// Why the models or keys could not load, with the handlers that read them again.
    #[props(default)]
    models_failed: Option<String>,
    #[props(default)] keys_failed: Option<String>,
    #[props(default)] onretry_models: EventHandler<()>,
    #[props(default)] onretry_keys: EventHandler<()>,
) -> Element {
    let current = chat.read();
    let model = current.model.as_str();
    let key = current.key_id();
    let system = current.system.as_str();
    // The upstream name is a hint only when it differs, so a model's name is never shown twice.
    let choices = models.as_ref().map(|all| {
        all.iter()
            .map(|m| {
                let choice = Choice::new(m.id.clone(), m.id.clone());
                if m.upstream == m.id {
                    choice
                } else {
                    choice.hint(m.upstream.clone())
                }
            })
            .collect::<Vec<_>>()
    });
    let chosen = models
        .as_ref()
        .and_then(|all| all.iter().find(|m| m.id == model).cloned());
    let limit = chosen.as_ref().map(|m| m.max_output).filter(|n| *n > 0);
    let typed = current.params.clone();
    let flagged = errors != ParamErrors::default();
    let id = |name: &str| format!("{prefix}-{name}");
    rsx! {
        Field { label: "Model", id: id("model"),
            EntityPicker { id: id("model"), value: model.to_owned(), options: choices, placeholder: "Search models", error: models_failed.clone(), onchange: move |v| chat.write().model = v }
            LookupRetry { error: models_failed, onretry: move |_| onretry_models.call(()) }
        }
        if let Some(facts) = chosen {
            super::card::ModelCard { model: facts }
        }
        Field { label: "Virtual key", id: id("key"), help: "Each turn uses this key's grants, limits and budget.",
            EntityPicker { id: id("key"), value: key.to_owned(), options: keys, placeholder: "Search keys", error: keys_failed.clone(), onchange: move |v| chat.write().select_key(v) }
            LookupRetry { error: keys_failed, onretry: move |_| onretry_keys.call(()) }
        }
        Field { label: "System prompt", id: id("system"), required: false,
            textarea { id: id("system"), class: "control", rows: 4, maxlength: 20000, value: "{system}", placeholder: "You are a helpful assistant.", oninput: move |e| chat.write().system = e.value() }
        }
        Disclosure { title: "Parameters", class: "play-params", open: flagged,
            div { class: "play-param-row",
                Field { label: "Temperature", id: id("temperature"), required: false, error: errors.temperature.clone(), help: "0 to 2. Blank uses the model's default.",
                    StepInput { id: id("temperature"), value: typed.temperature, min: TEMPERATURE_MIN, max: TEMPERATURE_MAX, step: TEMPERATURE_STEP,
                        placeholder: "Default", invalid: errors.temperature.is_some(),
                        oninput: move |v| chat.write().params.temperature = v }
                }
                Field { label: "Max tokens", id: id("max-tokens"), required: false, error: errors.max_tokens.clone(),
                    help: match limit {
                        Some(n) => format!("1 to {}. Blank uses the model's default.", bochi_ai_webui_format::number(n.into())),
                        None => "Caps the reply. Blank uses the model's default.".to_owned(),
                    },
                    NumberInput { id: id("max-tokens"), value: typed.max_tokens, suffix: "tokens", placeholder: "Default", invalid: errors.max_tokens.is_some(),
                        oninput: move |v| chat.write().params.max_tokens = v }
                }
            }
        }
        Switch { label: "Stream the reply", checked: current.streaming, onchange: move |on| chat.write().streaming = on, help: "Show tokens as they arrive." }
    }
}

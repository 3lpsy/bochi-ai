use super::number::error;
use crate::{draft::ModelDraft, lookups, target::TargetKind};
use bochi_ai_webui_client::FieldErrors;
use bochi_ai_webui_kit_core::Disclosure;
use bochi_ai_webui_kit_form::{
    EntityPicker, Field, FormSection, MoneyInput, NumberInput, Switch, lookup_error,
};
use dioxus::prelude::*;

/// Who may call the model, and whether it serves at all.
#[component]
pub(crate) fn AccessSection(form: Signal<ModelDraft>, errors: Signal<FieldErrors>) -> Element {
    let mut teams = use_resource(lookups::teams);
    let draft = form.read().clone();
    rsx! {
        FormSection { title: "Access", description: "Teams grant models to their keys. These settings apply on top.",
            if draft.target_kind == TargetKind::Provider {
                Field { label: "Dedicated team", id: "model-team", required: false, error: error(errors, "resource_team"),
                    help: "Only this team's keys may call the model, and it may store responses. Needs a provider that no other team owns.",
                    EntityPicker { id: "model-team", value: draft.resource_team.clone(), clearable: true, placeholder: "Search teams",
                        options: teams.read().as_ref().and_then(|r| r.as_ref().ok()).cloned(),
                        error: lookup_error(teams.read().as_ref(), "teams"),
                        onchange: move |v| form.write().resource_team = v }
                    bochi_ai_webui_lookup_retry::LookupRetry { error: lookup_error(teams.read().as_ref(), "teams"), onretry: move |_| teams.restart() }
                }
            }
            Switch { label: "Serve this model", checked: draft.enabled, onchange: move |on| form.write().enabled = on,
                help: "Off pauses the model: requests fail, and keys and grants stay." }
        }
    }
}

/// Rarely changed settings, collapsed unless one has an error.
#[component]
pub(crate) fn AdvancedSection(form: Signal<ModelDraft>, errors: Signal<FieldErrors>) -> Element {
    let draft = form.read().clone();
    let flagged =
        error(errors, "timeout_seconds").is_some() || error(errors, "request_micros").is_some();
    rsx! {
        Disclosure { title: "Advanced", class: "advanced", open: flagged,
            div { class: "field-row",
                Field { label: "Timeout", id: "model-timeout", error: error(errors, "timeout_seconds"),
                    help: "How long Bochi waits for the upstream. Long reasoning runs and cold local models need more.",
                    NumberInput { id: "model-timeout", value: draft.timeout.clone(), suffix: "seconds", placeholder: "120",
                        invalid: error(errors, "timeout_seconds").is_some(), oninput: move |v| form.write().timeout = v }
                }
                Field { label: "Request fee", id: "model-fee", required: false, error: error(errors, "request_micros"),
                    help: "A flat charge per request on top of tokens, for providers that bill one.",
                    MoneyInput { id: "model-fee", value: draft.request.clone(), placeholder: "0.00", suffix: "per request",
                        invalid: error(errors, "request_micros").is_some(), oninput: move |v| form.write().request = v }
                }
            }
        }
    }
}

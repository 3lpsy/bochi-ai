use super::{number::error, upstream::UpstreamField};
use crate::suggest::{describe, suggest};
use crate::{draft::ModelDraft, lookups, target::TargetKind};
use bochi_ai_webui_client::FieldErrors;
use bochi_ai_webui_client_records::providers;
use bochi_ai_webui_kit_core::{Icon, IconName};
use bochi_ai_webui_kit_form::{
    Choice, EntityPicker, Field, FormSection, Segmented, TextInput, lookup_error,
};
use bochi_ai_webui_lookup_retry::LookupRetry;
use dioxus::prelude::*;

/// The alias clients call, where requests go and the model name upstream.
#[component]
pub(crate) fn RouteSection(
    form: Signal<ModelDraft>,
    errors: Signal<FieldErrors>,
    editing: bool,
    #[props(default)] routes: Vec<String>,
    /// Opens the drawer that creates a provider or pool without leaving the draft.
    oncreate: EventHandler<TargetKind>,
    /// Bumped when the drawer saves, so the target list reads again.
    revision: ReadSignal<u32>,
) -> Element {
    let mut destinations = use_resource(move || {
        revision();
        lookups::destinations()
    });
    let entries = use_resource(providers::catalog);
    let mut suggested = use_signal(|| false);
    // A preset's suggested route fills an empty target once, when both lookups arrive.
    let wanted = routes.clone();
    use_effect(move || {
        let have = destinations
            .read()
            .as_ref()
            .and_then(|r| r.as_ref().ok())
            .cloned();
        let catalog = entries
            .read()
            .as_ref()
            .and_then(|r| r.as_ref().ok())
            .cloned();
        let (Some(have), Some(catalog)) = (have, catalog) else {
            return;
        };
        if editing || *suggested.peek() {
            return;
        }
        suggested.set(true);
        if form.peek().target_id.is_empty()
            && let Some(target) = suggest(&wanted, &catalog, &have)
        {
            let mut f = form.write();
            f.target_kind = target.kind();
            f.target_id = target.id().to_owned();
        }
    });
    let catalog = entries
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned()
        .unwrap_or_default();
    let loaded = destinations
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned();
    let failed = lookup_error(destinations.read().as_ref(), "providers and pools");
    let hint = describe(&routes, &catalog);
    let draft = form.read().clone();
    let kind = draft.target_kind;
    let options = loaded.as_ref().map(|d| match kind {
        TargetKind::Provider => d
            .direct_providers()
            .map(|x| x.choice.clone())
            .collect::<Vec<_>>(),
        TargetKind::Pool => d.pools.iter().map(|x| x.choice.clone()).collect(),
    });
    // The model listing comes from the provider itself, or from the provider behind a pool.
    let provider = draft
        .target()
        .and_then(|t| {
            loaded
                .as_ref()
                .and_then(|d| d.find(&t))
                .map(|d| d.provider.clone())
        })
        .unwrap_or_default();
    let none = options.as_ref().is_some_and(Vec::is_empty);
    let (noun, verb) = match kind {
        TargetKind::Provider => ("providers", "Create provider"),
        TargetKind::Pool => ("pools", "Create pool"),
    };
    let (picker_label, picker_help) = match kind {
        TargetKind::Provider => (
            "Provider",
            "Requests go straight to this provider. Subscriptions are reached through a pool.",
        ),
        TargetKind::Pool => (
            "Pool",
            "Requests go to the subscription account with the most quota left.",
        ),
    };
    rsx! {
        FormSection { title: "Route", description: "The name clients call, and where Bochi sends the request.",
            Field { label: "Alias", id: "model-alias", error: error(errors, "id"),
                help: if editing { "The name clients send as model. It cannot change; add a new model to rename." } else { "The name clients send as model, for example opus or qwen-local." },
                TextInput { id: "model-alias", value: draft.alias.clone(), mono: true, disabled: editing, maxlength: 128,
                    invalid: error(errors, "id").is_some(), placeholder: "claude-opus-5-5",
                    oninput: move |v| form.write().alias = v }
            }
            Field { label: "Send requests to", id: "model-target-kind",
                help: match &hint {
                    Some(text) => format!("Suggested for this model: {text}."),
                    None => "A provider serves the model directly. A pool spreads requests across subscription accounts.".to_owned(),
                },
                Segmented { label: "Target type", value: kind.code(),
                    options: vec![Choice::new("provider", "Provider"), Choice::new("pool", "Subscription pool")],
                    onchange: move |v: String| {
                        let mut f = form.write();
                        f.target_kind = TargetKind::from_code(&v);
                        f.target_id.clear();
                        if f.target_kind == TargetKind::Pool {
                            f.resource_team.clear();
                        }
                    },
                }
            }
            Field { label: picker_label, id: "model-target", error: error(errors, "target"), help: picker_help,
                EntityPicker { id: "model-target", value: draft.target_id.clone(), options, error: failed.clone(),
                    invalid: error(errors, "target").is_some(),
                    placeholder: if kind == TargetKind::Pool { "Search pools" } else { "Search providers" },
                    onchange: move |v| form.write().target_id = v,
                }
                LookupRetry { error: failed, onretry: move |_| destinations.restart() }
                if none {
                    div { class: "note warn",
                        Icon { name: IconName::Info }
                        span { "There are no {noun} yet." }
                        button { class: "button", r#type: "button", onclick: move |_| oncreate.call(kind), Icon { name: IconName::Plus } "{verb}" }
                    }
                }
            }
            UpstreamField { form, errors, provider, editing }
        }
    }
}

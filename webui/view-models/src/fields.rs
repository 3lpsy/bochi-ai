use super::draft::ModelDraft;
use super::sections::{
    AccessSection, AdvancedSection, CaptureSection, LimitsSection, PricingSection, RouteSection,
};
use super::target::TargetKind;
use bochi_ai_webui_client::{ApiError, FieldErrors};
use bochi_ai_webui_client_records::models;
use bochi_ai_webui_kit_core::{Icon, IconName, use_toaster};
use bochi_ai_webui_kit_form::{FormPage, use_form_draft};
use bochi_ai_webui_kit_overlay::Drawer;
use bochi_ai_webui_paths::Resource;
use bochi_ai_webui_view_pools::PoolCreate;
use bochi_ai_webui_view_providers::ProviderCreate;
use bochi_ai_wire_meta::{RecordStoreData, RecordUpdateData};
use bochi_ai_wire_models::ModelPresetData;
use dioxus::prelude::*;

#[component]
pub(crate) fn ModelFields(
    id: Option<String>,
    version: Option<i64>,
    draft: ModelDraft,
    preset: Option<ModelPresetData>,
    #[props(default)] linked: bool,
    onrestart: Option<EventHandler<()>>,
) -> Element {
    let toaster = use_toaster();
    let tracked = use_form_draft(|| draft);
    use_context_provider(|| crate::sections::ListedLimits(Signal::new(None)));
    let mut form = tracked.value;
    let mut creating = use_signal(|| None::<TargetKind>);
    let mut revision = use_signal(|| 0_u32);
    // The new provider or pool becomes the target, and the picker reads its list again.
    let mut created = move |(kind, id): (TargetKind, String)| {
        creating.set(None);
        let mut f = form.write();
        f.target_kind = kind;
        f.target_id = id;
        if kind == TargetKind::Pool {
            f.resource_team.clear();
        }
        drop(f);
        revision += 1;
    };
    let mut errors = use_signal(FieldErrors::default);
    let mut banner = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let editing = id.is_some();
    let cancel = id
        .as_deref()
        .map_or_else(|| Resource::Models.list(), |id| Resource::Models.detail(id));
    let submit = move |_| async move {
        if *busy.peek() {
            return;
        }
        banner.set(None);
        let (alias, data) = match form.read().check() {
            Ok(checked) => checked,
            Err(found) => return errors.set(found),
        };
        errors.set(FieldErrors::default());
        busy.set(true);
        tracked.hold();
        let result = match version {
            Some(version) => models::update(&alias, &RecordUpdateData { version, data }).await,
            None => {
                models::create(&RecordStoreData {
                    id: alias.clone(),
                    data,
                })
                .await
            }
        };
        busy.set(false);
        tracked.settle(
            result.is_ok(),
            matches!(result, Err(ApiError::Unauthorized)),
        );
        match result {
            Ok(saved) => {
                toaster.success(if editing {
                    "Model saved"
                } else {
                    "Model added"
                });
                navigator().replace(Resource::Models.detail(&saved.id));
            }
            Err(ApiError::Fields(found)) => errors.set(found),
            Err(other) => banner.set(Some(other.to_string())),
        }
    };
    rsx! {
        match (&preset, onrestart) {
            (Some(preset), restart) => rsx! {
                div { class: "note good preset-note",
                    Icon { name: IconName::Check }
                    span { "Started from " strong { "{preset.name}" } ". Figures from "
                        a { href: "{preset.source_url}", target: "_blank", rel: "noopener noreferrer", "{preset.source}" }
                        ", checked {preset.verified_at}."
                    }
                    if let Some(restart) = restart {
                        button { class: "button", r#type: "button", onclick: move |_| restart.call(()), "Change" }
                    }
                }
            },
            (None, Some(restart)) => rsx! {
                div { class: "note preset-note",
                    Icon { name: IconName::Info }
                    span { "Blank model. You enter its limits and prices." }
                    button { class: "button", r#type: "button", onclick: move |_| restart.call(()), "Start from a preset" }
                }
            },
            (None, None) if linked => rsx! {
                div { class: "note preset-note",
                    Icon { name: IconName::Info }
                    span { "No preset describes this model. Enter its limits and prices." }
                }
            },
            (None, None) => rsx! {},
        }
        FormPage {
            guard: tracked.guard(),
            invalid: errors.read().summary(),
            onsubmit: submit,
            cancel,
            submit: if editing { "Save changes" } else { "Create model" },
            busy: busy(),
            error: banner(),
            RouteSection { form, errors, editing, routes: preset.as_ref().map(|p| p.routes.clone()).unwrap_or_default(),
                oncreate: move |kind| creating.set(Some(kind)), revision }
            LimitsSection { form, errors, preset: preset.clone() }
            PricingSection { form, errors }
            AccessSection { form, errors }
            CaptureSection { form, errors }
            AdvancedSection { form, errors }
        }
        // Outside the model's form element, so the drawer's own form submits alone.
        if let Some(kind) = creating() {
            Drawer {
                title: if kind == TargetKind::Pool { "Create pool" } else { "Create provider" },
                onclose: move |_| creating.set(None),
                if kind == TargetKind::Pool {
                    PoolCreate { onsaved: move |id| created((kind, id)), oncancel: move |_| creating.set(None) }
                } else {
                    ProviderCreate { onsaved: move |id| created((kind, id)), oncancel: move |_| creating.set(None) }
                }
            }
        }
    }
}

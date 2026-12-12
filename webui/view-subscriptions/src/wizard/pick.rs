use super::disabled::{DisabledNotice, disabled_provider};
use super::upload::UploadCredential;
use crate::edit::plan_choices;
use bochi_ai_webui_client::{ApiError, FieldErrors};
use bochi_ai_webui_client_records::{connect, providers};
use bochi_ai_webui_kit_core::{ErrorState, Icon, IconName, Skeleton};
use bochi_ai_webui_kit_form::{Field, FormSection, Select, TextInput};
use bochi_ai_webui_paths::{param, with_param};
use bochi_ai_wire_providers::{ProviderAuthStyle, ProviderCatalogEntryData, SubscriptionPlan};
use bochi_ai_wire_subscriptions::{
    SubscriptionConnectData, SubscriptionConnectStartData, SubscriptionConnectedData,
};
use dioxus::prelude::*;

/// Step 1: a tile per subscription kind, then an optional plan and name, then sign-in or an upload.
/// `?kind=claude` preselects a tile, so a link from the providers page keeps its choice.
#[component]
pub(super) fn Pick(
    onstart: EventHandler<(ProviderCatalogEntryData, SubscriptionConnectData)>,
    onimported: EventHandler<(ProviderCatalogEntryData, SubscriptionConnectedData)>,
) -> Element {
    let mut catalog = use_resource(providers::catalog);
    let mut records = use_resource(providers::choices);
    let chosen = use_memo(move || {
        let kind = param(&router().full_route_string(), "kind")?;
        let read = catalog.read();
        read.as_ref()?
            .as_ref()
            .ok()?
            .iter()
            .find(|entry| {
                entry.auth_style == ProviderAuthStyle::Subscription && entry.kind.name() == kind
            })
            .cloned()
    });
    let mut plan = use_signal(String::new);
    let mut name = use_signal(String::new);
    let upload = param(&router().full_route_string(), "method").as_deref() == Some("upload");
    let mut errors = use_signal(FieldErrors::default);
    let mut banner = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let tiles = match &*catalog.read() {
        None => {
            return rsx! { div { class: "tile-grid", for _ in 0..2 { div { class: "tile", Skeleton { width: "50%" } Skeleton {} } } } };
        }
        Some(Err(error)) => {
            return rsx! { ErrorState { message: error.to_string(), onretry: move |_| catalog.restart() } };
        }
        Some(Ok(all)) => all
            .iter()
            .filter(|e| e.auth_style == ProviderAuthStyle::Subscription)
            .cloned()
            .collect::<Vec<_>>(),
    };
    // A failed provider read only hides the notice; sign-in still refuses a disabled provider.
    let disabled = chosen().and_then(|entry| {
        let read = records.read();
        let all = read.as_ref()?.as_ref().ok()?;
        disabled_provider(all, entry.kind)
    });
    let picked_plan = move || SubscriptionPlan::from_name(&plan.read());
    let picked_name = move || Some(name.read().trim().to_owned()).filter(|n| !n.is_empty());
    let start = move |_| {
        let Some(entry) = chosen() else { return };
        spawn(async move {
            if *busy.peek() {
                return;
            }
            banner.set(None);
            let body = SubscriptionConnectStartData {
                kind: Some(entry.kind),
                plan: picked_plan(),
                name: picked_name(),
                ..Default::default()
            };
            busy.set(true);
            let result = connect::start(&body).await;
            busy.set(false);
            match result {
                Ok(session) => onstart.call((entry, session)),
                Err(ApiError::Fields(found)) => errors.set(found),
                Err(other) => banner.set(Some(other.to_string())),
            }
        });
    };
    let error = move |field: &str| errors.read().get(field).map(str::to_owned);
    // Mirrors the sample accounts' names, such as claude-max-ada.
    let example = match chosen().map(|e| e.kind) {
        Some(bochi_ai_wire_providers::ProviderKind::Codex) => "codex-pro-ada",
        Some(bochi_ai_wire_providers::ProviderKind::Antigravity) => "antigravity-pro-ada",
        _ => "claude-max-ada",
    };
    let options = chosen().map(|entry| rsx! {
        Field { label: "Plan", id: "connect-plan", required: false, error: error("plan"),
            help: "Used when the provider does not reveal the plan. You can confirm it later.",
            Select { id: "connect-plan", value: plan(), placeholder: "Detect automatically", options: plan_choices(Some(entry.kind), None), onchange: move |v| plan.set(v) }
        }
        Field { label: "Name", id: "connect-name", required: false, error: error("name"), help: "Leave blank to name the account after its email.",
            TextInput { id: "connect-name", value: name(), maxlength: 128, placeholder: example, invalid: error("name").is_some(), oninput: move |v| name.set(v) }
        }
    });
    rsx! {
        ul { class: "tile-grid", role: "radiogroup", aria_label: "Subscription",
            for entry in tiles {
                li { key: "{entry.id}",
                    button {
                        r#type: "button",
                        role: "radio",
                        aria_checked: "{chosen().is_some_and(|c| c.id == entry.id)}",
                        class: if chosen().is_some_and(|c| c.id == entry.id) { "tile selected" } else { "tile" },
                        onclick: { let kind = entry.kind.name(); move |_| {
                            plan.set(String::new());
                            let route = with_param(&history().current_route(), "method", None);
                            navigator().push(with_param(&route, "kind", Some(kind)));
                        } },
                        span { class: "tile-title", "{entry.name}" }
                        span { class: "tile-body", "{entry.description}" }
                        span { class: "tile-meta", {entry.plans.iter().map(|p| p.label.clone()).collect::<Vec<_>>().join(" · ")} }
                    }
                }
            }
        }
        if let Some(entry) = chosen() {
            div { class: "form-page wizard-options",
                if let Some(provider) = disabled.clone() {
                    DisabledNotice { provider, name: entry.name.clone(), onenabled: move |_| records.restart() }
                }
                if let Some(message) = banner() { div { class: "form-error", role: "alert", "{message}" } }
                if let Some(caution) = entry.sign_in.as_ref().and_then(|s| s.caution.clone()) {
                    div { class: "note warn", role: "note", Icon { name: IconName::Alert } span { "{caution}" } }
                }
                if upload && entry.sign_in.as_ref().is_some_and(|s| s.credential_file.is_some()) {
                    UploadCredential {
                        entry: entry.clone(),
                        plan: picked_plan(),
                        name: picked_name(),
                        onimported: { let entry = entry.clone(); move |done| onimported.call((entry.clone(), done)) },
                        onsignin: move |_| { navigator().push(with_param(&history().current_route(), "method", None)); },
                        FormSection { title: "Optional", description: "The file usually says. Fill these in where it does not.",
                            {options}
                        }
                    }
                } else {
                    FormSection { title: "Options", description: "Both are optional. Sign-in fills them in where the provider says.",
                        {options}
                    }
                    footer { class: "form-footer",
                        if entry.sign_in.as_ref().is_some_and(|s| s.credential_file.is_some()) {
                            button { r#type: "button", class: "button link", onclick: move |_| { navigator().push(with_param(&history().current_route(), "method", Some("upload"))); }, "Import a credential file instead" }
                        }
                        button { r#type: "button", class: "button primary", disabled: busy() || disabled.is_some(), onclick: start,
                            if busy() { "Starting…" } else { "Continue to sign-in" }
                        }
                    }
                }
            }
        }
    }
}

use crate::signed_in::PoolMoves;
use bochi_ai_webui_client::{ApiError, FieldErrors};
use bochi_ai_webui_client_records::{providers, subscriptions};
use bochi_ai_webui_kit_core::{
    Crumb, ErrorState, Icon, IconName, PageHeader, Skeleton, use_toaster,
};
use bochi_ai_webui_kit_form::{
    Choice, Field, FormPage, FormSection, Segmented, Select, TextInput, use_form_draft,
};
use bochi_ai_webui_kit_overlay::Modal;
use bochi_ai_webui_paths::Resource;
use bochi_ai_wire_meta::RecordUpdateData;
use bochi_ai_wire_providers::{ProviderKind, SubscriptionPlan};
use bochi_ai_wire_subscriptions::{PoolMovesData, SubscriptionAccountData};
use dioxus::prelude::*;

async fn load(
    id: String,
) -> Result<(SubscriptionAccountData, Option<ProviderKind>, String), ApiError> {
    let record = subscriptions::get(&id).await?;
    let provider = providers::get(&record.data.provider).await.ok();
    let kind = provider.as_ref().map(|p| p.data.kind);
    let name = provider
        .and_then(|p| p.data.name)
        .unwrap_or_else(|| record.data.provider.clone());
    Ok((record, kind, name))
}

/// The plans a kind sells, keeping the stored plan listed even if the kind no longer offers it.
pub(crate) fn plan_choices(
    kind: Option<ProviderKind>,
    keep: Option<SubscriptionPlan>,
) -> Vec<Choice> {
    let mut plans = kind
        .map(SubscriptionPlan::offered_by)
        .unwrap_or_default()
        .to_vec();
    if let Some(plan) = keep.filter(|p| !plans.contains(p)) {
        plans.push(plan);
    }
    plans
        .into_iter()
        .map(|p| Choice::new(p.name(), p.label()))
        .collect()
}

/// `/subscriptions/:id/edit`: the account's name, plan and whether pools route to it.
#[component]
pub(crate) fn AccountEdit(id: String) -> Element {
    let lookup = id.clone();
    let mut loaded = use_resource(move || load(lookup.clone()));
    let read = loaded.read();
    let mut crumbs = vec![Crumb::link("Subscriptions", Resource::Subscriptions.list())];
    if let Some(Ok((record, _, _))) = &*read {
        let name = record
            .data
            .name
            .clone()
            .or_else(|| record.data.email.clone())
            .unwrap_or_else(|| id.clone());
        crumbs.push(Crumb::link(name, Resource::Subscriptions.detail(&id)));
    }
    crumbs.push(Crumb::here("Edit"));
    rsx! {
        PageHeader { title: "Edit subscription", crumbs }
        match &*read {
            None => rsx! { div { class: "form-page", Skeleton { width: "40%" } Skeleton {} } },
            Some(Err(error)) => rsx! { ErrorState { message: error.to_string(), onretry: move |_| loaded.restart() } },
            Some(Ok((record, kind, provider))) => rsx! {
                EditFields { record: record.clone(), kind: *kind, provider: provider.clone() }
            },
        }
    }
}

/// The edit form as typed, kept across a sign-in round trip.
#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct AccountDraft {
    name: String,
    plan: SubscriptionPlan,
    enabled: bool,
}

#[component]
fn EditFields(
    record: SubscriptionAccountData,
    kind: Option<ProviderKind>,
    provider: String,
) -> Element {
    let toaster = use_toaster();
    let tracked = use_form_draft(|| AccountDraft {
        name: record.data.name.clone().unwrap_or_default(),
        plan: record.data.plan,
        enabled: record.data.enabled,
    });
    let mut form = tracked.value;
    let mut errors = use_signal(FieldErrors::default);
    let mut banner = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let mut moved = use_signal(|| None::<PoolMovesData>);
    let id = record.id.clone();
    let stored = record.clone();
    let submit = move |_| {
        let mut data = stored.data.clone();
        let version = stored.version;
        let id = stored.id.clone();
        spawn(async move {
            if *busy.peek() {
                return;
            }
            banner.set(None);
            let draft = form.read().clone();
            let text = draft.name.trim().to_owned();
            if !is_valid_account_name(&text) {
                let mut found = FieldErrors::default();
                found.insert("name", "Use up to 128 bytes on one line.");
                return errors.set(found);
            }
            errors.set(FieldErrors::default());
            data.name = Some(text).filter(|t| !t.is_empty());
            data.plan = draft.plan;
            data.enabled = draft.enabled;
            busy.set(true);
            tracked.hold();
            let result = subscriptions::update(&id, &RecordUpdateData { version, data }).await;
            busy.set(false);
            tracked.settle(
                result.is_ok(),
                matches!(result, Err(ApiError::Unauthorized)),
            );
            match result {
                Ok(saved) => {
                    toaster.success("Subscription saved");
                    if saved.pool_moves.is_empty() {
                        navigator().replace(Resource::Subscriptions.detail(&id));
                    } else {
                        moved.set(Some(saved.pool_moves));
                    }
                }
                Err(ApiError::Fields(found)) => errors.set(found),
                Err(other) => banner.set(Some(other.to_string())),
            }
        });
    };
    let error = move |field: &str| errors.read().get(field).map(str::to_owned);
    let fallback = record
        .data
        .email
        .clone()
        .unwrap_or_else(|| record.id.clone());
    rsx! {
        FormPage { onsubmit: submit, cancel: Resource::Subscriptions.detail(&id), submit: "Save changes", busy: busy(), error: banner(),
            guard: tracked.guard(), invalid: errors.read().summary(),
            FormSection { title: "Account", description: "The provider and email come from sign-in and cannot change here.",
                Field { label: "Name", id: "sub-name", required: false, error: error("name"), help: "Shown in lists and logs. Leave blank to use {fallback}.",
                    TextInput { id: "sub-name", value: form.read().name.clone(), maxlength: 128, placeholder: fallback.clone(), invalid: error("name").is_some(), oninput: move |v| form.write().name = v }
                }
                Field { label: "Provider", id: "sub-provider", help: "Sign in again to move the credential to another account.",
                    TextInput { id: "sub-provider", value: provider.clone(), disabled: true, oninput: |_| {} }
                }
            }
            FormSection { title: "Routing", description: "Pools pick accounts with the pool's plan. Paused accounts are skipped.",
                Field { label: "Plan", id: "sub-plan", error: error("plan"), help: "Match the plan you pay for. Changing it moves the account out of pools on the old plan.",
                    Select { id: "sub-plan", value: form.read().plan.name(), options: plan_choices(kind, Some(record.data.plan)),
                        onchange: move |v: String| if let Some(p) = SubscriptionPlan::from_name(&v) { form.write().plan = p },
                    }
                }
                Field { label: "Routing", id: "sub-routing", help: "Pausing keeps the credential and quota checks running.",
                    Segmented { label: "Routing", value: if form.read().enabled { "on" } else { "off" },
                        options: vec![Choice::new("on", "Active"), Choice::new("off", "Paused")],
                        onchange: move |v: String| form.write().enabled = v == "on",
                    }
                }
            }
        }
        if let Some(moves) = moved() {
            Modal { title: "Plan changed",
                onclose: { let id = id.clone(); move |_| { navigator().replace(Resource::Subscriptions.detail(&id)); } },
                actions: rsx! {
                    button { r#type: "button", class: "button primary",
                        onclick: { let id = id.clone(); move |_| { navigator().replace(Resource::Subscriptions.detail(&id)); } },
                        "Done"
                    }
                },
                div { class: "note warn", role: "status", Icon { name: IconName::Info }
                    div { class: "cell-stack", PoolMoves { moves, provider: record.data.provider.clone(), plan: form.read().plan } }
                }
            }
        }
    }
}

/// Matches the backend's `validate_label`: up to 128 UTF-8 bytes and no control characters.
fn is_valid_account_name(text: &str) -> bool {
    text.len() <= 128 && !text.chars().any(char::is_control)
}

#[cfg(test)]
mod tests {
    use super::is_valid_account_name;

    #[test]
    fn account_name_checks_utf8_byte_length_not_char_count() {
        assert!(is_valid_account_name(&"a".repeat(128)));
        assert!(!is_valid_account_name(&"a".repeat(129)));
        // 33 four-byte emoji = 33 chars, 132 UTF-8 bytes -> must be rejected.
        assert!(!is_valid_account_name(&"🚀".repeat(33)));
        assert!(is_valid_account_name(&"🚀".repeat(32)));
        assert!(!is_valid_account_name("bad\nname"));
    }
}

use super::draft::PoolDraft;
use super::labels::{
    STALE, STRATEGIES, stale_label, stale_name, strategy_from_name, strategy_help, strategy_label,
    strategy_name,
};
use super::members::MembersEditor;
use super::unpriced::UnpricedModels;
use bochi_ai_webui_client::{ApiError, FieldErrors};
use bochi_ai_webui_client_records::pools;
use bochi_ai_webui_kit_core::{Id, use_toaster};
use bochi_ai_webui_kit_form::{
    Choice, EntityPicker, Field, FormPage, FormSection, NumberInput, Select, Switch, TextInput,
    use_form_draft,
};
use bochi_ai_webui_lookup_retry::LookupRetry;
use bochi_ai_webui_paths::Resource;
use bochi_ai_wire_meta::{RecordStoreData, RecordUpdateData};
use bochi_ai_wire_providers::SubscriptionPlan;
use dioxus::prelude::*;

/// The pool form for create and edit: route, members, balancing and fallback.
#[component]
pub(crate) fn PoolFields(
    id: Option<String>,
    version: Option<i64>,
    draft: PoolDraft,
    /// Set inside another form's drawer: called with the new ID instead of opening its page.
    #[props(default)]
    onsaved: Option<EventHandler<String>>,
    #[props(default)] oncancel: Option<EventHandler<()>>,
) -> Element {
    let toaster = use_toaster();
    let editing = id.is_some();
    let tracked = use_form_draft(|| draft);
    let mut form = tracked.value;
    let mut errors = use_signal(FieldErrors::default);
    let mut banner = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let mut providers = use_resource(super::lookups::providers);
    let mut accounts = use_resource(super::lookups::accounts);
    // A failed lookup says so in its picker and offers Retry, never an empty list.
    let providers_failed =
        matches!(&*providers.read(), Some(Err(_))).then(|| "Could not load providers.".to_owned());
    let accounts_failed =
        matches!(&*accounts.read(), Some(Err(_))).then(|| "Could not load accounts.".to_owned());
    let known = providers
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned();
    let draft = form.read().clone();
    let kind = known
        .as_ref()
        .and_then(|all| all.get(&draft.provider))
        .map(|p| p.kind);
    let error = move |field: &str| errors.read().get(field).map(str::to_owned);
    let cancel = id
        .as_deref()
        .map_or_else(|| Resource::Pools.list(), |id| Resource::Pools.detail(id));
    let submit = move |_| {
        let id = id.clone();
        async move {
            if *busy.peek() {
                return;
            }
            banner.set(None);
            let (pool_id, data) = match form.read().check(editing, kind) {
                Ok(checked) => checked,
                Err(found) => return errors.set(found),
            };
            errors.set(FieldErrors::default());
            busy.set(true);
            tracked.hold();
            let result = match (&id, version) {
                (Some(id), Some(version)) => {
                    pools::update(id, &RecordUpdateData { version, data }).await
                }
                _ => pools::create(&RecordStoreData { id: pool_id, data }).await,
            };
            busy.set(false);
            tracked.settle(
                result.is_ok(),
                matches!(result, Err(ApiError::Unauthorized)),
            );
            match result {
                Ok(saved) => {
                    toaster.success(if editing {
                        "Pool saved"
                    } else {
                        "Pool created"
                    });
                    match onsaved {
                        Some(done) => done.call(saved.id),
                        None => {
                            navigator().replace(Resource::Pools.detail(&saved.id));
                        }
                    }
                }
                Err(ApiError::Fields(found)) => errors.set(found),
                Err(other) => banner.set(Some(other.to_string())),
            }
        }
    };
    let provider_choices = known.as_ref().map(|all| {
        all.iter()
            .filter(|(_, p)| !SubscriptionPlan::offered_by(p.kind).is_empty())
            .map(|(id, p)| Choice::new(id.clone(), p.name.clone()).hint(id.clone()))
            .collect::<Vec<_>>()
    });
    let fallback_choices = known.as_ref().map(|all| {
        all.iter()
            .filter(|(_, p)| p.is_fallback_eligible())
            .map(|(id, p)| Choice::new(id.clone(), p.name.clone()).hint(id.clone()))
            .collect::<Vec<_>>()
    });
    let plans = kind
        .map(SubscriptionPlan::offered_by)
        .unwrap_or_default()
        .iter()
        .map(|plan| Choice::new(plan.name(), plan.label()))
        .collect::<Vec<_>>();
    let strategy = strategy_from_name(&draft.strategy).unwrap_or_default();
    rsx! {
        FormPage {
            guard: tracked.guard(),
            invalid: errors.read().summary(),
            onsubmit: submit,
            cancel,
            oncancel,
            submit: if editing { "Save changes" } else { "Create pool" },
            busy: busy(),
            error: banner(),
            FormSection { title: "Basics", description: "Models target the pool as pool:ID.",
                if editing {
                    Field { label: "ID", id: "pool-id", help: "Models refer to the pool by this ID, so it cannot change.", Id { value: draft.id.clone(), head: 32 } }
                } else {
                    Field { label: "ID", id: "pool-id", error: error("id"), help: "Short and lowercase, for example claude-max.",
                        TextInput { id: "pool-id", value: draft.id.clone(), mono: true, maxlength: 128, invalid: error("id").is_some(), oninput: move |v| form.write().id = v }
                    }
                }
                Field { label: "Name", id: "pool-name", required: false, error: error("name"), help: "Shown in lists. Leave blank to use the ID.",
                    TextInput { id: "pool-name", value: draft.name.clone(), maxlength: 128, invalid: error("name").is_some(), oninput: move |v| form.write().name = v }
                }
            }
            FormSection { title: "Accounts", description: "Every member shares one provider and plan, so their quotas compare.",
                div { class: "field-row",
                    Field { label: "Provider", id: "pool-provider", error: error("provider"), help: "Only subscription providers have accounts.",
                        EntityPicker { id: "pool-provider", value: draft.provider.clone(), placeholder: "Search providers", invalid: error("provider").is_some(), options: provider_choices,
                            error: providers_failed.clone(),
                            onchange: move |v| { let mut f = form.write(); f.provider = v; f.plan.clear(); f.members.clear(); } }
                        LookupRetry { error: providers_failed.clone(), onretry: move |_| providers.restart() }
                    }
                    Field { label: "Plan", id: "pool-plan", error: error("plan"), help: "Changing it clears members on another plan.",
                        Select { id: "pool-plan", value: draft.plan.clone(), options: plans, placeholder: if kind.is_some() { "Choose a plan" } else { "Choose the provider first" },
                            disabled: kind.is_none(), invalid: error("plan").is_some(),
                            onchange: move |v| { let mut f = form.write(); f.plan = v; f.members.clear(); } }
                    }
                }
                MembersEditor { form, accounts: accounts.read().as_ref().and_then(|r| r.as_ref().ok()).cloned(), error: error("members"), failed: accounts_failed.clone() }
                LookupRetry { error: accounts_failed, onretry: move |_| accounts.restart() }
            }
            FormSection { title: "Balancing", description: "How the gateway picks an account for each request.",
                Field { label: "Strategy", id: "pool-strategy", help: strategy_help(strategy),
                    Select { id: "pool-strategy", value: draft.strategy.clone(), onchange: move |v| form.write().strategy = v,
                        options: STRATEGIES.iter().map(|s| Choice::new(strategy_name(*s), strategy_label(*s))).collect() }
                }
                div { class: "field-row",
                    Field { label: "Reserve", id: "pool-reserve", error: error("reserve_percent"), help: "Stop using an account with less than this share of quota left.",
                        NumberInput { id: "pool-reserve", value: draft.reserve.clone(), suffix: "%", invalid: error("reserve_percent").is_some(),
                            oninput: move |v| form.write().reserve = v }
                    }
                    Field { label: "Quota freshness", id: "pool-fresh", error: error("max_age_seconds"), help: "Quota readings older than this count as unknown.",
                        NumberInput { id: "pool-fresh", value: draft.freshness_minutes.clone(), suffix: "minutes", invalid: error("max_age_seconds").is_some(),
                            oninput: move |v| form.write().freshness_minutes = v }
                    }
                }
                Field { label: "Unknown quota", id: "pool-stale", help: "What to do with an account whose quota reading is missing or old.",
                    Select { id: "pool-stale", value: draft.stale.clone(), onchange: move |v| form.write().stale = v,
                        options: STALE.iter().map(|s| Choice::new(stale_name(*s), stale_label(*s))).collect() }
                }
                Switch { label: "Keep sessions on one account", checked: draft.affinity, onchange: move |on| form.write().affinity = on,
                    help: "A conversation stays on the account that started it, which keeps the provider's prompt cache warm." }
            }
            FormSection { title: "Fallback", description: "Where requests go when every account is spent.",
                Field { label: "Fallback provider", id: "pool-fallback", required: false, error: error("fallback"),
                    help: "A metered provider billed at the model's prices. Leave empty to refuse requests instead.",
                    EntityPicker { id: "pool-fallback", value: draft.fallback.clone(), clearable: true, placeholder: "Search metered providers", options: fallback_choices,
                        error: providers_failed.clone(),
                        onchange: move |v| form.write().fallback = v }
                    LookupRetry { error: providers_failed, onretry: move |_| providers.restart() }
                }
                if !draft.fallback.trim().is_empty() && editing {
                    UnpricedModels { pool: draft.id.clone() }
                }
            }
        }
    }
}

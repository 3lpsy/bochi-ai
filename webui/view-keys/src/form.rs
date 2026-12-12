use super::{draft::KeyDraft, expiry::Expiry};
use bochi_ai_webui_client::{ApiError, FieldErrors};
use bochi_ai_webui_client_records::keys;
use bochi_ai_webui_kit_core::{Crumb, ErrorState, PageHeader, Skeleton, now, use_toaster};
use bochi_ai_webui_kit_form::{
    Choice, DatePicker, EntityPicker, Field, FormPage, FormSection, MoneyInput, MultiSelect,
    Segmented, TextInput, lookup_error, use_form_draft,
};
use bochi_ai_webui_kit_overlay::SecretModal;
use bochi_ai_webui_lookup_retry::LookupRetry;
use bochi_ai_webui_paths::Resource;
use chrono::NaiveDate;
use dioxus::prelude::*;

/// `/keys/new` and `/keys/:id/edit`. Editing loads the key first so the form starts from it.
#[component]
pub(crate) fn KeyForm(id: Option<String>) -> Element {
    let lookup = id.clone();
    let mut existing = use_resource(move || {
        let id = lookup.clone();
        async move {
            match id {
                Some(id) => keys::info(&id).await.map(Some),
                None => Ok(None),
            }
        }
    });
    let read = existing.read();
    let title = if id.is_some() {
        "Edit virtual key"
    } else {
        "Create virtual key"
    };
    let mut crumbs = vec![Crumb::link("Virtual keys", Resource::Keys.list())];
    match (&*read, &id) {
        (Some(Ok(Some(key))), Some(id)) => {
            crumbs.push(Crumb::link(
                key.data.key_alias.clone(),
                Resource::Keys.detail(id),
            ));
            crumbs.push(Crumb::here("Edit"));
        }
        _ => crumbs.push(Crumb::here(if id.is_some() { "Edit" } else { "New" })),
    }
    rsx! {
        PageHeader { title, crumbs }
        match &*read {
            None => rsx! { div { class: "form-page", Skeleton { width: "40%" } Skeleton {} Skeleton { width: "60%" } } },
            Some(Err(error)) => rsx! { ErrorState { message: error.to_string(), onretry: move |_| existing.restart() } },
            Some(Ok(key)) => rsx! {
                KeyFields {
                    id: id.clone(),
                    version: key.as_ref().map(|k| k.version),
                    draft: key.as_ref().map_or_else(KeyDraft::blank, |k| KeyDraft::from_key(&k.data)),
                }
            },
        }
    }
}

#[component]
fn KeyFields(id: Option<String>, version: Option<i64>, draft: KeyDraft) -> Element {
    let toaster = use_toaster();
    let editing = id.is_some();
    let keep_team = editing
        .then(|| draft.team.clone())
        .filter(|t| !t.is_empty());
    let tracked = use_form_draft(|| draft);
    let mut form = tracked.value;
    let mut errors = use_signal(FieldErrors::default);
    let mut banner = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let mut issued = use_signal(|| None::<(String, String)>);
    let mut teams = use_resource(move || super::lookups::teams(keep_team.clone()));
    let mut users = use_resource(super::lookups::users);
    let mut budgets = use_resource(super::lookups::budgets);
    let mut aliases = use_resource(super::lookups::model_aliases);
    let team_list = teams.read().as_ref().and_then(|r| r.as_ref().ok()).cloned();
    let grants = team_list.as_ref().and_then(|teams| {
        teams
            .iter()
            .find(|(choice, _)| choice.value == form.read().team)
            .map(|(_, models)| models.clone())
    });
    let grants_all = grants
        .as_ref()
        .is_some_and(|list| list.iter().any(|m| m == "*"));
    let model_choices = super::lookups::resolve_model_choices(
        &form.read().team,
        grants.as_deref(),
        aliases
            .read()
            .as_ref()
            .and_then(|r| r.as_ref().ok())
            .map(Vec::as_slice),
    );
    let failed = lookup_error(teams.read().as_ref(), "teams");
    let models_failed = if grants_all {
        lookup_error(aliases.read().as_ref(), "models")
    } else {
        None
    };
    let error = move |field: &str| errors.read().get(field).map(str::to_owned);
    let cancel = id
        .as_deref()
        .map_or_else(|| Resource::Keys.list(), |id| Resource::Keys.detail(id));
    let submit = {
        let id = id.clone();
        move |_| {
            let id = id.clone();
            async move {
                if *busy.peek() {
                    return;
                }
                banner.set(None);
                let request = match form.read().check(now()) {
                    Ok(request) => request,
                    Err(found) => return errors.set(found),
                };
                errors.set(FieldErrors::default());
                busy.set(true);
                tracked.hold();
                let result = match (&id, version) {
                    (Some(id), Some(version)) => keys::update(id, version, request.edit())
                        .await
                        .map(|saved| (saved.key_id, None)),
                    _ => keys::issue(&request.create())
                        .await
                        .map(|made| (made.key_id, Some(made.secret))),
                };
                busy.set(false);
                tracked.settle(
                    result.is_ok(),
                    matches!(result, Err(ApiError::Unauthorized)),
                );
                match result {
                    Ok((key_id, Some(secret))) => issued.set(Some((key_id, secret))),
                    Ok((key_id, None)) => {
                        toaster.success("Virtual key saved");
                        navigator().replace(Resource::Keys.detail(&key_id));
                    }
                    Err(ApiError::Fields(found)) => errors.set(found),
                    Err(other) => banner.set(Some(other.to_string())),
                }
            }
        }
    };
    let draft = form.read().clone();
    rsx! {
        FormPage {
            guard: tracked.guard(),
            invalid: errors.read().summary(),
            onsubmit: submit,
            cancel,
            submit: if editing { "Save changes" } else { "Create virtual key" },
            busy: busy(),
            error: banner(),
            FormSection { title: "Basics", description: "Name the key after the app that uses it. Requests are billed to its team.",
                Field { label: "Alias", id: "key-alias", error: error("key_alias"), help: "Shown in logs and usage, for example billing-worker.",
                    TextInput { id: "key-alias", value: draft.alias.clone(), invalid: error("key_alias").is_some(), placeholder: "billing-worker", oninput: move |v| form.write().alias = v }
                }
                Field { label: "Team", id: "key-team", error: error("team_id"),
                    help: if editing { "A key stays with the team it was created in." } else { "The key can use only models this team grants." },
                    EntityPicker {
                        id: "key-team",
                        value: draft.team.clone(),
                        disabled: editing,
                        invalid: error("team_id").is_some(),
                        placeholder: "Search teams",
                        options: team_list.map(|teams| teams.into_iter().map(|(choice, _)| choice).collect()),
                        error: failed.clone(),
                        onchange: move |v| { let mut f = form.write(); f.team = v; f.models.clear(); },
                    }
                    LookupRetry { error: failed.clone(), onretry: move |_| teams.restart() }
                }
                Field { label: "Owner", id: "key-owner", required: false, help: "The person responsible for this key.",
                    EntityPicker { id: "key-owner", value: draft.owner.clone(), clearable: true, placeholder: "Search users",
                        options: users.read().as_ref().and_then(|r| r.as_ref().ok()).cloned(),
                        error: lookup_error(users.read().as_ref(), "users"),
                        onchange: move |v| form.write().owner = v,
                    }
                    LookupRetry { error: lookup_error(users.read().as_ref(), "users"), onretry: move |_| users.restart() }
                }
            }
            FormSection { title: "Models", description: "Limit the key to fewer models than its team grants, or follow the team.",
                Segmented { label: "Model access", value: if draft.all_models { "all" } else { "pick" },
                    options: vec![Choice::new("all", "All team models"), Choice::new("pick", "Choose models")],
                    onchange: move |v: String| form.write().all_models = v == "all",
                }
                if !draft.all_models {
                    Field { label: "Models", id: "key-models", error: error("models"),
                        help: if draft.team.is_empty() { "Choose a team first." } else { "Only models the team grants are listed." },
                        MultiSelect { id: "key-models", selected: draft.models.clone(), options: model_choices, invalid: error("models").is_some(), placeholder: "Add a model",
                            error: failed.clone().or_else(|| models_failed.clone()), empty: if draft.team.is_empty() { "Choose a team first" } else { "The team grants no models" }, onchange: move |v| form.write().models = v }
                        LookupRetry { error: models_failed, onretry: move |_| aliases.restart() }
                    }
                }
            }
            FormSection { title: "Limits", description: "The gateway refuses requests once a limit is reached.",
                bochi_ai_webui_limits_help::LimitsHelp {}
                Field { label: "Monthly limit", id: "key-limit", required: false, error: error("max_budget_micros"), help: "Spend cap in USD, reset on the first of each month. Leave blank for no cap.",
                    MoneyInput { id: "key-limit", value: draft.limit.clone(), placeholder: "60.00", suffix: "per month", invalid: error("max_budget_micros").is_some(), oninput: move |v| form.write().limit = v }
                }
                Field { label: "Budget", id: "key-budget", required: false, help: "A reusable cap that also applies to this key. The lower of the two stops it first.",
                    EntityPicker { id: "key-budget", value: draft.budget.clone(), clearable: true, placeholder: "Search budgets",
                        options: budgets.read().as_ref().and_then(|r| r.as_ref().ok()).cloned(),
                        error: lookup_error(budgets.read().as_ref(), "budgets"),
                        onchange: move |v| form.write().budget = v,
                    }
                    LookupRetry { error: lookup_error(budgets.read().as_ref(), "budgets"), onretry: move |_| budgets.restart() }
                }
                Field { label: "Expires", id: "key-expiry", error: error("expires_at"), help: "After this the key stops working. Custom dates expire at 00:00 UTC.",
                    Segmented { label: "Expiry", value: draft.expiry.code(),
                        options: Expiry::PRESETS.iter().map(|(_, code, text)| Choice::new(*code, *text)).collect(),
                        onchange: move |v: String| form.write().expiry = Expiry::from_code(&v),
                    }
                    if draft.expiry == Expiry::Custom {
                        DatePicker { id: "key-expiry", value: draft.expiry_date.parse::<NaiveDate>().ok(), today: now().date_naive(),
                            min: now().date_naive().succ_opt(), invalid: error("expires_at").is_some(),
                            onchange: move |day: NaiveDate| form.write().expiry_date = day.to_string() }
                    }
                }
            }
        }
        if let Some((key_id, secret)) = issued() {
            SecretModal {
                title: "Virtual key created",
                snippet: super::snippet::curl(&secret),
                secret,
                ondone: move |_| { navigator().replace(Resource::Keys.detail(&key_id)); },
            }
        }
    }
}

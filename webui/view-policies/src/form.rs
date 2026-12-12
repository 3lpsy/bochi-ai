use super::draft::{LIMITS, PolicyDraft};
use bochi_ai_webui_client::{ApiError, FieldErrors};
use bochi_ai_webui_client_records::policies;
use bochi_ai_webui_kit_core::{Crumb, ErrorState, PageHeader, Skeleton, use_toaster};
use bochi_ai_webui_kit_form::{
    Choice, EntityPicker, Field, FormPage, FormSection, NumberInput, Switch, lookup_error,
    use_form_draft,
};
use bochi_ai_webui_lookup_retry::LookupRetry;
use bochi_ai_webui_paths::Resource;
use bochi_ai_wire_meta::{RecordStoreData, RecordUpdateData};
use bochi_ai_wire_policy::TeamPolicyConfigData;
use dioxus::prelude::*;

/// `/policies/new` and `/policies/:id/edit`. Editing loads the policy first.
#[component]
pub(crate) fn PolicyForm(id: Option<String>) -> Element {
    let lookup = id.clone();
    let mut existing = use_resource(move || {
        let id = lookup.clone();
        async move {
            match id {
                Some(id) => policies::get_one(&id).await.map(Some),
                None => Ok(None),
            }
        }
    });
    let title = if id.is_some() {
        "Edit policy"
    } else {
        "Create policy"
    };
    let mut crumbs = vec![Crumb::link("Policies", Resource::Policies.list())];
    if let Some(id) = &id {
        crumbs.push(Crumb::link(id.clone(), Resource::Policies.detail(id)));
        crumbs.push(Crumb::here("Edit"));
    } else {
        crumbs.push(Crumb::here("New"));
    }
    rsx! {
        PageHeader { title, crumbs }
        match &*existing.read() {
            None => rsx! { div { class: "form-page", Skeleton { width: "40%" } Skeleton {} Skeleton { width: "60%" } } },
            Some(Err(error)) => rsx! { ErrorState { message: error.to_string(), onretry: move |_| existing.restart() } },
            Some(Ok(record)) => rsx! {
                PolicyFields {
                    id: id.clone(),
                    version: record.as_ref().map(|r| r.version),
                    draft: PolicyDraft::from_config(
                        id.as_deref().unwrap_or_default(),
                        record.as_ref().map_or(&TeamPolicyConfigData::default(), |r| &r.data),
                    ),
                }
            },
        }
    }
}

#[component]
fn PolicyFields(id: Option<String>, version: Option<i64>, draft: PolicyDraft) -> Element {
    let toaster = use_toaster();
    let editing = id.is_some();
    let tracked = use_form_draft(|| draft);
    let mut form = tracked.value;
    let mut errors = use_signal(FieldErrors::default);
    let mut banner = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let mut teams = use_resource(super::lookups::team_names);
    let mut taken = use_resource(policies::all);
    // A team holds one policy, so the picker offers only teams without one.
    let choices = match (
        teams.read().as_ref().and_then(|r| r.as_ref().ok()),
        taken.read().as_ref().and_then(|r| r.as_ref().ok()),
    ) {
        (Some(names), Some(existing)) => Some(
            names
                .iter()
                .filter(|(team, _)| editing || !existing.iter().any(|p| &p.id == *team))
                .map(|(team, name)| Choice::new(team.clone(), name.clone()).hint(team.clone()))
                .collect::<Vec<_>>(),
        ),
        _ => None,
    };
    // Either lookup failing leaves the picker without a trustworthy list.
    let failed = lookup_error(teams.read().as_ref(), "teams")
        .or_else(|| lookup_error(taken.read().as_ref(), "policies"));
    let error = move |field: &str| errors.read().get(field).map(str::to_owned);
    let cancel = id.as_deref().map_or_else(
        || Resource::Policies.list(),
        |id| Resource::Policies.detail(id),
    );
    let submit = move |_| async move {
        if *busy.peek() {
            return;
        }
        banner.set(None);
        let config = match form.read().check() {
            Ok(config) => config,
            Err(found) => return errors.set(found),
        };
        errors.set(FieldErrors::default());
        busy.set(true);
        let team = form.read().team.clone();
        tracked.hold();
        let result = match version {
            Some(version) => {
                policies::update(
                    &team,
                    &RecordUpdateData {
                        version,
                        data: config,
                    },
                )
                .await
            }
            None => {
                policies::create(&RecordStoreData {
                    id: team.clone(),
                    data: config,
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
                toaster.success("Policy saved");
                navigator().replace(Resource::Policies.detail(&saved.id));
            }
            Err(ApiError::Fields(found)) => errors.set(found),
            Err(other) => banner.set(Some(other.to_string())),
        }
    };
    let draft = form.read().clone();
    rsx! {
        FormPage {
            guard: tracked.guard(),
            invalid: errors.read().summary(),
            onsubmit: submit,
            cancel,
            submit: if editing { "Save changes" } else { "Create policy" },
            busy: busy(),
            error: banner(),
            FormSection { title: "Team", description: "A policy applies to every key of one team.",
                Field { label: "Team", id: "policy-team", error: error("id"),
                    help: if editing { "A policy stays with its team." } else { "Only teams without a policy are listed." },
                    EntityPicker {
                        id: "policy-team",
                        value: draft.team.clone(),
                        disabled: editing,
                        invalid: error("id").is_some(),
                        placeholder: "Search teams",
                        options: choices,
                        error: failed.clone(),
                        onchange: move |v| form.write().team = v,
                    }
                    LookupRetry { error: failed, onretry: move |_| { teams.restart(); taken.restart(); } }
                }
            }
            FormSection { title: "Limits", description: "Requests over a limit get HTTP 429 until the minute window frees up.",
                bochi_ai_webui_limits_help::LimitsHelp {}
                for (index, limit) in LIMITS.iter().enumerate() {
                    Field { key: "{limit.field}", label: limit.label, id: "policy-{limit.field}", error: error(limit.field), help: limit.help, required: !limit.optional,
                        NumberInput {
                            id: "policy-{limit.field}",
                            value: draft.limits[index].clone(),
                            suffix: limit.unit.to_string(),
                            placeholder: if limit.optional { "Unlimited".to_string() } else { String::new() },
                            invalid: error(limit.field).is_some(),
                            oninput: move |v| form.write().limits[index] = v,
                        }
                    }
                }
            }
            FormSection { title: "Switches", description: "Safety behaviour for the team's requests.",
                Switch { label: "Hosted fallback", checked: draft.allow_hosted, onchange: move |on| form.write().allow_hosted = on,
                    help: "Let a request for a local model fall back to a metered hosted model when the pool allows it." }
                Switch { label: "Credential guard", checked: draft.guard_credentials, onchange: move |on| form.write().guard_credentials = on,
                    help: "Reject requests whose input looks like it carries a password, token or private key." }
            }
        }
    }
}

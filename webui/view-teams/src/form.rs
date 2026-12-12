use super::draft::TeamDraft;
use bochi_ai_webui_client::{ApiError, FieldErrors};
use bochi_ai_webui_client_records::teams;
use bochi_ai_webui_kit_core::{Crumb, ErrorState, PageHeader, Skeleton, use_toaster};
use bochi_ai_webui_kit_form::{
    EntityPicker, Field, FormPage, FormSection, MoneyInput, MultiSelect, TextInput, lookup_error,
    use_form_draft,
};
use bochi_ai_webui_lookup_retry::LookupRetry;
use bochi_ai_webui_paths::Resource;
use dioxus::prelude::*;

/// `/teams/new` and `/teams/:id/edit`. Editing loads the team first so the form starts from it.
#[component]
pub(crate) fn TeamForm(id: Option<String>) -> Element {
    let lookup = id.clone();
    let mut existing = use_resource(move || {
        let id = lookup.clone();
        async move {
            match id {
                Some(id) => teams::get_one(&id).await.map(Some),
                None => Ok(None),
            }
        }
    });
    let read = existing.read();
    let mut crumbs = vec![Crumb::link("Teams", Resource::Teams.list())];
    if let (Some(Ok(Some(team))), Some(id)) = (&*read, &id) {
        crumbs.push(Crumb::link(
            super::columns::display_name(&team.data.team.name, id),
            Resource::Teams.detail(id),
        ));
    }
    crumbs.push(Crumb::here(if id.is_some() { "Edit" } else { "New" }));
    rsx! {
        PageHeader { title: if id.is_some() { "Edit team" } else { "Create team" }, crumbs }
        match &*read {
            None => rsx! { div { class: "form-page", Skeleton { width: "40%" } Skeleton {} } },
            Some(Err(error)) => rsx! { ErrorState { message: error.to_string(), onretry: move |_| existing.restart() } },
            Some(Ok(team)) => rsx! {
                TeamFields {
                    version: team.as_ref().map(|t| t.version),
                    draft: team.as_ref().map_or_else(TeamDraft::default, |t| TeamDraft::from_team(&t.id, &t.data.team)),
                }
            },
        }
    }
}

#[component]
fn TeamFields(version: Option<i64>, draft: TeamDraft) -> Element {
    let toaster = use_toaster();
    let creating = version.is_none();
    let tracked = use_form_draft(|| draft);
    let mut form = tracked.value;
    let mut errors = use_signal(FieldErrors::default);
    let mut banner = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let mut models = use_resource(super::lookups::models);
    let mut budgets = use_resource(super::lookups::budgets);
    let error = move |field: &str| errors.read().get(field).map(str::to_owned);
    let cancel = if creating {
        Resource::Teams.list()
    } else {
        Resource::Teams.detail(&form.peek().id)
    };
    let submit = move |_| async move {
        if *busy.peek() {
            return;
        }
        banner.set(None);
        let request = match form.read().check(creating) {
            Ok(request) => request,
            Err(found) => return errors.set(found),
        };
        errors.set(FieldErrors::default());
        busy.set(true);
        let id = request.id.clone();
        tracked.hold();
        let result = match version {
            Some(version) => teams::update(&id, version, request.edit()).await,
            None => teams::create(&request.create()).await,
        };
        busy.set(false);
        tracked.settle(
            result.is_ok(),
            matches!(result, Err(ApiError::Unauthorized)),
        );
        match result {
            Ok(saved) => {
                toaster.success(if creating {
                    "Team created"
                } else {
                    "Team saved"
                });
                navigator().replace(Resource::Teams.detail(&saved.id));
            }
            Err(ApiError::Fields(found)) => errors.set(found),
            Err(ApiError::Conflict) if creating => {
                let mut taken = FieldErrors::default();
                taken.insert("id", "A team already has this ID.");
                errors.set(taken);
            }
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
            submit: if creating { "Create team" } else { "Save changes" },
            busy: busy(),
            error: banner(),
            FormSection { title: "Basics", description: "People and keys join a team. The ID appears in URLs, logs and the API.",
                Field { label: "Name", id: "team-name", error: error("name"), help: "Shown across the console, for example Research.",
                    TextInput { id: "team-name", value: draft.name.clone(), invalid: error("name").is_some(), placeholder: "Research", oninput: move |v| form.write().name = v }
                }
                Field { label: "Team ID", id: "team-id", error: error("id"),
                    help: if creating { "Letters, digits and . _ - : @. It cannot change later." } else { "A team's ID cannot change." },
                    TextInput { id: "team-id", value: draft.id.clone(), mono: true, disabled: !creating, invalid: error("id").is_some(), placeholder: "research", maxlength: 128, oninput: move |v| form.write().id = v }
                }
            }
            FormSection { title: "Models", description: "Keys of this team can call only the models granted here.",
                Field { label: "Model grants", id: "team-models", error: error("models"), help: "All models includes models added later.",
                    MultiSelect { id: "team-models", selected: draft.models.clone(), invalid: error("models").is_some(), placeholder: "Add a model",
                        options: models.read().as_ref().and_then(|r| r.as_ref().ok()).cloned(),
                        error: lookup_error(models.read().as_ref(), "models"),
                        onchange: move |v| form.write().models = v,
                    }
                    LookupRetry { error: lookup_error(models.read().as_ref(), "models"), onretry: move |_| models.restart() }
                }
            }
            FormSection { title: "Limits", description: "The gateway refuses the team's requests once a limit is reached.",
                bochi_ai_webui_limits_help::LimitsHelp {}
                Field { label: "Monthly limit", id: "team-limit", required: false, error: error("max_budget_micros"), help: "Spend cap in USD for all of the team's keys, reset on the first of each month.",
                    MoneyInput { id: "team-limit", value: draft.limit.clone(), placeholder: "500.00", suffix: "per month", invalid: error("max_budget_micros").is_some(), oninput: move |v| form.write().limit = v }
                }
                Field { label: "Budget", id: "team-budget", required: false, error: error("budget_id"), help: "A reusable cap that also applies to the team. The lower of the two stops it first.",
                    EntityPicker { id: "team-budget", value: draft.budget.clone(), clearable: true, placeholder: "Search budgets",
                        options: budgets.read().as_ref().and_then(|r| r.as_ref().ok()).cloned(),
                        error: lookup_error(budgets.read().as_ref(), "budgets"),
                        onchange: move |v| form.write().budget = v,
                    }
                    LookupRetry { error: lookup_error(budgets.read().as_ref(), "budgets"), onretry: move |_| budgets.restart() }
                }
            }
        }
    }
}

use super::draft::{BudgetDraft, create};
use bochi_ai_webui_client::{ApiError, FieldErrors};
use bochi_ai_webui_client_records::budgets;
use bochi_ai_webui_kit_core::{Crumb, ErrorState, PageHeader, Skeleton, use_toaster};
use bochi_ai_webui_kit_form::{
    Choice, Field, FormPage, FormSection, MoneyInput, Segmented, TextInput, use_form_draft,
};
use bochi_ai_webui_paths::Resource;
use dioxus::prelude::*;

/// `/budgets/new` and `/budgets/:id/edit`.
#[component]
pub(crate) fn BudgetForm(id: Option<String>) -> Element {
    let lookup = id.clone();
    let mut existing = use_resource(move || {
        let id = lookup.clone();
        async move {
            match id {
                Some(id) => budgets::get_one(&id).await.map(Some),
                None => Ok(None),
            }
        }
    });
    let read = existing.read();
    let mut crumbs = vec![Crumb::link("Budgets", Resource::Budgets.list())];
    if let (Some(Ok(Some(budget))), Some(id)) = (&*read, &id) {
        let shown = budget
            .data
            .budget
            .name
            .clone()
            .unwrap_or_else(|| id.clone());
        crumbs.push(Crumb::link(shown, Resource::Budgets.detail(id)));
    }
    crumbs.push(Crumb::here(if id.is_some() { "Edit" } else { "New" }));
    rsx! {
        PageHeader { title: if id.is_some() { "Edit budget" } else { "Create budget" }, crumbs }
        match &*read {
            None => rsx! { div { class: "form-page", Skeleton { width: "40%" } Skeleton {} } },
            Some(Err(error)) => rsx! { ErrorState { message: error.to_string(), onretry: move |_| existing.restart() } },
            Some(Ok(budget)) => rsx! {
                BudgetFields {
                    version: budget.as_ref().map(|b| b.version),
                    draft: budget.as_ref().map_or_else(BudgetDraft::default, |b| BudgetDraft::from_budget(&b.id, &b.data.budget)),
                }
            },
        }
    }
}

#[component]
fn BudgetFields(version: Option<i64>, draft: BudgetDraft) -> Element {
    let toaster = use_toaster();
    let creating = version.is_none();
    let tracked = use_form_draft(|| draft);
    let mut form = tracked.value;
    let mut errors = use_signal(FieldErrors::default);
    let mut banner = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let error = move |field: &str| errors.read().get(field).map(str::to_owned);
    let cancel = if creating {
        Resource::Budgets.list()
    } else {
        Resource::Budgets.detail(&form.peek().id)
    };
    let submit = move |_| async move {
        if *busy.peek() {
            return;
        }
        banner.set(None);
        let (id, edit) = match form.read().check(creating) {
            Ok(checked) => checked,
            Err(found) => return errors.set(found),
        };
        errors.set(FieldErrors::default());
        busy.set(true);
        tracked.hold();
        let result = match version {
            Some(version) => budgets::update(&id, version, edit).await,
            None => budgets::create(&create(id, edit)).await,
        };
        busy.set(false);
        tracked.settle(
            result.is_ok(),
            matches!(result, Err(ApiError::Unauthorized)),
        );
        match result {
            Ok(saved) => {
                toaster.success(if creating {
                    "Budget created"
                } else {
                    "Budget saved"
                });
                navigator().replace(Resource::Budgets.detail(&saved.id));
            }
            Err(ApiError::Fields(found)) => errors.set(found),
            Err(ApiError::Conflict) if creating => {
                let mut taken = FieldErrors::default();
                taken.insert("id", "A budget already has this ID.");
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
            submit: if creating { "Create budget" } else { "Save changes" },
            busy: busy(),
            error: banner(),
            FormSection { title: "Basics", description: "Keys and teams pick a budget by this name.",
                Field { label: "Name", id: "budget-name", error: error("name"),
                    TextInput { id: "budget-name", value: draft.name.clone(), invalid: error("name").is_some(), placeholder: "Research monthly", oninput: move |v| form.write().name = v }
                }
                Field { label: "Budget ID", id: "budget-id", error: error("id"),
                    help: if creating { "Letters, digits and . _ - : @. It cannot change later." } else { "A budget's ID cannot change." },
                    TextInput { id: "budget-id", value: draft.id.clone(), mono: true, disabled: !creating, maxlength: 128, invalid: error("id").is_some(), placeholder: "research-monthly", oninput: move |v| form.write().id = v }
                }
            }
            FormSection { title: "Limits", description: "Each key or team that cites this budget is held to these amounts on its own.",
                bochi_ai_webui_limits_help::LimitsHelp {}
                Field { label: "Period", id: "budget-period", help: "Spend resets at 00:00 UTC on the first of each month.",
                    Segmented { label: "Period", value: "monthly", options: vec![Choice::new("monthly", "Monthly")], onchange: move |_| {} }
                }
                Field { label: "Cap", id: "budget-cap", required: false, error: error("max_budget_micros"), help: "The gateway refuses requests past this amount.",
                    MoneyInput { id: "budget-cap", value: draft.cap.clone(), placeholder: "100.00", suffix: "per month", invalid: error("max_budget_micros").is_some(), oninput: move |v| form.write().cap = v }
                }
                Field { label: "Alert at", id: "budget-alert", required: false, error: error("soft_budget_micros"), help: "Spend past this amount raises an alert; requests still pass.",
                    MoneyInput { id: "budget-alert", value: draft.alert.clone(), placeholder: "80.00", suffix: "per month", invalid: error("soft_budget_micros").is_some(), oninput: move |v| form.write().alert = v }
                }
            }
        }
    }
}

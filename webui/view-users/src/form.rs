use super::draft::{UserDraft, create};
use bochi_ai_webui_client::{ApiError, FieldErrors};
use bochi_ai_webui_client_records::users;
use bochi_ai_webui_kit_core::{Crumb, ErrorState, PageHeader, Skeleton, use_toaster};
use bochi_ai_webui_kit_form::{
    Choice, Field, FormPage, FormSection, Select, TextInput, use_form_draft,
};
use bochi_ai_webui_paths::Resource;
use dioxus::prelude::*;

/// `/users/new` and `/users/:id/edit`.
#[component]
pub(crate) fn UserForm(id: Option<String>) -> Element {
    let lookup = id.clone();
    let mut existing = use_resource(move || {
        let id = lookup.clone();
        async move {
            match id {
                Some(id) => users::get_one(&id).await.map(Some),
                None => Ok(None),
            }
        }
    });
    let read = existing.read();
    let mut crumbs = vec![Crumb::link("Users", Resource::Users.list())];
    if let (Some(Ok(Some(user))), Some(id)) = (&*read, &id) {
        let shown = user
            .data
            .name
            .clone()
            .or(user.data.email.clone())
            .unwrap_or_else(|| id.clone());
        crumbs.push(Crumb::link(shown, Resource::Users.detail(id)));
    }
    crumbs.push(Crumb::here(if id.is_some() { "Edit" } else { "New" }));
    rsx! {
        PageHeader { title: if id.is_some() { "Edit user" } else { "Create user" }, crumbs }
        match &*read {
            None => rsx! { div { class: "form-page", Skeleton { width: "40%" } Skeleton {} } },
            Some(Err(error)) => rsx! { ErrorState { message: error.to_string(), onretry: move |_| existing.restart() } },
            Some(Ok(user)) => rsx! {
                UserFields {
                    version: user.as_ref().map(|u| u.version),
                    draft: user.as_ref().map_or_else(UserDraft::default, |u| UserDraft::from_user(&u.id, &u.data)),
                }
            },
        }
    }
}

#[component]
fn UserFields(version: Option<i64>, draft: UserDraft) -> Element {
    let toaster = use_toaster();
    let creating = version.is_none();
    let tracked = use_form_draft(|| draft);
    let mut form = tracked.value;
    let mut errors = use_signal(FieldErrors::default);
    let mut banner = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let error = move |field: &str| errors.read().get(field).map(str::to_owned);
    let cancel = if creating {
        Resource::Users.list()
    } else {
        Resource::Users.detail(&form.peek().id)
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
            Some(version) => users::update(&id, version, edit).await,
            None => users::create(&create(id, edit)).await,
        };
        busy.set(false);
        tracked.settle(
            result.is_ok(),
            matches!(result, Err(ApiError::Unauthorized)),
        );
        match result {
            Ok(saved) => {
                toaster.success(if creating { "User added" } else { "User saved" });
                navigator().replace(Resource::Users.detail(&saved.id));
            }
            Err(ApiError::Fields(found)) => errors.set(found),
            Err(ApiError::Conflict) if creating => {
                let mut taken = FieldErrors::default();
                taken.insert("id", "A user already has this ID.");
                errors.set(taken);
            }
            Err(other) => banner.set(Some(other.to_string())),
        }
    };
    let draft = form.read().clone();
    let roles = vec![
        Choice::new("member", "Member"),
        Choice::new("team_admin", "Team admin"),
        Choice::new("gateway_admin", "Gateway admin"),
    ];
    rsx! {
        FormPage {
            guard: tracked.guard(),
            invalid: errors.read().summary(),
            onsubmit: submit,
            cancel,
            submit: if creating { "Create user" } else { "Save changes" },
            busy: busy(),
            error: banner(),
            FormSection { title: "Identity", description: "Sign-in fills the name and email from the identity provider.",
                Field { label: "User ID", id: "user-id", error: error("id"),
                    help: if creating { "The identity provider's subject for this person, so their sign-in matches this record." } else { "A user's ID cannot change." },
                    TextInput { id: "user-id", value: draft.id.clone(), mono: true, disabled: !creating, maxlength: 128, invalid: error("id").is_some(), placeholder: "301842995810074625", oninput: move |v| form.write().id = v }
                }
                Field { label: "Name", id: "user-name", required: false, error: error("name"),
                    TextInput { id: "user-name", value: draft.name.clone(), invalid: error("name").is_some(), placeholder: "Ada Lovelace", oninput: move |v| form.write().name = v }
                }
                Field { label: "Email", id: "user-email", required: false, error: error("email"),
                    TextInput { id: "user-email", value: draft.email.clone(), invalid: error("email").is_some(), placeholder: "ada@example.com", oninput: move |v| form.write().email = v }
                }
            }
            FormSection { title: "Access", description: "Team membership is set on the team's Members tab.",
                Field { label: "Role", id: "user-role", error: error("role"),
                    help: "Members use their team's keys. Team admins also manage those keys. Gateway admins manage everything.",
                    Select { id: "user-role", value: draft.role.clone(), options: roles, invalid: error("role").is_some(), onchange: move |v| form.write().role = v }
                }
            }
        }
    }
}

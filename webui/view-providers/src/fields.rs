use super::draft::ProviderDraft;
use super::labels::{AUTHS, auth_label, auth_name, is_subscription};
use bochi_ai_webui_client::{ApiError, FieldErrors};
use bochi_ai_webui_client_records::providers;
use bochi_ai_webui_kit_core::{Disclosure, Icon, IconName, Id, use_toaster};
use bochi_ai_webui_kit_form::{
    Choice, Field, FormPage, FormSection, Select, Switch, TextInput, use_form_draft,
};
use bochi_ai_webui_paths::Resource;
use bochi_ai_wire_meta::{RecordStoreData, RecordUpdateData};
use bochi_ai_wire_providers::ProviderCredentialUpdateData;
use dioxus::prelude::*;

/// The provider form for both create and edit. Sections follow the kind: subscription kinds
/// have fixed endpoints, so only their name, status and sign-in overrides are editable.
#[component]
pub(crate) fn ProviderFields(
    id: Option<String>,
    version: Option<i64>,
    draft: ProviderDraft,
    /// Set inside another form's drawer: called with the new ID instead of opening its page.
    #[props(default)]
    onsaved: Option<EventHandler<String>>,
    #[props(default)] oncancel: Option<EventHandler<()>>,
) -> Element {
    let toaster = use_toaster();
    let editing = id.is_some();
    let subscription = is_subscription(draft.kind);
    let tracked = use_form_draft(|| draft);
    let mut form = tracked.value;
    let mut errors = use_signal(FieldErrors::default);
    let mut banner = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let error = move |field: &str| errors.read().get(field).map(str::to_owned);
    let cancel = id.as_deref().map_or_else(
        || Resource::Providers.list(),
        |id| Resource::Providers.detail(id),
    );
    let submit = move |_| {
        let id = id.clone();
        async move {
            if *busy.peek() {
                return;
            }
            banner.set(None);
            let request = match form.read().check(editing) {
                Ok(request) => request,
                Err(found) => return errors.set(found),
            };
            errors.set(FieldErrors::default());
            busy.set(true);
            tracked.hold();
            let result = match (&id, version) {
                (Some(id), Some(version)) => {
                    providers::update(
                        id,
                        &RecordUpdateData {
                            version,
                            data: request.config,
                        },
                    )
                    .await
                }
                _ => {
                    providers::create(&RecordStoreData {
                        id: request.id.clone(),
                        data: request.config,
                    })
                    .await
                }
            };
            tracked.settle(
                result.is_ok(),
                matches!(result, Err(ApiError::Unauthorized)),
            );
            let saved = match result {
                Ok(saved) => saved,
                Err(ApiError::Fields(found)) => {
                    busy.set(false);
                    // A schema failure covers the endpoint and auth together, so it names no single field.
                    if found.get("__all__").is_some() {
                        banner.set(Some("Check the endpoint and authentication.".into()));
                    }
                    return errors.set(found);
                }
                Err(other) => {
                    busy.set(false);
                    return banner.set(Some(other.to_string()));
                }
            };
            let key_failed = if let Some(token) = request.api_key
                && let Err(failure) =
                    providers::update_credential(&saved.id, &ProviderCredentialUpdateData { token })
                        .await
            {
                toaster.error(format!(
                    "Provider saved, but the API key was not: {failure}"
                ));
                true
            } else {
                false
            };
            busy.set(false);
            if !key_failed {
                toaster.success(if editing {
                    "Provider saved"
                } else {
                    "Provider added"
                });
            }
            match onsaved {
                Some(done) => done.call(saved.id),
                None => {
                    navigator().replace(Resource::Providers.detail(&saved.id));
                }
            }
        }
    };
    let draft = form.read().clone();
    let auth_choices = AUTHS
        .iter()
        .map(|a| Choice::new(auth_name(*a), auth_label(*a)))
        .collect::<Vec<_>>();
    rsx! {
        FormPage {
            guard: tracked.guard(),
            invalid: errors.read().summary(),
            onsubmit: submit,
            cancel,
            oncancel,
            submit: if editing { "Save changes" } else { "Create provider" },
            busy: busy(),
            error: banner(),
            FormSection { title: "Basics", description: "How the provider appears in model targets, pools and logs.",
                if editing {
                    Field { label: "ID", id: "provider-id", help: "Models and pools refer to the provider by this ID, so it cannot change.",
                        Id { value: draft.id.clone(), head: 32 }
                    }
                } else {
                    Field { label: "ID", id: "provider-id", error: error("id"), help: "Lowercase and short, for example openai-api. Models target it as provider:ID.",
                        TextInput { id: "provider-id", value: draft.id.clone(), mono: true, maxlength: 128, invalid: error("id").is_some(), oninput: move |v| form.write().id = v }
                    }
                }
                Field { label: "Name", id: "provider-name", required: false, error: error("name"), help: "Shown in lists. Leave blank to use the ID.",
                    TextInput { id: "provider-name", value: draft.name.clone(), maxlength: 128, invalid: error("name").is_some(), oninput: move |v| form.write().name = v }
                }
            }
            if subscription {
                FormSection { title: "Connection", description: "Subscriptions use the vendor's fixed endpoint and their own sign-in.",
                    div { class: "note", Icon { name: IconName::Info }
                        span { "Accounts sign in from " Link { to: Resource::Subscriptions.list(), "Subscriptions" } ". Usage is covered by each plan, so nothing is metered." }
                    }
                }
            } else {
                FormSection { title: "Connection", description: "Where requests go and how the gateway authenticates.",
                    Field { label: "Base URL", id: "provider-url", required: draft.base_url_required, error: error("base_url"),
                        help: "The HTTPS endpoint that serves /models and chat completions, usually ending in /v1.",
                        TextInput { id: "provider-url", value: draft.base_url.clone(), mono: true, maxlength: 512, placeholder: draft.base_url_example().to_owned(), invalid: error("base_url").is_some(), oninput: move |v| form.write().base_url = v }
                    }
                    Field { label: "Authentication", id: "provider-auth", error: error("auth"), help: "How the key is sent. Most OpenAI-compatible servers take a bearer token.",
                        Select { id: "provider-auth", value: draft.auth.clone(), options: auth_choices, onchange: move |v| form.write().auth = v }
                    }
                    if !editing && draft.wants_key() {
                        Field { label: "API key", id: "provider-key", required: false, error: error("token"), help: "Stored encrypted and never shown again. You can also set it later.",
                            input { id: "provider-key", class: "control mono", r#type: "password", autocomplete: "new-password", value: "{draft.api_key}",
                                aria_invalid: "{error(\"token\").is_some()}", aria_describedby: "provider-key-help provider-key-error",
                                oninput: move |e| form.write().api_key = e.value(),
                            }
                        }
                    }
                    Switch { label: "Metered", checked: draft.metered, onchange: move |on| form.write().metered = on,
                        help: "Charge usage at each model's prices. Turn off for local servers you do not pay per token." }
                }
            }
            FormSection { title: "Status", description: "A disabled provider takes no requests; its models fail until it is enabled.",
                Switch { label: "Enabled", checked: draft.enabled, onchange: move |on| form.write().enabled = on,
                    help: "Turn off to pause traffic without deleting anything." }
            }
            if subscription && editing {
                FormSection { title: "Sign-in client", description: "Only for a client registered to you. Leave blank to use the vendor CLI's client.",
                    Disclosure { title: "Advanced", class: "advanced",
                        Field { label: "OAuth client ID", id: "provider-client", required: false, error: error("oauth_client_id"), help: "Changing it means every account must sign in again.",
                            TextInput { id: "provider-client", value: draft.oauth_client_id.clone(), mono: true, maxlength: 128, invalid: error("oauth_client_id").is_some(), oninput: move |v| form.write().oauth_client_id = v }
                        }
                        Field { label: "Redirect URL", id: "provider-redirect", required: false, error: error("redirect_uri"), help: "Must match the client's registration exactly.",
                            TextInput { id: "provider-redirect", value: draft.redirect_uri.clone(), mono: true, maxlength: 512, invalid: error("redirect_uri").is_some(), oninput: move |v| form.write().redirect_uri = v }
                        }
                    }
                }
            }
        }
    }
}

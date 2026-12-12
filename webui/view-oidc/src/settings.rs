use super::draft::{DISPLAY_NAME_MAX, OidcDraft};
use bochi_ai_webui_client::{ApiError, FieldErrors};
use bochi_ai_webui_client_records::lookups;
use bochi_ai_webui_client_session::{issuer, update_issuer};
use bochi_ai_webui_kit_core::{ErrorState, Icon, IconName, PageHeader, Skeleton, use_toaster};
use bochi_ai_webui_kit_form::{
    Choice, Field, FormPage, FormSection, Switch, TextInput, lookup_error, use_form_draft,
};
use dioxus::prelude::*;

/// `/oidc`: the identity provider console sign-in uses, and which groups get which role.
#[component]
pub fn Oidc() -> Element {
    let mut config = use_resource(issuer);
    rsx! {
        PageHeader {
            title: "OIDC sign-in",
            subtitle: "Who can sign in to the console, and with which role.",
            actions: rsx! {
                a { class: "button", href: "/signin", target: "_blank", rel: "noopener",
                    Icon { name: IconName::External } "Open sign-in"
                }
            },
        }
        match &*config.read() {
            None => rsx! { div { class: "form-page", Skeleton { width: "40%" } Skeleton {} Skeleton { width: "60%" } } },
            Some(Err(error)) => rsx! { ErrorState { message: error.to_string(), onretry: move |_| config.restart() } },
            Some(Ok(value)) => rsx! {
                div { class: "oidc-layout",
                    Configuration { stored: !value.issuer.is_empty(), draft: OidcDraft::from_config(value.clone()) }
                    super::preview::MappingPreview {}
                }
            },
        }
    }
}

#[component]
fn Configuration(stored: bool, draft: OidcDraft) -> Element {
    let toaster = use_toaster();
    let initial_identity = stored.then(|| {
        (
            draft.issuer.trim().to_owned(),
            draft.client_id.trim().to_owned(),
        )
    });
    let mut saved_identity = use_signal(|| initial_identity);
    let tracked = use_form_draft(|| draft);
    let mut form = tracked.value;
    let mut errors = use_signal(FieldErrors::default);
    let mut banner = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let mut teams = use_resource(|| async {
        lookups::teams().await.map(|teams| {
            teams
                .into_iter()
                .map(|t| Choice::new(t.id.clone(), t.data.name).hint(t.id))
                .collect::<Vec<_>>()
        })
    });
    let team_choices = teams.read().as_ref().and_then(|r| r.as_ref().ok()).cloned();
    let teams_failed = lookup_error(teams.read().as_ref(), "teams");
    let error = move |field: &str| errors.read().get(field).map(str::to_owned);
    let submit = move |_| async move {
        if *busy.peek() {
            return;
        }
        banner.set(None);
        let identity = saved_identity.peek().clone();
        let update = match form
            .read()
            .check(identity.as_ref().map(|(i, c)| (i.as_str(), c.as_str())))
        {
            Ok(update) => update,
            Err(found) => return errors.set(found),
        };
        errors.set(FieldErrors::default());
        busy.set(true);
        tracked.hold();
        let result = update_issuer(&update).await;
        busy.set(false);
        if result.is_ok() {
            // Clear the one-way secret before settling so the clean baseline matches the form.
            form.write().secret.clear();
            saved_identity.set(Some((
                update.config.issuer.clone(),
                update.config.client_id.clone(),
            )));
        }
        tracked.settle(
            result.is_ok(),
            matches!(result, Err(ApiError::Unauthorized)),
        );
        match result {
            Ok(_) => toaster.success("OIDC sign-in saved"),
            Err(ApiError::Fields(found)) => errors.set(found),
            Err(other) => banner.set(Some(other.to_string())),
        }
    };
    let draft = form.read().clone();
    let identity = saved_identity.read().clone();
    let secret_required =
        draft.is_secret_required(identity.as_ref().map(|(i, c)| (i.as_str(), c.as_str())));
    let secret_hint = match identity {
        None => "Paste the client secret",
        Some(_) if secret_required => "Re-enter the client secret for this issuer and client ID",
        Some(_) => "Stored. Leave blank to keep it",
    };
    rsx! {
        FormPage { guard: tracked.guard(), invalid: errors.read().summary(), onsubmit: submit, cancel: "/", submit: "Save changes", busy: busy(), error: banner(),
            FormSection { title: "Provider", description: "The OIDC client registered for this gateway at your identity provider.",
                Switch { label: "Enable OIDC sign-in", checked: draft.enabled, onchange: move |on| form.write().enabled = on,
                    help: "Off leaves only the recovery token." }
                Field { label: "Display name", id: "oidc-name", required: false, error: error("display_name"), help: "Shown on the sign-in button, such as Zitadel.",
                    TextInput { id: "oidc-name", value: draft.display_name.clone(), maxlength: DISPLAY_NAME_MAX, placeholder: "Zitadel", invalid: error("display_name").is_some(), oninput: move |v| form.write().display_name = v }
                }
                Field { label: "Issuer URL", id: "oidc-issuer", error: error("issuer"), help: "The address that serves /.well-known/openid-configuration.",
                    TextInput { id: "oidc-issuer", value: draft.issuer.clone(), mono: true, placeholder: "https://login.example.com", invalid: error("issuer").is_some(), oninput: move |v| form.write().issuer = v }
                }
                Field { label: "Client ID", id: "oidc-client", error: error("client_id"),
                    TextInput { id: "oidc-client", value: draft.client_id.clone(), mono: true, invalid: error("client_id").is_some(), oninput: move |v| form.write().client_id = v }
                }
                Field { label: "Client secret", id: "oidc-secret", required: secret_required, error: error("client_secret"),
                    input { id: "oidc-secret", class: "control", r#type: "password", autocomplete: "new-password", maxlength: 16384,
                        placeholder: secret_hint, value: "{draft.secret}", aria_invalid: "{error(\"client_secret\").is_some()}",
                        oninput: move |e| form.write().secret = e.value(),
                    }
                }
                Field { label: "Scopes", id: "oidc-scopes", error: error("scopes"), help: "Space separated. openid is required; add the scope that returns groups.",
                    TextInput { id: "oidc-scopes", value: draft.scopes.clone(), mono: true, invalid: error("scopes").is_some(), oninput: move |v| form.write().scopes = v }
                }
                Field { label: "Private CA certificate", id: "oidc-ca", required: false, error: error("ca_pem"), help: "PEM, only when the issuer uses a private certificate authority.",
                    textarea { id: "oidc-ca", class: "control mono", rows: 4, value: "{draft.ca_pem}", placeholder: "-----BEGIN CERTIFICATE-----", oninput: move |e| form.write().ca_pem = e.value() }
                }
            }
            FormSection { title: "Groups", description: "Where the gateway reads a user's groups from the sign-in token.",
                Field { label: "Groups claim", id: "oidc-claim", error: error("groups_claim"), help: "A claim holding a list of group names, usually groups.",
                    TextInput { id: "oidc-claim", value: draft.groups_claim.clone(), mono: true, invalid: error("groups_claim").is_some(), oninput: move |v| form.write().groups_claim = v }
                }
                Field { label: "Trusted Zitadel organization", id: "oidc-org", required: false, help: "Set this to read Zitadel project roles granted by this organization instead of a plain list.",
                    TextInput { id: "oidc-org", value: draft.organization.clone(), mono: true, oninput: move |v| form.write().organization = v }
                }
            }
            FormSection { title: "Role mappings", description: "When several rules match a user's groups, the highest role wins.",
                super::mappings::Mappings { form, errors, teams: team_choices, failed: teams_failed.clone() }
                bochi_ai_webui_lookup_retry::LookupRetry { error: teams_failed, shown: true, onretry: move |_| teams.restart() }
            }
        }
    }
}

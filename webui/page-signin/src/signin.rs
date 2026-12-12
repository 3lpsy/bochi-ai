use bochi_ai_webui_kit_core::{ErrorState, PageTitle};
use bochi_ai_wire_session::AuthStatusData;
use dioxus::prelude::*;

#[component]
pub(crate) fn Brand() -> Element {
    rsx! {
        div { class: "auth-brand",
            img { src: "/brand.svg", alt: "", width: 36, height: 36 }
            span { "bochi ai" }
        }
    }
}

/// "Sign in with Zitadel" when the provider has a name, else a generic label.
pub(crate) fn button_label(status: &AuthStatusData) -> String {
    match &status.provider_name {
        Some(name) => format!("Sign in with {name}"),
        None => "Sign in with single sign-on".into(),
    }
}

/// `/signin`, where a signed-out visitor lands: one branded card, plus setup steps on a fresh install.
/// A valid `next` query is where both sign-in paths return.
#[component]
pub fn SignIn() -> Element {
    let mut status = use_resource(bochi_ai_webui_client_session::auth_status);
    let session = use_resource(bochi_ai_webui_client_session::current);
    let next = use_hook(super::next::requested);
    let back = next.clone();
    use_effect(move || {
        if matches!(&*session.read(), Some(Ok(_))) {
            navigator().replace(back.clone().unwrap_or_else(|| "/".into()));
        }
    });
    let login = bochi_ai_webui_paths::login(next.as_deref());
    let recovery = bochi_ai_webui_paths::recovery(next.as_deref());
    let body = match &*status.read() {
        None => rsx! { div { class: "auth-loading", aria_busy: "true" } },
        Some(Err(e)) => rsx! {
            ErrorState { message: format!("The gateway did not answer: {e}"), onretry: move |_| status.restart() }
        },
        Some(Ok(state)) if state.bootstrap_required => rsx! {
            super::setup::SetupChecklist { status: state.clone(), next: next.clone() }
            if state.oidc_enabled {
                a { class: "button auth-alt", href: login.clone(), {button_label(state)} }
                p { class: "auth-quiet-note", "Members and team admins can sign in now. Gateway admin needs a mapped group." }
            }
        },
        Some(Ok(state)) => rsx! {
            if state.oidc_enabled {
                a { class: "button primary auth-primary", href: login.clone(), {button_label(state)} }
            } else {
                p { class: "auth-note", "OIDC sign-in is not available. Use recovery sign-in to reach the settings." }
            }
            Link { class: "auth-quiet", to: recovery.clone(), "Recovery sign-in" }
        },
    };
    rsx! {
        PageTitle { text: "Sign in" }
        main { class: "auth",
            div { class: "auth-card",
                Brand {}
                h1 { "Sign in" }
                p { class: "muted", "Manage the gateway's models, keys and spend." }
                {body}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::button_label;
    use bochi_ai_wire_session::AuthStatusData;

    #[test]
    fn the_button_names_the_provider_when_known() {
        let mut status = AuthStatusData {
            oidc_enabled: true,
            bootstrap_required: false,
            provider_name: Some("Zitadel".into()),
        };
        assert_eq!(button_label(&status), "Sign in with Zitadel");
        status.provider_name = None;
        assert_eq!(button_label(&status), "Sign in with single sign-on");
    }
}

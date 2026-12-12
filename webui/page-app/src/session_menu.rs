use bochi_ai_webui_format::label;
use bochi_ai_webui_kit_core::{Icon, IconName, clear_drafts, use_toaster};
use bochi_ai_wire_session::ConsoleSessionData;
use dioxus::prelude::*;

/// Ends the session and leaves for the sign-in page, which a signed-out console redirects to anyway.
pub(crate) async fn sign_out() -> Result<(), String> {
    bochi_ai_webui_client_session::logout()
        .await
        .map_err(|e| e.to_string())?;
    if let Some(session) =
        try_consume_context::<bochi_ai_webui_provider_playground::PlaygroundSession>()
    {
        session.sign_out.call(());
    } else {
        bochi_ai_webui_provider_playground::forget_saved_session();
    }
    clear_drafts();
    bochi_ai_webui_rum::clear();
    if let Some(window) = web_sys::window() {
        let _ = window.location().replace("/signin");
    }
    Ok(())
}

pub(crate) fn initial(user: &str) -> String {
    user.chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".into())
}

/// The rail footer: who is signed in, and a popover with their role and Sign out.
#[component]
pub(crate) fn SessionMenu(user: ConsoleSessionData) -> Element {
    let mut open = use_signal(|| false);
    let toaster = use_toaster();
    let role = label(&user.role.to_string());
    rsx! {
        div {
            class: "session",
            onkeydown: move |event| {
                if open() && event.key() == Key::Escape {
                    event.prevent_default();
                    event.stop_propagation();
                    open.set(false);
                }
            },
            if open() {
                div { class: "menu-scrim", onclick: move |_| open.set(false) }
                div {
                    id: "session-menu",
                    class: "session-pop",
                    role: "dialog",
                    aria_label: "Session",
                    div { class: "session-who",
                        span { class: "avatar", aria_hidden: true, {initial(&user.user_id)} }
                        div { class: "cell-stack",
                            strong { title: "{user.user_id}", "{user.user_id}" }
                            span { class: "muted", "{role}" }
                        }
                    }
                    if let Some(team) = &user.team_id {
                        p { class: "session-team", "Team " code { "{team}" } }
                    }
                    button {
                        class: "menu-item",
                        r#type: "button",
                        autofocus: true,
                        onclick: move |_| async move {
                            if let Err(message) = sign_out().await {
                                toaster.error(message);
                            }
                        },
                        Icon { name: IconName::External }
                        "Sign out"
                    }
                }
            }
            button {
                class: "rail-footer",
                r#type: "button",
                title: "Session",
                aria_haspopup: "dialog",
                aria_expanded: "{open}",
                aria_controls: "session-menu",
                onclick: move |_| open.toggle(),
                span { class: "avatar", aria_hidden: true, {initial(&user.user_id)} }
                span { class: "session-name",
                    strong { "{user.user_id}" }
                    small { "{role}" }
                }
                Icon { name: IconName::ChevronDown }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::initial;

    #[test]
    fn initials_skip_punctuation() {
        assert_eq!(initial("jim"), "J");
        assert_eq!(initial("_ops"), "O");
        assert_eq!(initial(""), "?");
    }
}

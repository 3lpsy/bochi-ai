use super::nav::{CLOSE, COLLAPSE, NavIcon, SiteNav};
use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_kit_core::{DraftOwnerProvider, ErrorState, ToastRegion};
use bochi_ai_webui_provider_playground::{
    PersistenceGate, PlaygroundProvider, forget_saved_session,
};
use bochi_ai_wire_session::{ConsoleRole, ConsoleSessionData};
use dioxus::prelude::*;

/// The signed-in frame: sidebar, session menu and toasts around every page.
/// A signed-out visitor goes straight to `/signin`; members get their own access page.
#[component]
pub fn Console(path: String, children: Element) -> Element {
    let mut session = use_resource(use_reactive((&path,), |_| {
        bochi_ai_webui_client_session::current()
    }));
    let mut known_user = use_signal(|| None::<ConsoleSessionData>);
    let mut rum_started_for = use_signal(|| None::<String>);
    let playground_gate = use_hook(PersistenceGate::new);
    let effect_gate = playground_gate.clone();
    use_effect(move || {
        let state = session.read();
        match &*state {
            Some(Ok(user)) => {
                if known_user.peek().as_ref() != Some(user) {
                    known_user.set(Some(user.clone()));
                    effect_gate.enable();
                }
                if user.role == ConsoleRole::GatewayAdmin {
                    if rum_started_for.peek().as_deref() != Some(user.user_id.as_str()) {
                        rum_started_for.set(Some(user.user_id.clone()));
                        spawn(async move {
                            if let Ok(result) = bochi_ai_webui_client_session::rum_config().await
                                && let (Some(user), Some(config)) = (result.user, result.rum)
                                && let Ok(options) = serde_json::to_value(config)
                            {
                                bochi_ai_webui_rum::start(&user, &options);
                            }
                        });
                    }
                } else {
                    if rum_started_for.peek().is_some() {
                        rum_started_for.set(None);
                    }
                    bochi_ai_webui_rum::clear();
                }
            }
            Some(Err(ApiError::Unauthorized)) => {
                effect_gate.disable();
                known_user.set(None);
                rum_started_for.set(None);
                bochi_ai_webui_rum::clear();
                forget_saved_session();
                navigator().replace(bochi_ai_webui_paths::sign_in(here().as_deref()));
            }
            Some(Err(_)) | None => {}
        }
    });
    let mut compact = use_signal(|| false);
    let mut menu = use_signal(|| false);
    let data = session.read().clone();
    let cached = known_user();
    let user = if matches!(data, Some(Err(ApiError::Unauthorized))) {
        playground_gate.disable();
        forget_saved_session();
        return rsx! {
            main { class: "auth-wait", role: "status", aria_busy: "true",
                img { src: "/brand.svg", width: 32, height: 32, alt: "" }
                span { class: "visually-hidden", "Checking your session" }
            }
        };
    } else if let Some(user) = data
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned()
        .or(cached)
    {
        user
    } else if let Some(Err(e)) = data {
        return rsx! {
            main { class: "auth-wait",
                ToastRegion {
                    ErrorState { message: format!("The gateway is unavailable: {e}"), onretry: move |_| session.restart() }
                }
            }
        };
    } else {
        return rsx! {
            main { class: "auth-wait", role: "status", aria_busy: "true",
                img { src: "/brand.svg", width: 32, height: 32, alt: "" }
                span { class: "visually-hidden", "Checking your session" }
            }
        };
    };
    if user.role != ConsoleRole::GatewayAdmin {
        return rsx! {
            ToastRegion { super::member::MyAccess { user } }
        };
    }
    let toggle_label = if menu() {
        "Close navigation"
    } else if compact() {
        "Expand sidebar"
    } else {
        "Collapse sidebar"
    };
    let sidebar = rsx! {
        div { class: "rail-content",
            header { class: "rail-brand",
                Link {
                    to: "/",
                    class: "site-brand",
                    onclick: move |_| super::navigation::close(),
                    img { src: "/brand.svg", class: "site-logo", alt: "" }
                    span { "bochi ai" }
                }
                button {
                    class: "rail-icon",
                    r#type: "button",
                    title: toggle_label,
                    aria_label: toggle_label,
                    autofocus: menu(),
                    onclick: move |_| if menu() { super::navigation::close() } else { compact.toggle() },
                    NavIcon { d: if menu() { CLOSE } else { COLLAPSE } }
                }
            }
            SiteNav { onnavigate: move |_| super::navigation::close() }
            super::session_menu::SessionMenu { user: user.clone() }
        }
    };
    rsx! {
        ToastRegion {
            DraftOwnerProvider { key: "{user.user_id}", owner: user.user_id.clone(),
                PlaygroundProvider { key: "{user.user_id}", owner: user.user_id.clone(), gate: playground_gate,
                    div { class: if compact() { "console compact" } else { "console" },
                        a { class: "skip-content", href: "#content", "Skip to content" }
                        header { class: "mobile-title",
                            img { src: "/brand.svg", alt: "", width: 24 }
                            strong { "bochi ai" }
                            button {
                                id: "nav-trigger",
                                r#type: "button",
                                onclick: move |_| menu.set(true),
                                aria_controls: "nav-dialog",
                                aria_haspopup: "dialog",
                                aria_expanded: "{menu}",
                                "Menu"
                            }
                        }
                        if menu() {
                            super::navigation::MobileNavigation { dismiss: move |_| menu.set(false), {sidebar} }
                        } else {
                            aside { class: "rail", aria_label: "Gateway sidebar", {sidebar} }
                        }
                        main { id: "content", {children} }
                    }
                }
            }
        }
    }
}

/// The page being shown, path and query, so sign-in can return to it.
fn here() -> Option<String> {
    let location = web_sys::window()?.location();
    Some(format!(
        "{}{}",
        location.pathname().ok()?,
        location.search().ok()?
    ))
}

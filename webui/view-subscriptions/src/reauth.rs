use super::countdown::{clock, paste_error, use_clock};
use super::{
    account::Account,
    paste::{PASTE_HELP, PASTE_LABEL, parse_pasted, paste_placeholder},
    signed_in::SignedIn,
    signin::SignInLink,
};
use bochi_ai_webui_client_records::connect;
use bochi_ai_webui_kit_core::{ErrorState, Icon, IconName, Skeleton, use_toaster};
use bochi_ai_webui_kit_form::Field;
use bochi_ai_webui_kit_overlay::Modal;
use bochi_ai_wire_subscriptions::{SubscriptionConnectStartData, SubscriptionConnectedData};
use dioxus::prelude::*;

/// Signs an existing account in again through the connect flow, keeping its name. A plan the
/// provider now reports replaces the stored one and moves the account's pools, which the modal
/// then shows. The gateway refuses a sign-in that comes back with another email.
#[component]
pub(crate) fn ReAuth(
    account: Account,
    onclose: EventHandler<()>,
    ondone: EventHandler<()>,
) -> Element {
    let toaster = use_toaster();
    let id = account.id.clone();
    let mut started = use_resource(move || {
        let body = SubscriptionConnectStartData {
            account: Some(id.clone()),
            ..Default::default()
        };
        async move { connect::start(&body).await }
    });
    let hint = use_resource({
        let kind = account.kind;
        move || async move { super::account::catalog_entry(kind).await }
    });
    let paste_hint = hint
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok().cloned().flatten())
        .and_then(|entry| entry.sign_in.map(|s| s.paste_hint));
    let mut pasted = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let mut changed = use_signal(|| None::<SubscriptionConnectedData>);
    let clock_now = use_clock();
    let session = started
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned();
    let left = session.as_ref().map_or(0, |s| s.expires_at - clock_now());
    let expired = session.is_some() && left <= 0 && !busy();
    let mut renew = move || {
        pasted.set(String::new());
        error.set(None);
        started.restart();
    };
    let submit = {
        let session = session.clone();
        move |_| {
            let Some(session) = session.clone() else {
                return;
            };
            spawn(async move {
                let text = pasted.read().trim().to_owned();
                if let Err(message) = parse_pasted(&text) {
                    return error.set(Some(message.into()));
                }
                if parse_pasted(&text).is_ok_and(|p| p.state.is_some_and(|s| s != session.state)) {
                    return error.set(Some(
                        "That belongs to another sign-in. Use the newest link.".into(),
                    ));
                }
                error.set(None);
                busy.set(true);
                let result = connect::callback(&session.state, &text).await;
                busy.set(false);
                match result {
                    Ok(done) => {
                        toaster.success("Subscription signed in again");
                        ondone.call(());
                        if done.previous_plan.is_some() {
                            changed.set(Some(done));
                        } else {
                            onclose.call(());
                        }
                    }
                    Err(failure) => error.set(Some(paste_error(&failure))),
                }
            });
        }
    };
    let who = account
        .email
        .clone()
        .unwrap_or_else(|| account.name.clone());
    rsx! {
        Modal {
            title: "Sign in to {account.name} again",
            wide: true,
            onclose: move |_| onclose.call(()),
            actions: rsx! {
                if changed().is_some() {
                    button { r#type: "button", class: "button primary", onclick: move |_| onclose.call(()), "Done" }
                } else {
                    button { r#type: "button", class: "button", onclick: move |_| onclose.call(()), "Cancel" }
                    button { r#type: "button", class: "button primary", disabled: busy() || session.is_none() || expired, onclick: submit, "Finish sign-in" }
                }
            },
            if let Some(done) = changed() {
                SignedIn { done }
            } else {
                match &*started.read() {
                    None => rsx! { Skeleton { width: "60%" } },
                    Some(Err(failure)) => rsx! { ErrorState { message: failure.to_string(), onretry: move |_| started.restart() } },
                    Some(Ok(_)) if expired => rsx! {
                        div { class: "note warn", role: "alert", Icon { name: IconName::Alert }
                            span { "This sign-in link expired." }
                            button { r#type: "button", class: "button primary", onclick: move |_| renew(), "Get a new link" }
                        }
                    },
                    Some(Ok(session)) => rsx! {
                        p { "Sign in as " strong { "{who}" } ". A different account is refused. If the provider reports another plan, the account moves to that plan's pool." }
                        SignInLink { url: session.authorization_url.clone() }
                        p { class: "polling muted", role: "timer",
                            "Link valid for {clock(left)}. "
                            button { r#type: "button", class: "button link", onclick: move |_| renew(), "Get a new link" }
                        }
                        Field { label: PASTE_LABEL, id: "reauth-paste", error: error(),
                            help: paste_hint.clone().unwrap_or_else(|| PASTE_HELP.into()),
                            textarea { id: "reauth-paste", class: "control paste", rows: "3", spellcheck: "false", autocomplete: "off",
                                placeholder: paste_placeholder(&session.redirect_uri), value: "{pasted}",
                                aria_invalid: "{error().is_some()}", aria_describedby: "reauth-paste-help reauth-paste-error",
                                oninput: move |e| pasted.set(e.value()),
                            }
                        }
                    },
                }
            }
        }
    }
}

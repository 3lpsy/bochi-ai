use crate::countdown::{clock, paste_error, use_clock};
use crate::paste::{PASTE_HELP, PASTE_LABEL, parse_pasted, paste_placeholder};
use crate::signin::SignInLink;
use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::connect;
use bochi_ai_webui_kit_core::{Icon, IconName, copy_text, use_toaster};
use bochi_ai_webui_kit_form::Field;
use bochi_ai_wire_providers::ProviderCatalogEntryData;
use bochi_ai_wire_subscriptions::{
    SubscriptionConnectData, SubscriptionConnectStatusData as Status, SubscriptionConnectedData,
};
use dioxus::prelude::*;

const POLL_MS: u32 = 3_000;
// Consecutive failed polls before the page says the gateway is unreachable.
const NETWORK_STRIKES: u32 = 3;

/// Steps 2 and 3: open the provider's sign-in, then paste back the callback address it ends on.
/// One step is active at a time. Polling notices a paste finished in another tab and stops
/// when this unmounts; nothing finishes without the paste.
#[component]
pub(super) fn Waiting(
    entry: ProviderCatalogEntryData,
    session: SubscriptionConnectData,
    opened: bool,
    onopen: EventHandler<()>,
    onconnected: EventHandler<SubscriptionConnectedData>,
    onrestart: EventHandler<()>,
) -> Element {
    let toaster = use_toaster();
    let mut outcome = use_signal(|| None::<Status>);
    let mut pasted = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let mut strikes = use_signal(|| 0_u32);
    let clock_now = use_clock();
    let state = session.state.clone();
    use_future(move || {
        let state = state.clone();
        async move {
            loop {
                gloo_timers::future::TimeoutFuture::new(POLL_MS).await;
                match connect::status(&state).await {
                    Ok(Status::Pending { .. }) => strikes.set(0),
                    Ok(Status::Connected(done)) => return onconnected.call(done),
                    Ok(finished) => return outcome.set(Some(finished)),
                    // Finished sign-ins are pruned, so an unknown one has expired.
                    Err(ApiError::Rejected(404, _)) => return outcome.set(Some(Status::Expired)),
                    Err(_) => strikes += 1,
                }
            }
        }
    });
    let left = session.expires_at - clock_now();
    // Expiry is derived each tick; a paste in flight still gets its answer.
    let expired = left <= 0 && !busy();
    if let Some(finished) = outcome().or_else(|| expired.then_some(Status::Expired)) {
        let message = match finished {
            Status::Failed { message } => format!("Sign-in failed: {message}"),
            _ => "This sign-in expired. Start again for a fresh link.".into(),
        };
        return rsx! {
            div { class: "note warn", role: "alert", Icon { name: IconName::Alert } span { "{message}" }
                button { r#type: "button", class: "button primary", onclick: move |_| onrestart.call(()), "Start again" }
            }
        };
    }
    let expected = session.state.clone();
    let submit = move |_| {
        let expected = expected.clone();
        spawn(async move {
            let text = pasted.read().trim().to_owned();
            let parsed = match parse_pasted(&text) {
                Ok(parsed) => parsed,
                Err(message) => return error.set(Some(message.into())),
            };
            if parsed.state.as_deref().is_some_and(|s| s != expected) {
                return error.set(Some(
                    "That belongs to another sign-in. Use the newest link.".into(),
                ));
            }
            error.set(None);
            busy.set(true);
            let result = connect::callback(&expected, &text).await;
            busy.set(false);
            match result {
                Ok(done) => onconnected.call(done),
                Err(failure) => error.set(Some(paste_error(&failure))),
            }
        });
    };
    let hint = entry
        .sign_in
        .as_ref()
        .map_or_else(|| PASTE_HELP.to_owned(), |s| s.paste_hint.clone());
    let placeholder = paste_placeholder(&session.redirect_uri);
    let link = session.authorization_url.clone();
    rsx! {
        if opened {
            div { class: "wizard-step done",
                Icon { name: IconName::Check }
                span { "Sign-in page opened for {entry.name}." }
                if link.starts_with("https://") {
                    a { class: "button small", href: "{link}", target: "_blank", rel: "noopener noreferrer", "Open again" }
                    button { r#type: "button", class: "button small", onclick: { let link = link.clone(); move |_| {
                        let link = link.clone();
                        spawn(async move { if copy_text(&link).await { toaster.success("Sign-in link copied"); } });
                    } }, Icon { name: IconName::Copy } "Copy link" }
                }
            }
            section { class: "wizard-step",
                h2 { span { class: "step-number", "3" } "Paste the callback URL" }
                p { "{hint}" }
                Field { label: PASTE_LABEL, id: "connect-paste", error: error(),
                    textarea { id: "connect-paste", class: "control paste", rows: "3", spellcheck: "false", autocomplete: "off",
                        placeholder: "{placeholder}", value: "{pasted}",
                        aria_invalid: "{error().is_some()}", aria_describedby: "connect-paste-error",
                        oninput: move |e| pasted.set(e.value()),
                    }
                }
                if strikes() >= NETWORK_STRIKES {
                    div { class: "note warn", role: "status", Icon { name: IconName::Alert } span { "Can't reach the gateway. Still trying." } }
                }
                div { class: "wizard-actions",
                    span { class: "polling muted", role: "timer", "Paste the callback URL to finish. Link valid for {clock(left)}." }
                    button { r#type: "button", class: "button", onclick: move |_| onrestart.call(()), "Back" }
                    button { r#type: "button", class: "button primary", disabled: busy(), onclick: submit,
                        if busy() { "Checking…" } else { "Finish sign-in" }
                    }
                }
            }
        } else {
            section { class: "wizard-step",
                h2 { span { class: "step-number", "2" } "Sign in to {entry.name}" }
                p { "Open the sign-in page and approve access with the account whose plan you want to use. You can also copy the link to a browser where you are already signed in." }
                SignInLink { url: link, onopen: move |_| onopen.call(()) }
                div { class: "wizard-actions",
                    span { class: "polling muted", "Link valid for {clock(left)}." }
                    button { r#type: "button", class: "button", onclick: move |_| onrestart.call(()), "Back" }
                }
            }
        }
    }
}

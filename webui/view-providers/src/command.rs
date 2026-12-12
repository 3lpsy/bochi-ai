use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::providers;
use bochi_ai_webui_kit_core::{Toaster, use_toaster};
use bochi_ai_webui_kit_form::Field;
use bochi_ai_webui_kit_overlay::{ConfirmModal, Modal};
use bochi_ai_wire_providers::{ProviderCredentialUpdateData, is_provider_token};
use dioxus::prelude::*;

/// An action on one provider that needs a dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    SetKey,
    Delete,
}

/// The provider a command acts on, at the revision the operator saw.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Target {
    pub id: String,
    pub name: String,
    pub version: i64,
}

/// Probes the provider with its stored credential and reports the result as a toast.
pub(crate) async fn test_connection(id: String, name: String, toaster: Toaster) {
    match providers::test_connection(&id).await {
        Ok(_) => toaster.success(format!("{name} answered")),
        Err(error) => toaster.error(format!("{name}: {error}")),
    }
}

/// Opens the dialog for `command`. `ondone` fires after a change lands, `onclose` always.
#[component]
pub(crate) fn ProviderCommand(
    target: Target,
    command: Command,
    onclose: EventHandler<()>,
    ondone: EventHandler<()>,
) -> Element {
    match command {
        Command::SetKey => rsx! { SetKey { target, onclose, ondone } },
        Command::Delete => rsx! { Delete { target, onclose, ondone } },
    }
}

#[component]
fn SetKey(target: Target, onclose: EventHandler<()>, ondone: EventHandler<()>) -> Element {
    let toaster = use_toaster();
    let mut key = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let id = target.id.clone();
    let save = move |_| {
        let id = id.clone();
        async move {
            let token = key.peek().trim().to_owned();
            if !is_provider_token(&token) {
                return error.set(Some("Paste the key as one line with no spaces.".into()));
            }
            busy.set(true);
            let result =
                providers::update_credential(&id, &ProviderCredentialUpdateData { token }).await;
            busy.set(false);
            match result {
                Ok(_) => {
                    toaster.success("API key saved");
                    ondone.call(());
                    onclose.call(());
                }
                Err(failure) => error.set(Some(failure.to_string())),
            }
        }
    };
    rsx! {
        Modal {
            title: "Set API key for {target.name}",
            onclose: move |_| onclose.call(()),
            actions: rsx! {
                button { r#type: "button", class: "button", onclick: move |_| onclose.call(()), "Cancel" }
                button { r#type: "button", class: "button primary", disabled: busy(), onclick: save, "Save key" }
            },
            p { "The new key replaces the stored one now. It is encrypted at rest and never shown again." }
            Field { label: "API key", id: "provider-key", error: error(), help: "Paste the key exactly as the provider issued it.",
                input { id: "provider-key", class: "control mono", r#type: "password", autocomplete: "new-password",
                    value: "{key}", aria_invalid: "{error().is_some()}", aria_describedby: "provider-key-help provider-key-error",
                    oninput: move |e| key.set(e.value()),
                }
            }
        }
    }
}

#[component]
fn Delete(target: Target, onclose: EventHandler<()>, ondone: EventHandler<()>) -> Element {
    let toaster = use_toaster();
    let mut busy = use_signal(|| false);
    // A refused delete names what still uses the record; the modal stays open to say so.
    let mut blocked = use_signal(|| None::<String>);
    let (id, version) = (target.id.clone(), target.version);
    let run = move |_| {
        let id = id.clone();
        async move {
            busy.set(true);
            let result = providers::remove(&id, version).await;
            busy.set(false);
            match result {
                Ok(()) => {
                    toaster.success("Provider deleted");
                    ondone.call(());
                }
                Err(ApiError::InUse(message)) => return blocked.set(Some(message)),
                Err(error) => toaster.error(error.to_string()),
            }
            onclose.call(());
        }
    };
    rsx! {
        ConfirmModal {
            title: "Delete {target.name}?",
            body: blocked().unwrap_or_else(|| "The provider and its stored key go away. A provider that models, pools or accounts still use cannot be deleted.".to_owned()),
            confirm: "Delete provider",
            danger: true,
            busy: busy() || blocked().is_some(),
            typed: Some(target.id.clone()),
            onconfirm: run,
            oncancel: move |_| onclose.call(()),
        }
    }
}

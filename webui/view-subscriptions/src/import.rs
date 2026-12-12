use super::{account::Account, signed_in::SignedIn};
use bochi_ai_webui_client_records::connect;
use bochi_ai_webui_kit_core::use_toaster;
use bochi_ai_webui_kit_form::{Field, FileDrop};
use bochi_ai_webui_kit_overlay::Modal;
use bochi_ai_wire_subscriptions::{
    ImportInto, SubscriptionConnectImportData, SubscriptionConnectedData,
};
use dioxus::html::FileData;
use dioxus::prelude::*;
use serde_json::Value;

const MAX_BYTES: u64 = 256 * 1024;

/// Replaces an account's credential with a CLI's credential file, the fallback when sign-in is
/// not possible. The gateway refuses another account's file and follows a plan the file reports.
#[component]
pub(crate) fn Import(
    account: Account,
    onclose: EventHandler<()>,
    ondone: EventHandler<()>,
) -> Element {
    let toaster = use_toaster();
    let entry = use_resource({
        let kind = account.kind;
        move || async move { super::account::catalog_entry(kind).await }
    });
    let location = entry
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok().cloned().flatten())
        .and_then(|e| e.sign_in.and_then(|s| s.credential_file));
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let mut done = use_signal(|| None::<SubscriptionConnectedData>);
    let id = account.id.clone();
    let kind = account.kind;
    let help = match location {
        Some(path) => format!(
            "Find it at {path} on a computer where you signed in. CLIProxyAPI auth files work too."
        ),
        None => "Claude Code, Codex CLI and CLIProxyAPI credential files are accepted.".into(),
    };
    rsx! {
        Modal {
            title: "Import a credential for {account.name}",
            onclose: move |_| onclose.call(()),
            actions: rsx! {
                if done().is_some() {
                    button { r#type: "button", class: "button primary", onclick: move |_| onclose.call(()), "Done" }
                } else {
                    button { r#type: "button", class: "button", onclick: move |_| onclose.call(()), "Cancel" }
                }
            },
            if let Some(done) = done() {
                SignedIn { done }
            } else {
                Field { label: "Credential file", id: "import-file", help, required: true, error: error(),
                    FileDrop { id: "import-file", accept: "application/json,.json", hint: "JSON, up to 256 KiB", disabled: busy(), invalid: error().is_some(),
                        onfile: move |file: FileData| {
                            let id = id.clone();
                            spawn(async move {
                                if file.size() > MAX_BYTES {
                                    return error.set(Some("Choose a JSON file under 256 KiB.".into()));
                                }
                                let Some(kind) = kind else {
                                    return error.set(Some("This account's provider could not be read.".into()));
                                };
                                busy.set(true);
                                let parsed = file.read_bytes().await.ok().and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
                                let result = match parsed {
                                    Some(credential) => {
                                        let body = SubscriptionConnectImportData { kind, credential, plan: None, name: None, into: Some(ImportInto::Account(id)) };
                                        connect::import(&body).await.map_err(|e| e.to_string())
                                    }
                                    None => Err("That file is not JSON.".into()),
                                };
                                busy.set(false);
                                match result {
                                    Ok(signed) => {
                                        toaster.success("Credential imported");
                                        ondone.call(());
                                        done.set(Some(signed));
                                    }
                                    Err(message) => error.set(Some(message)),
                                }
                            });
                        },
                    }
                }
            }
        }
    }
}

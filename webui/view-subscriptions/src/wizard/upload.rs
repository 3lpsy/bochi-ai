use crate::account::accounts;
use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::connect;
use bochi_ai_webui_kit_core::{ErrorState, Skeleton};
use bochi_ai_webui_kit_form::{Choice, Field, FileDrop, FormSection, Select};
use bochi_ai_wire_providers::{ProviderCatalogEntryData, SubscriptionPlan};
use bochi_ai_wire_subscriptions::{
    IMPORT_NEEDS_ACCOUNT, ImportInto, SubscriptionConnectImportData, SubscriptionConnectedData,
};
use dioxus::html::FileData;
use dioxus::prelude::*;
use serde_json::Value;

const MAX_BYTES: u64 = 256 * 1024;
// The choice that makes a new account; no account ID can start with "+".
const NEW: &str = "+new";

/// Creates the account from a CLI's or CLIProxyAPI's credential file instead of signing in.
/// A file that names no account asks which account it belongs to. `children` holds the optional
/// plan and name, shown between the file and the Import bar.
#[component]
pub(super) fn UploadCredential(
    entry: ProviderCatalogEntryData,
    plan: Option<SubscriptionPlan>,
    name: Option<String>,
    onimported: EventHandler<SubscriptionConnectedData>,
    onsignin: EventHandler<()>,
    children: Element,
) -> Element {
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    // The chosen file, read and checked; Import sends it.
    let mut file = use_signal(|| None::<Value>);
    // Set when the gateway asked which account a file without an email belongs to.
    let mut held = use_signal(|| false);
    let mut target = use_signal(String::new);
    let kind = entry.kind;
    let help = match entry
        .sign_in
        .as_ref()
        .and_then(|s| s.credential_file.clone())
    {
        Some(path) => {
            format!("{path} from a computer where you signed in, or a CLIProxyAPI auth file.")
        }
        None => "A CLI or CLIProxyAPI credential file.".into(),
    };
    // A failed read is shown, never an empty list: "Create a new account" alone would
    // invite a duplicate of an account that exists.
    let mut choices = use_resource(move || async move {
        let all = accounts().await?;
        let mut options = vec![Choice::new(NEW, "Create a new account")];
        options.extend(
            all.into_iter()
                .filter(|a| a.kind == Some(kind))
                .map(|a| Choice::new(&a.id, &a.name)),
        );
        Ok::<_, ApiError>(options)
    });
    let options = match &*choices.read() {
        Some(Ok(options)) => Some(Ok(options.clone())),
        Some(Err(error)) => Some(Err(error.to_string())),
        None => None,
    };
    let is_blocked = held() && !matches!(options, Some(Ok(_)));
    let send = use_callback(move |(credential, into): (Value, Option<ImportInto>)| {
        let (plan, name) = (plan, name.clone());
        spawn(async move {
            busy.set(true);
            let body = SubscriptionConnectImportData {
                kind,
                credential: credential.clone(),
                plan,
                name,
                into,
            };
            let result = connect::import(&body).await;
            busy.set(false);
            match result {
                Ok(done) => onimported.call(done),
                Err(ApiError::Coded(code, _)) if code == IMPORT_NEEDS_ACCOUNT => {
                    held.set(true);
                    error.set(None);
                }
                Err(failure) => error.set(Some(failure.to_string())),
            }
        });
    });
    let import = move |_| {
        let Some(credential) = file() else {
            return error.set(Some("Choose a credential file.".into()));
        };
        let into = match (held(), target.read().as_str()) {
            (false, _) => None,
            (true, "") => return error.set(Some("Choose an account.".into())),
            (true, NEW) => Some(ImportInto::New),
            (true, id) => Some(ImportInto::Account(id.to_owned())),
        };
        send.call((credential, into));
    };
    rsx! {
        FormSection { title: "Credential file", description: "Import a signed-in CLI's credential instead of signing in here.",
            Field { label: "Credential file", id: "connect-file", help, required: true, error: if held() { None } else { error() },
                FileDrop { id: "connect-file", accept: "application/json,.json", hint: "JSON, up to 256 KiB", disabled: busy(), invalid: !held() && error().is_some(),
                    onfile: move |chosen: FileData| {
                        spawn(async move {
                            held.set(false);
                            file.set(None);
                            error.set(None);
                            if chosen.size() > MAX_BYTES {
                                return error.set(Some("Choose a JSON file under 256 KiB.".into()));
                            }
                            let parsed = chosen.read_bytes().await.ok().and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
                            match parsed.filter(Value::is_object) {
                                Some(credential) => file.set(Some(credential)),
                                None => error.set(Some("That file is not a JSON credential.".into())),
                            }
                        });
                    },
                }
            }
            if held() {
                match options {
                    Some(Ok(options)) => rsx! {
                        Field { label: "Account", id: "connect-into", error: error(), required: true,
                            help: "This file names no account. Choose the one it belongs to, or create a new one.",
                            Select { id: "connect-into", value: target(), placeholder: "Choose an account",
                                options, onchange: move |v| target.set(v) }
                        }
                    },
                    Some(Err(message)) => rsx! {
                        p { class: "muted", "This file names no account, so Bochi needs to know which one it belongs to." }
                        ErrorState { message: format!("Couldn't read the accounts. {message}"), onretry: move |_| choices.restart() }
                    },
                    None => rsx! { Skeleton { width: "60%" } },
                }
            }
        }
        {children}
        footer { class: "form-footer",
            button { r#type: "button", class: "button", onclick: move |_| onsignin.call(()), "Sign in instead" }
            button { r#type: "button", class: "button primary", disabled: busy() || is_blocked, onclick: import,
                if busy() { "Importing…" } else { "Import" }
            }
        }
    }
}

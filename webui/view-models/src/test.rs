use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::lookups;
use bochi_ai_webui_kit_core::{Icon, IconName, now};
use bochi_ai_webui_kit_form::{Choice, EntityPicker, Field, lookup_error};
use bochi_ai_webui_kit_overlay::Drawer;
use bochi_ai_webui_lookup_retry::LookupRetry;
use bochi_ai_wire_keys::KeyStatus;
use dioxus::prelude::*;

const PROMPT: &str = "Reply with the single word OK.";

/// Active keys that may call `model`, by alias; the gateway still checks the team's grants.
async fn keys_for(model: String) -> Result<Vec<Choice>, ApiError> {
    Ok(lookups::all_keys(Some(KeyStatus::Active))
        .await?
        .into_iter()
        .filter(|row| {
            row.data
                .key
                .models
                .iter()
                .any(|m| m == "*" || m == "all-team-models" || *m == model)
        })
        .map(|row| {
            Choice::new(row.data.key.key_id.clone(), row.data.key.key_alias)
                .hint(row.data.key.key_id)
        })
        .collect())
}

/// Sends one short chat request through the gateway as a chosen key, like a client would.
#[component]
pub(crate) fn TestDrawer(model: String, onclose: EventHandler<()>) -> Element {
    let lookup = model.clone();
    let mut choices = use_resource(move || keys_for(lookup.clone()));
    let mut key = use_signal(String::new);
    let mut prompt = use_signal(|| PROMPT.to_string());
    let mut output = use_signal(String::new);
    let mut outcome = use_signal(|| None::<Result<i64, String>>);
    let mut busy = use_signal(|| false);
    let send = {
        let model = model.clone();
        move |_| {
            let model = model.clone();
            async move {
                if *busy.peek() || key.peek().is_empty() {
                    return;
                }
                busy.set(true);
                output.set(String::new());
                outcome.set(None);
                let body = serde_json::json!({
                    "model": model,
                    "messages": [{"role": "user", "content": prompt.peek().clone()}],
                    "max_tokens": 32,
                    "stream": false,
                });
                let started = now();
                let result = bochi_ai_webui_client_playground::complete(
                    &model,
                    &key.peek(),
                    "/v1/chat/completions",
                    &body,
                    |text| output.write().push_str(text),
                )
                .await;
                busy.set(false);
                outcome.set(Some(
                    result
                        .map(|_| (now() - started).num_milliseconds())
                        .map_err(|e| e.to_string()),
                ));
            }
        }
    };
    let options = choices
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned();
    let failed = lookup_error(choices.read().as_ref(), "keys");
    rsx! {
        Drawer { title: "Test {model}", onclose,
            div { class: "drawer-body test-drawer",
                h2 { "Send a test request" }
                p { class: "muted", "One short chat request through the gateway, billed and logged like any other." }
                Field { label: "Virtual key", id: "test-key", help: "Active keys that grant this model. The request counts toward its spend.",
                    EntityPicker { id: "test-key", value: key(), options, error: failed.clone(), placeholder: "Search keys", empty: "No active key grants this model", onchange: move |v| key.set(v) }
                    LookupRetry { error: failed, onretry: move |_| choices.restart() }
                }
                Field { label: "Prompt", id: "test-prompt", help: "Capped at 32 output tokens.",
                    textarea { id: "test-prompt", class: "control", rows: "3", maxlength: "2000", value: "{prompt}", oninput: move |e| prompt.set(e.value()) }
                }
                button { class: "button primary", r#type: "button", disabled: busy() || key().is_empty(), onclick: send,
                    Icon { name: IconName::Play }
                    if busy() { "Sending…" } else { "Send" }
                }
                match outcome() {
                    Some(Ok(ms)) => rsx! { div { class: "note good", Icon { name: IconName::Check } span { "Answered in {ms} ms." } } },
                    Some(Err(message)) => rsx! { div { class: "note warn", Icon { name: IconName::Alert } span { "{message}" } } },
                    None => rsx! {},
                }
                if !output().is_empty() {
                    pre { class: "result-box", "{output}" }
                }
            }
        }
    }
}

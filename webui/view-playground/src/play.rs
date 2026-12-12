use super::settings::SettingsFields;
use super::transcript::Transcript;
use bochi_ai_webui_kit_core::{Icon, IconName, PageHeader, StatusBadge, Tone};
use bochi_ai_webui_kit_overlay::Drawer;
use bochi_ai_webui_provider_playground::{PlaygroundSession, RunState};
use dioxus::prelude::*;

/// `/playground`: a chat with one model through the gateway, sent as a chosen key.
#[component]
pub fn Playground() -> Element {
    let mut models = use_resource(super::catalog::models);
    let mut keys = use_resource(super::catalog::active_keys);
    let models_failed =
        matches!(&*models.read(), Some(Err(_))).then(|| "Could not load models.".to_owned());
    let keys_failed =
        matches!(&*keys.read(), Some(Err(_))).then(|| "Could not load keys.".to_owned());
    let session = use_context::<PlaygroundSession>();
    let mut chat = session.conversation;
    use_effect(move || {
        // Subscribe to router changes; `history().current_route()` also exposes `#` fragments.
        let _route = router().full_route_string();
        let current_route = history().current_route();
        let cleaned = scrub_playground_route(&current_route);
        let active_route = cleaned.as_deref().unwrap_or(&current_route);
        if let Some(model) = bochi_ai_webui_paths::param(active_route, "model") {
            let known = models
                .read()
                .as_ref()
                .and_then(|list| list.as_ref().ok())
                .map(|list| list.iter().any(|facts| facts.id == model));
            if let Some(known) = known {
                if known {
                    chat.write().model = model;
                }
                navigator().replace("/playground");
                return;
            }
        }
        if let Some(cleaned) = cleaned {
            navigator().replace(cleaned);
        }
    });
    let current = chat.read();
    let model_list = models
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned();
    let max_output = model_list
        .as_ref()
        .and_then(|all| all.iter().find(|m| m.id == current.model))
        .map(|m| m.max_output);
    let mut sheet = use_signal(|| false);
    let checked = current.params.check(max_output);
    let errors = checked.clone().err().unwrap_or_default();
    let valid = checked.is_ok();
    let params = checked.unwrap_or_default();
    let curl =
        use_callback(move |_| super::curl::curl("/v1/chat/completions", &chat.peek().body(params)));
    let chosen = !current.model.is_empty() && !current.key_id().is_empty();
    let ready = chosen && valid;
    let placeholder = match (chosen, valid) {
        (false, _) => "Choose a model and a key first.",
        (true, false) => "Fix the parameters first.",
        (true, true) => "Message. Enter sends, Shift+Enter adds a line.",
    };
    let key_list = keys.read().as_ref().and_then(|r| r.as_ref().ok()).cloned();
    // The phone button names the chosen model and key, since the panel that shows them is hidden.
    let key_id = current.key_id().to_owned();
    let key_name = key_list
        .as_ref()
        .and_then(|all| all.iter().find(|k| k.value == key_id))
        .map_or(key_id, |k| k.label.clone());
    let summary = match (current.model.as_str(), key_name.as_str()) {
        ("", _) | (_, "") => "Choose a model and a key".to_owned(),
        (model, key) => format!("{model} as {key}"),
    };
    let load_error = match (&*models.read(), &*keys.read()) {
        (Some(Err(e)), _) => Some(format!("Models did not load: {e}")),
        (_, Some(Err(e))) => Some(format!("Keys did not load: {e}")),
        _ => None,
    };
    rsx! {
        PageHeader { title: "Playground", subtitle: "Chat with a model through the gateway as one of your keys, then copy the request." }
        if let Some(message) = load_error {
            div { class: "form-error", role: "alert", "{message}" }
        }
        if (session.save_failed)() {
            div { class: "form-error", role: "alert", "This browser could not save the latest changes to this chat." }
        }
        // Phones keep the chat first: the settings sit behind this button, in a sheet.
        button { class: "button play-settings-open phone-only", r#type: "button", aria_haspopup: "dialog", onclick: move |_| sheet.set(true),
            Icon { name: IconName::Sliders }
            span { class: "play-settings-summary", "{summary}" }
            if !valid { StatusBadge { tone: Tone::Bad, label: "Fix parameters" } }
        }
        div { class: "play-layout",
            aside { class: "panel play-panel play-settings wide-only", aria_label: "Chat settings",
                SettingsFields { chat, models: model_list.clone(), keys: key_list.clone(), errors: errors.clone(), prefix: "play",
                    models_failed: models_failed.clone(), keys_failed: keys_failed.clone(),
                    onretry_models: move |_| models.restart(), onretry_keys: move |_| keys.restart() }
            }
            Transcript {
                messages: current.messages.clone(),
                state: current.state,
                elapsed_ms: current.elapsed_ms,
                draft: current.draft.clone(),
                ondraft: move |v| chat.write().draft = v,
                ready,
                placeholder,
                running: current.state == RunState::Running,
                curl,
                onsend: move |_| session.send.call(params),
                onstop: session.stop,
                onnew: session.start_new,
            }
        }
        if sheet() {
            Drawer { title: "Chat settings", onclose: move |_| sheet.set(false),
                div { class: "play-panel play-sheet",
                    SettingsFields { chat, models: model_list, keys: key_list, errors, prefix: "play-sheet", models_failed, keys_failed,
                        onretry_models: move |_| models.restart(), onretry_keys: move |_| keys.restart() }
                }
                footer { class: "modal-actions",
                    button { class: "button primary", r#type: "button", onclick: move |_| sheet.set(false), "Done" }
                }
            }
        }
    }
}

/// Strips any `?key=` parameter or `#` fragment from `/playground`, keeping `?model=` until applied.
fn scrub_playground_route(route: &str) -> Option<String> {
    let (base, fragment) = match route.split_once('#') {
        Some((base, fragment)) => (base, Some(fragment)),
        None => (route, None),
    };
    let (path, query) = base.split_once('?').unwrap_or((base, ""));
    if path.trim_end_matches('/') != "/playground" {
        return None;
    }
    let has_key = bochi_ai_webui_paths::param(base, "key").is_some()
        || query.split('&').any(|pair| {
            let name = pair.split_once('=').map_or(pair, |(k, _)| k);
            name.eq_ignore_ascii_case("key")
        });
    if !has_key && fragment.is_none() {
        return None;
    }
    let cleaned = match bochi_ai_webui_paths::param(base, "model") {
        Some(model) => bochi_ai_webui_paths::with_query("/playground", &[("model", &model)]),
        None => "/playground".to_owned(),
    };
    (cleaned != route).then_some(cleaned)
}

#[cfg(test)]
mod tests {
    use super::scrub_playground_route;

    #[test]
    fn playground_route_scrubs_keys_and_fragments_while_keeping_model() {
        assert_eq!(scrub_playground_route("/playground"), None);
        assert_eq!(scrub_playground_route("/playground?model=gpt-4"), None);
        assert_eq!(
            scrub_playground_route("/playground?key=vk-123").as_deref(),
            Some("/playground")
        );
        assert_eq!(
            scrub_playground_route("/playground?KEY=vk-123&model=gpt-4").as_deref(),
            Some("/playground?model=gpt-4")
        );
        assert_eq!(
            scrub_playground_route("/playground#key=vk-123").as_deref(),
            Some("/playground")
        );
        assert_eq!(
            scrub_playground_route("/playground#section").as_deref(),
            Some("/playground")
        );
        assert_eq!(
            scrub_playground_route("/playground?model=gpt-4#key=vk-123").as_deref(),
            Some("/playground?model=gpt-4")
        );
        assert_eq!(
            scrub_playground_route("/playground?key=vk-123#foo").as_deref(),
            Some("/playground")
        );
        assert_eq!(scrub_playground_route("/requests?key=vk-123"), None);
    }
}

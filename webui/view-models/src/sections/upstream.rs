use super::number::error;
use crate::{draft::ModelDraft, units::tokens};
use bochi_ai_webui_client::FieldErrors;
use bochi_ai_webui_client_records::providers;
use bochi_ai_webui_kit_core::{Icon, IconName};
use bochi_ai_webui_kit_form::{Field, count_text, parse_count};
use bochi_ai_wire_providers::{ProviderModelData, ProviderModelSource};
use dioxus::prelude::*;

/// The limits the provider's listing reports for the chosen upstream model, shared with the
/// Limits section so its help names the route's cap rather than the vendor's.
#[derive(Clone, Copy)]
pub(crate) struct ListedLimits(pub Signal<Option<(u32, u32)>>);

/// The upstream model name, suggested from the provider's own listing when it has one.
#[component]
pub(crate) fn UpstreamField(
    form: Signal<ModelDraft>,
    errors: Signal<FieldErrors>,
    provider: String,
    editing: bool,
) -> Element {
    let lookup = provider.clone();
    let listing = use_resource(use_reactive!(|lookup| async move {
        if lookup.is_empty() {
            return None;
        }
        providers::models(&lookup).await.ok()
    }));
    // A route can allow less than the vendor's API (ChatGPT sign-in caps Codex models below the
    // API's window), so the listing's smaller limits win once per model and limit pair.
    let mut capped = use_signal(String::new);
    let shared = try_use_context::<ListedLimits>();
    use_effect(move || {
        let upstream = form.read().upstream.trim().to_owned();
        let found = listing.read().clone().flatten().and_then(|l| {
            let m = l.models.into_iter().find(|m| m.id == upstream)?;
            m.max_input_tokens.zip(m.max_output_tokens)
        });
        if let Some(ListedLimits(mut limits)) = shared
            && *limits.peek() != found
        {
            limits.set(found);
        }
        if editing {
            return;
        }
        let Some((i, o)) = found else {
            return;
        };
        let key = format!("{upstream}/{i}/{o}");
        if *capped.peek() == key {
            return;
        }
        capped.set(key);
        let over = |text: &str, limit: u32| parse_count(text).is_some_and(|n| n > u64::from(limit));
        let (input, output) = {
            let f = form.peek();
            (over(&f.max_input, i), over(&f.max_output, o))
        };
        if input || output {
            let mut f = form.write();
            if input {
                f.max_input = count_text(i);
            }
            if output {
                f.max_output = count_text(o);
            }
        }
    });
    let draft = form.read().clone();
    let listing = listing.read().clone().flatten();
    let models = listing
        .as_ref()
        .map(|l| l.models.clone())
        .unwrap_or_default();
    let current = models
        .iter()
        .find(|m| m.id == draft.upstream.trim())
        .cloned();
    let help = match listing.as_ref().map(|l| l.source) {
        _ if provider.is_empty() => "Choose a target first to see the models it serves.",
        Some(ProviderModelSource::Upstream) => {
            "Pick a model the provider lists, or type any name it accepts."
        }
        Some(ProviderModelSource::Catalog) => {
            "These are the models this provider kind is known to serve. Any other name it accepts works too."
        }
        None => "The model name the provider expects. Bochi could not read a listing, so type it.",
    };
    rsx! {
        Field { label: "Upstream model", id: "model-upstream", error: error(errors, "upstream_model"), help,
            input {
                id: "model-upstream",
                class: "control mono",
                r#type: "text",
                list: "model-upstream-list",
                maxlength: "256",
                autocomplete: "off",
                placeholder: "claude-opus-5-5",
                value: "{draft.upstream}",
                aria_invalid: "{error(errors, \"upstream_model\").is_some()}",
                aria_describedby: "model-upstream-help model-upstream-error",
                oninput: move |event| form.write().upstream = event.value(),
            }
            datalist { id: "model-upstream-list",
                for model in models.iter() {
                    option { key: "{model.id}", value: "{model.id}", {model.display_name.clone().unwrap_or_default()} }
                }
            }
            if !draft.upstream.trim().is_empty() && listing.is_some() {
                ListingNote { form, current }
            }
        }
    }
}

/// Says whether the provider lists the typed name, and offers its limits when it reports them.
#[component]
fn ListingNote(form: Signal<ModelDraft>, current: Option<ProviderModelData>) -> Element {
    let Some(model) = current else {
        return rsx! {
            div { class: "note warn", Icon { name: IconName::Alert } span { "The provider does not list this name. Check the spelling before saving." } }
        };
    };
    let limits = model.max_input_tokens.zip(model.max_output_tokens);
    let draft = form.read();
    let differs =
        limits.is_some_and(|listed| limits_differ(&draft.max_input, &draft.max_output, listed));
    rsx! {
        div { class: "field-hint",
            Icon { name: IconName::Check }
            span { "Listed by the provider" if let Some((i, o)) = limits { " with {tokens(i)} context and {tokens(o)} output" } "." }
            if differs {
                button { class: "button small", r#type: "button",
                    onclick: move |_| if let Some((i, o)) = limits {
                        let mut f = form.write();
                        f.max_input = count_text(i);
                        f.max_output = count_text(o);
                    },
                    "Use these limits"
                }
            }
        }
    }
}

/// True when either formatted limit disagrees numerically with the provider listing.
fn limits_differ(max_input: &str, max_output: &str, listed: (u32, u32)) -> bool {
    parse_count(max_input) != Some(u64::from(listed.0))
        || parse_count(max_output) != Some(u64::from(listed.1))
}

#[cfg(test)]
mod tests {
    use super::limits_differ;

    #[test]
    fn formatted_counts_match_listed_limits_numerically() {
        assert!(!limits_differ("200,000", "8,192", (200_000, 8_192)));
        assert!(!limits_differ("200000", "8192", (200_000, 8_192)));
        assert!(limits_differ("128,000", "8,192", (200_000, 8_192)));
        assert!(limits_differ("200,000", "", (200_000, 8_192)));
    }
}

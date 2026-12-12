use bochi_ai_webui_client::ApiError;
use bochi_ai_webui_client_records::{pools, providers, subscriptions};
use bochi_ai_webui_kit_core::{EmptyState, ErrorState, Icon, IconName, Skeleton};
use bochi_ai_webui_kit_form::{Choice, Select};
use bochi_ai_webui_paths::{Resource, with_query};
use bochi_ai_wire_providers::{ProviderModelData, ProviderModelSource, SubscriptionPlan};
use dioxus::prelude::*;

/// What a subscription provider's models route through: its pools, and the plan a new pool
/// would take when the provider's accounts share one.
#[derive(Clone, Debug, PartialEq)]
struct Routes {
    /// Pool IDs with their names, in ID order.
    pools: Vec<(String, String)>,
    plan: Option<SubscriptionPlan>,
}

async fn routes(provider: String) -> Result<Routes, ApiError> {
    let mut found: Vec<(String, String)> = pools::choices()
        .await?
        .into_iter()
        .filter(|p| p.data.provider == provider)
        .map(|p| (p.id.clone(), p.data.name.unwrap_or(p.id)))
        .collect();
    found.sort();
    let accounts = subscriptions::choices().await?;
    let mut plans = accounts
        .iter()
        .filter(|a| a.data.provider == provider)
        .map(|a| a.data.plan);
    let plan = plans
        .next()
        .filter(|first| plans.all(|plan| plan == *first));
    Ok(Routes { pools: found, plan })
}

/// The model form's link for one upstream model on `target`, with the limits the listing gave.
fn model_link(target: &str, model: Option<&ProviderModelData>) -> String {
    let limit = |v: Option<u32>| v.map(|n| n.to_string());
    let (input, output) = (
        limit(model.and_then(|m| m.max_input_tokens)),
        limit(model.and_then(|m| m.max_output_tokens)),
    );
    let mut params = vec![("target", target)];
    if let Some(m) = model {
        params.push(("upstream", m.id.as_str()));
    }
    if let Some(n) = &input {
        params.push(("max_input", n));
    }
    if let Some(n) = &output {
        params.push(("max_output", n));
    }
    with_query(&Resource::Models.create(), &params)
}

/// The connect wizard at its "Add models" step for a pool.
fn add_models_link(pool: &str) -> String {
    with_query(&Resource::Subscriptions.create(), &[("pool", pool)])
}

/// The provider's upstream models, read live so the operator sees what a model can target.
/// A subscription's models route through a pool, so its actions name one: "Add models" opens
/// the connect wizard's model step for the pool, and each row opens the model form on it.
#[component]
pub(crate) fn ProviderModels(id: String, #[props(default)] subscription: bool) -> Element {
    let provider = id.clone();
    let mut routing = use_resource({
        let id = id.clone();
        move || {
            let id = id.clone();
            async move {
                if subscription {
                    routes(id).await.map(Some)
                } else {
                    Ok(None)
                }
            }
        }
    });
    let mut picked = use_signal(String::new);
    let mut listing = use_resource(move || {
        let id = id.clone();
        async move { providers::models(&id).await }
    });
    let routed = match &*routing.read() {
        Some(Ok(found)) => Some(Ok(found.clone())),
        Some(Err(error)) => Some(Err(error.to_string())),
        None => None,
    };
    let known = routed
        .as_ref()
        .and_then(|r| r.as_ref().ok().cloned().flatten());
    let pool_ids = known.as_ref().map(|r| r.pools.clone()).unwrap_or_default();
    // The chosen pool, or the first while nothing valid is chosen.
    let pool = pool_ids
        .iter()
        .find(|(id, _)| *id == picked())
        .or(pool_ids.first())
        .map(|(id, _)| id.clone());
    let target = match (&pool, subscription) {
        (Some(pool), true) => Some(format!("pool:{pool}")),
        (None, true) => None,
        (_, false) => Some(format!("provider:{provider}")),
    };
    let head_actions = if !subscription {
        rsx! { Link { class: "button primary", to: model_link(&format!("provider:{provider}"), None), "Create model" } }
    } else {
        match (&routed, &pool) {
            (None, _) => rsx! { Skeleton { width: "120px" } },
            (Some(Err(_)), _) => rsx! {},
            (Some(Ok(_)), Some(pool)) => rsx! {
                if pool_ids.len() > 1 {
                    Select { id: "provider-models-pool", value: pool.clone(), compact: true, aria_label: "Pool for new models",
                        options: pool_ids.iter().map(|(id, name)| Choice::new(id.clone(), name.clone())).collect::<Vec<_>>(),
                        onchange: move |v| picked.set(v) }
                }
                Link { class: "button", to: pool_link(&provider, known.as_ref().and_then(|r| r.plan)), "Create pool" }
                Link { class: "button primary", to: add_models_link(pool), Icon { name: IconName::Plus } "Add models" }
            },
            (Some(Ok(_)), None) => rsx! {
                Link { class: "button primary", to: pool_link(&provider, known.as_ref().and_then(|r| r.plan)), "Create pool" }
            },
        }
    };
    let routing_note = match (&routed, &pool, subscription) {
        (Some(Err(message)), _, true) => rsx! {
            ErrorState { message: format!("Couldn't read this provider's pools. {message}"), onretry: move |_| routing.restart() }
        },
        (Some(Ok(_)), None, true) => rsx! {
            div { class: "note", Icon { name: IconName::Info }
                span { "Models reach a subscription through a pool. Create a pool, then add models to it." }
            }
        },
        _ => rsx! {},
    };
    match &*listing.read() {
        None => {
            rsx! { div { class: "form-page", Skeleton { width: "50%" } Skeleton {} Skeleton { width: "70%" } } }
        }
        Some(Err(error)) => {
            rsx! { ErrorState { message: error.to_string(), onretry: move |_| listing.restart() } }
        }
        Some(Ok(data)) if data.models.is_empty() => rsx! {
            EmptyState { title: "No models listed", body: "The provider answered with an empty list. Check its endpoint and key." }
        },
        Some(Ok(data)) => {
            let note = match data.source {
                ProviderModelSource::Upstream => "Listed by the provider just now.",
                ProviderModelSource::Catalog => {
                    "Built-in list. This provider has no listing the gateway can read."
                }
            };
            let number = |v: Option<u32>| {
                v.map_or_else(
                    || "—".to_owned(),
                    |n| bochi_ai_webui_format::number(i64::from(n)),
                )
            };
            rsx! {
                div { class: "provider-models-head",
                    p { class: "muted", "{note}" }
                    div { class: "page-actions", {head_actions} }
                }
                {routing_note}
                div { class: "table-wrap",
                    table { class: "data-table",
                        thead { tr { th { "Upstream model" } th { "Name" } th { class: "end", "Context" } th { class: "end", "Max output" } if target.is_some() { th { span { class: "visually-hidden", "Actions" } } } } }
                        tbody {
                            for model in data.models.iter() {
                                tr { key: "{model.id}",
                                    td { code { "{model.id}" } }
                                    td { "{model.display_name.as_deref().unwrap_or(\"—\")}" }
                                    td { class: "end", "{number(model.max_input_tokens)}" }
                                    td { class: "end", "{number(model.max_output_tokens)}" }
                                    if let Some(target) = &target {
                                        td { class: "end", Link { class: "button small", to: model_link(target, Some(model)), "Create model" } }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn pool_link(provider: &str, plan: Option<SubscriptionPlan>) -> String {
    let mut params = vec![("provider", provider)];
    if let Some(plan) = plan {
        params.push(("plan", plan.name()));
    }
    with_query(&Resource::Pools.create(), &params)
}

#[cfg(test)]
mod tests {
    use super::{add_models_link, model_link, pool_link};
    use bochi_ai_wire_providers::{ProviderModelData, SubscriptionPlan};

    #[test]
    fn links_name_the_pool_the_model_and_its_limits() {
        assert_eq!(
            add_models_link("claude-max-20x"),
            "/subscriptions/new?pool=claude-max-20x"
        );
        let model = ProviderModelData {
            id: "claude-opus-5-5".into(),
            display_name: None,
            max_input_tokens: Some(200_000),
            max_output_tokens: None,
        };
        assert_eq!(
            model_link("pool:claude-max-20x", Some(&model)),
            "/models/new?target=pool%3Aclaude-max-20x&upstream=claude-opus-5-5&max_input=200000"
        );
        assert_eq!(
            model_link("provider:openai-api", None),
            "/models/new?target=provider%3Aopenai-api"
        );
        assert_eq!(
            pool_link("claude", SubscriptionPlan::from_name("pro")),
            "/pools/new?provider=claude&plan=pro"
        );
    }
}

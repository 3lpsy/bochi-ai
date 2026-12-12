use super::sign_in::BASE;
use crate::{
    SubscriptionError,
    accounts::Account,
    catalog::{Result, now},
    credentials,
    providers::MODELS_LIMIT,
    remote,
};
use bochi_ai_antigravity::USER_AGENT;
use bochi_ai_record_store::RecordStore;
use bochi_ai_trace_context::{Operation, Unit};
use reqwest::{Client, RequestBuilder};
use serde_json::{Value, json};

/// Probes Antigravity connectivity using the account's live access token.
pub(crate) async fn probe(store: &RecordStore, a: &Account, upstream: &Client) -> Result<()> {
    let c = credentials::load(store, &a.row, &a.provider_row)
        .await?
        .ok_or(SubscriptionError::Unauthorized)?;
    if c.tokens.expires_at.is_some_and(|exp| exp <= now()) {
        return Err(SubscriptionError::Unauthorized);
    }
    let req = models_request(upstream, &c.tokens.access, c.tokens.account_id.as_deref());
    let body = Unit::new(Operation::ProviderModels)
        .with_destination("antigravity")
        .run_result(remote::json_within(req, MODELS_LIMIT))
        .await?;
    listing(&body).ok_or(SubscriptionError::Upstream)?;
    Ok(())
}

/// Asks Cloud Code which models this account may use.
pub(crate) fn models_request(
    upstream: &Client,
    access: &str,
    project: Option<&str>,
) -> RequestBuilder {
    let body = match project {
        Some(project) => json!({"project":project}),
        None => json!({}),
    };
    upstream
        .post(format!("{BASE}/v1internal:fetchAvailableModels"))
        .bearer_auth(access)
        .header("user-agent", USER_AGENT)
        .json(&body)
}

// Cloud Code lists models it will not serve this account; these flags mark them
// (CLIProxyAPI `unavailableAntigravityCatalogModel`).
fn is_available(model: &Value) -> bool {
    let set = |key: &str| model.get(key).is_some_and(|v| !v.is_null() && *v != false);
    let cleared = |key: &str| model.get(key).is_some_and(|v| !v.is_null() && *v != true);
    !["disabled", "isInternal", "internal", "internalOnly"]
        .into_iter()
        .any(set)
        && ![
            "authorized",
            "available",
            "enabled",
            "isEnabled",
            "public",
            "isPublic",
        ]
        .into_iter()
        .any(cleared)
}

/// Reshapes `fetchAvailableModels`' map of models into the `data[]` listing other vendors send.
pub(crate) fn listing(body: &Value) -> Option<Value> {
    let mut models: Vec<Value> = body["models"]
        .as_object()?
        .iter()
        .filter(|(_, model)| model.is_object() && is_available(model))
        .map(|(id, model)| {
            json!({"id":id,"display_name":model["displayName"],
                "max_input_tokens":model["maxTokens"],"max_tokens":model["maxOutputTokens"]})
        })
        .collect();
    models.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    Some(json!({"data":models}))
}

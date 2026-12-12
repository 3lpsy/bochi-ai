use crate::{
    SubscriptionError,
    accounts::account,
    catalog::{Kind, ProviderConfigData, Result, load, now},
    credentials,
    providers::{MODELS_LIMIT, models_request},
    remote,
};
use bochi_ai_provider_catalog::built_in_models;
use bochi_ai_record_store::RecordStore;
use bochi_ai_trace_context::{Operation, Unit};
use bochi_ai_wire_providers::{ProviderModelData, ProviderModelSource, ProviderModelsData};
use serde_json::Value;

const MAX_MODELS: usize = 2000;

/// The upstream models a provider serves: its own listing where Bochi can read one, else the
/// built-in list for a subscription kind.
pub async fn provider_models(
    store: &RecordStore,
    id: &str,
    transport: &crate::Transport,
) -> Result<ProviderModelsData> {
    let (row, p) = load::<ProviderConfigData>(store, "providers", id).await?;
    if !p.enabled {
        return Err(SubscriptionError::Unavailable);
    }
    if let Some(entry) = unlisted(&p) {
        return Ok(ProviderModelsData {
            source: ProviderModelSource::Catalog,
            models: preset_models(entry),
        });
    }
    // The span ends with the listing; a subscription's failure is recorded before the
    // catalog fallback hides it from the caller.
    let unit = || Unit::new(Operation::ProviderModels).with_destination(p.kind.name());
    let listing = match p.kind {
        Kind::Compatible => {
            let read = async {
                let req = models_request(store, &row, &p, transport).await?;
                remote::json_within(req, MODELS_LIMIT).await
            };
            Some(unit().run_result(read).await?)
        }
        Kind::Claude | Kind::Antigravity => unit()
            .run_result(account_listing(store, id, p.kind, transport))
            .await
            .ok()
            .flatten(),
        Kind::Codex => None,
    };
    Ok(match listing {
        Some(body) => ProviderModelsData {
            source: ProviderModelSource::Upstream,
            models: parse(&body)?,
        },
        None => ProviderModelsData {
            source: ProviderModelSource::Catalog,
            models: built_in_models(p.kind),
        },
    })
}

/// The catalog entry of a compatible provider whose vendor documents no model listing.
pub(crate) fn unlisted(p: &ProviderConfigData) -> Option<&'static str> {
    let base = p
        .base_url
        .as_deref()
        .filter(|_| p.kind == Kind::Compatible)?;
    bochi_ai_provider_catalog::unlisted_entry(base)
}

/// The presets that name `entry` as a route, as the listing such a vendor does not publish.
pub(crate) fn preset_models(entry: &str) -> Vec<ProviderModelData> {
    let presets = bochi_ai_model_presets::presets().unwrap_or_default();
    presets
        .iter()
        .filter(|p| p.routes.iter().any(|r| r == entry))
        .map(|p| ProviderModelData {
            id: p.upstream_model.clone(),
            display_name: Some(p.name.clone()),
            max_input_tokens: Some(p.max_input_tokens),
            max_output_tokens: Some(p.max_output_tokens),
        })
        .collect()
}

// Reads the vendor's listing with the first account of this provider holding a live token.
async fn account_listing(
    store: &RecordStore,
    provider: &str,
    kind: Kind,
    transport: &crate::Transport,
) -> Result<Option<Value>> {
    for sub in store.list("subscriptions").await? {
        if sub.data["provider"] != provider || sub.data["enabled"] == false {
            continue;
        }
        let a = account(store, &sub.id).await?;
        let Some(c) = credentials::load(store, &a.row, &a.provider_row).await? else {
            continue;
        };
        if c.tokens.expires_at.is_some_and(|exp| exp <= now()) {
            continue;
        }
        let upstream = transport.subscription()?;
        if kind == Kind::Antigravity {
            let project = c.tokens.account_id.as_deref();
            let req = crate::antigravity::models_request(upstream, &c.tokens.access, project);
            let body = remote::json_within(req, MODELS_LIMIT).await?;
            return Ok(crate::antigravity::listing(&body));
        }
        let req = upstream
            .get("https://api.anthropic.com/v1/models?limit=1000")
            .bearer_auth(&c.tokens.access)
            .header("anthropic-version", "2023-06-01")
            .header("anthropic-beta", "oauth-2025-04-20");
        return remote::json_within(req, MODELS_LIMIT).await.map(Some);
    }
    Ok(None)
}

fn is_model_id(id: &str) -> bool {
    (1..=256).contains(&id.len()) && id.bytes().all(|c| c.is_ascii_graphic())
}

fn limit(v: &Value) -> Option<u32> {
    v.as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .filter(|n| *n > 0)
}

/// Reads OpenAI and Anthropic `data[]` listings and Google's `models[]`.
pub(crate) fn parse(body: &Value) -> Result<Vec<ProviderModelData>> {
    let items = body["data"]
        .as_array()
        .or_else(|| body["models"].as_array())
        .ok_or(SubscriptionError::Upstream)?;
    Ok(items
        .iter()
        .filter_map(|m| {
            let id = m["id"]
                .as_str()
                .or_else(|| m["name"].as_str().map(|n| n.trim_start_matches("models/")))?;
            is_model_id(id).then(|| ProviderModelData {
                id: id.to_owned(),
                display_name: m["display_name"]
                    .as_str()
                    .or_else(|| m["displayName"].as_str())
                    .filter(|n| n.len() <= 256 && !n.chars().any(char::is_control))
                    .map(str::to_owned),
                max_input_tokens: limit(&m["max_input_tokens"])
                    .or_else(|| limit(&m["context_length"]))
                    .or_else(|| limit(&m["inputTokenLimit"])),
                max_output_tokens: limit(&m["max_tokens"])
                    .or_else(|| limit(&m["outputTokenLimit"])),
            })
        })
        .take(MAX_MODELS)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::parse;
    use serde_json::json;

    #[test]
    fn listings_from_each_api_shape_become_model_ids_with_known_limits() {
        let anthropic = json!({"data":[{"id":"claude-opus-5-5","display_name":"Claude Opus 5.5",
            "max_input_tokens":1000000,"max_tokens":128000}]});
        let m = &parse(&anthropic).unwrap()[0];
        assert_eq!(
            (m.max_input_tokens, m.max_output_tokens),
            (Some(1000000), Some(128000))
        );
        let google = json!({"models":[{"name":"models/gemma","inputTokenLimit":8192}]});
        assert_eq!(parse(&google).unwrap()[0].id, "gemma");
        let openai = json!({"data":[{"id":"qwen3.8-27b"},{"id":""},{"object":"model"}]});
        assert_eq!(parse(&openai).unwrap().len(), 1);
        assert!(parse(&json!({"error":"no"})).is_err());
    }
}

pub mod managed;
use crate::{
    SubscriptionError,
    catalog::{Auth, Kind, ProviderConfigData, Result, decode, is_id, load, validate_record},
    remote,
};
use bochi_ai_record_store::RecordStore;
use bochi_ai_trace_context::{Operation, Unit};
use bochi_ai_wire_meta::RecordData;
use bochi_ai_wire_providers::validated_base_url;
use serde_json::json;

fn binding(row: &RecordData, p: &ProviderConfigData) -> Result<String> {
    let base = validated_base_url(p)?;
    Ok(match p.auth {
        Auth::AnthropicApiKey | Auth::GoogleApiKey => {
            format!(
                "provider/{}/{}/{base}",
                row.incarnation,
                auth_header(p.auth)
            )
        }
        _ => format!("provider/{}/{base}", row.incarnation),
    })
}
pub async fn set_provider_token(store: &RecordStore, id: &str, token: &str) -> Result<()> {
    if !is_id(id) {
        return Err(SubscriptionError::Invalid("invalid provider identifier"));
    }
    let tx = store.begin_write().await?;
    let row = store
        .get_in(&tx, "providers", id)
        .await?
        .ok_or(SubscriptionError::Missing)?;
    set_provider_token_in(store, &tx, &row, token).await?;
    tx.commit().await.map_err(|_| SubscriptionError::Storage)?;
    Ok(())
}

/// Bind a credential to this exact provider revision while its configuration is locked for writing.
pub async fn set_provider_token_in(
    store: &RecordStore,
    tx: &sea_orm::DatabaseTransaction,
    row: &RecordData,
    token: &str,
) -> Result<()> {
    write_token_in(store, tx, row, token).await.map(|_| ())
}

async fn write_token_in(
    store: &RecordStore,
    tx: &sea_orm::DatabaseTransaction,
    row: &RecordData,
    token: &str,
) -> Result<i64> {
    let current = store
        .get_in(tx, "providers", &row.id)
        .await?
        .ok_or(SubscriptionError::Missing)?;
    if current.incarnation != row.incarnation || current.version != row.version {
        return Err(SubscriptionError::Conflict);
    }
    validate_record("providers", &current.data)?;
    let provider: ProviderConfigData = decode(&current.data)?;
    if provider.kind != Kind::Compatible
        || provider.auth == Auth::None
        || !bochi_ai_wire_providers::is_provider_token(token)
    {
        return Err(SubscriptionError::Invalid(
            "choose an authenticated provider and a valid token",
        ));
    }
    let old = store
        .get_in(tx, "provider_secret", &row.incarnation)
        .await?;
    let value = store.seal(&binding(row, &provider)?, token.as_bytes())?;
    let credential = store
        .put_in(
            tx,
            "provider_secret",
            &row.incarnation,
            json!({"value":value}),
            old.map(|r| r.version),
        )
        .await?;
    bochi_ai_admin_audit::record_change(
        tx,
        "providers",
        &row.id,
        "credential_updated",
        credential.version,
    )
    .await
    .map_err(|_| SubscriptionError::Storage)?;
    Ok(credential.version)
}

pub(crate) async fn token(
    store: &RecordStore,
    row: &RecordData,
    p: &ProviderConfigData,
) -> Result<Option<String>> {
    if p.auth == Auth::None {
        return Ok(None);
    }
    let secret = store
        .get("provider_secret", &row.incarnation)
        .await?
        .ok_or(SubscriptionError::Unauthorized)?;
    if secret.data.is_null() {
        return Err(SubscriptionError::Unauthorized);
    }
    let bytes = store
        .open(
            &binding(row, p)?,
            secret.data["value"]
                .as_str()
                .ok_or(SubscriptionError::Storage)?,
        )
        .map_err(|_| SubscriptionError::Unauthorized)?;
    Ok(Some(
        String::from_utf8(bytes).map_err(|_| SubscriptionError::Storage)?,
    ))
}

pub(crate) const MODELS_LIMIT: usize = 4 * 1024 * 1024;

/// An authenticated `GET <base>/models` for a compatible provider.
pub(crate) async fn models_request(
    store: &RecordStore,
    row: &RecordData,
    p: &ProviderConfigData,
    transport: &crate::Transport,
) -> Result<reqwest::RequestBuilder> {
    let req = transport
        .compatible()?
        .get(format!("{}/models", validated_base_url(p)?));
    authorized(store, row, p, req).await
}

// A one-token chat completion, the check for a vendor with no model listing.
async fn ping_request(
    store: &RecordStore,
    row: &RecordData,
    p: &ProviderConfigData,
    transport: &crate::Transport,
    model: &str,
) -> Result<reqwest::RequestBuilder> {
    let body = json!({"model":model,"max_tokens":1,"messages":[{"role":"user","content":"ping"}]});
    let req = transport
        .compatible()?
        .post(format!("{}/chat/completions", validated_base_url(p)?))
        .json(&body);
    authorized(store, row, p, req).await
}

async fn authorized(
    store: &RecordStore,
    row: &RecordData,
    p: &ProviderConfigData,
    req: reqwest::RequestBuilder,
) -> Result<reqwest::RequestBuilder> {
    Ok(match (p.auth, token(store, row, p).await?) {
        (Auth::Bearer, Some(key)) => req.bearer_auth(key),
        (Auth::AnthropicApiKey, Some(key)) => req
            .header(auth_header(p.auth), key)
            .header("anthropic-version", "2023-06-01"),
        (Auth::GoogleApiKey, Some(key)) => req.header(auth_header(p.auth), key),
        _ => req,
    })
}

pub async fn test_provider(
    store: &RecordStore,
    id: &str,
    transport: &crate::Transport,
) -> Result<()> {
    let (row, p) = load::<ProviderConfigData>(store, "providers", id).await?;
    if !p.enabled {
        return Err(SubscriptionError::Unavailable);
    }
    Unit::new(Operation::ProviderProbe)
        .with_destination(p.kind.name())
        .run_result(probe(store, id, &row, &p, transport))
        .await
}

/// Asks the provider for the cheapest answer that proves its credential works.
async fn probe(
    store: &RecordStore,
    id: &str,
    row: &RecordData,
    p: &ProviderConfigData,
    transport: &crate::Transport,
) -> Result<()> {
    if let Some(entry) = crate::models::unlisted(p) {
        let models = crate::models::preset_models(entry);
        let model = models
            .first()
            .ok_or(SubscriptionError::Invalid("no known model to test with"))?;
        let req = ping_request(store, row, p, transport, &model.id).await?;
        let data = remote::json(req).await?;
        if !data["choices"].is_array() {
            return Err(SubscriptionError::Upstream);
        }
    } else if p.kind == Kind::Compatible {
        let req = models_request(store, row, p, transport).await?;
        let data = remote::json_within(req, MODELS_LIMIT).await?;
        if !data["data"].is_array() && !(p.auth == Auth::GoogleApiKey && data["models"].is_array())
        {
            return Err(SubscriptionError::Upstream);
        }
    } else {
        let upstream = transport.subscription()?;
        let mut worked = false;
        for sub in store
            .list("subscriptions")
            .await?
            .into_iter()
            .filter(|r| r.data["provider"] == id && r.data["enabled"] != false)
        {
            let a = crate::accounts::account(store, &sub.id).await?;
            let ok = if p.kind == Kind::Antigravity {
                crate::antigravity::probe(store, &a, upstream).await.is_ok()
            } else {
                crate::quotas::probe_using(store, &a, upstream)
                    .await
                    .is_ok()
            };
            if ok {
                worked = true;
                break;
            }
        }
        if !worked {
            return Err(SubscriptionError::Unavailable);
        }
    }
    Ok(())
}

pub(crate) fn auth_header(auth: Auth) -> &'static str {
    match auth {
        Auth::None | Auth::Bearer => "authorization",
        Auth::AnthropicApiKey => "x-api-key",
        Auth::GoogleApiKey => "x-goog-api-key",
    }
}

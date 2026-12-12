use super::session::{self, LIFETIME, Session};
use crate::{
    SubscriptionError::{self, Invalid},
    catalog::{Kind, ProviderConfigData, Result, SubscriptionAccountConfigData, decode, load, now},
    links::validate_links_in,
    oauth::{Pkce, authorize_url},
    oauth_config,
};
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_meta::RecordData;
use bochi_ai_wire_subscriptions::{SubscriptionConnectData, SubscriptionConnectStartData};
use serde_json::json;
use validator::Validate;

/// Starts a sign-in that creates its account when it completes.
pub async fn start_connect(
    store: &RecordStore,
    owner: &str,
    body: &SubscriptionConnectStartData,
) -> Result<SubscriptionConnectData> {
    if body.validate().is_err() {
        return Err(Invalid("choose one subscription provider or kind"));
    }
    let target = match &body.account {
        Some(id) => Some(load::<SubscriptionAccountConfigData>(store, "subscriptions", id).await?),
        None => None,
    };
    let provider_id = target
        .as_ref()
        .map(|(_, a)| &a.provider)
        .or(body.provider.as_ref());
    if let (Some((_, a)), Some(named)) = (&target, &body.provider)
        && &a.provider != named
    {
        return Err(Invalid("That account belongs to another provider."));
    }
    let (row, provider) = match (provider_id, body.kind) {
        (Some(id), _) => load::<ProviderConfigData>(store, "providers", id).await?,
        (None, Some(kind)) => provider_for_kind(store, kind).await?,
        (None, None) => return Err(Invalid("choose one subscription provider or kind")),
    };
    if provider.kind == Kind::Compatible {
        return Err(Invalid("choose a subscription provider"));
    }
    if !provider.enabled {
        return Err(Invalid(disabled(provider.kind)));
    }
    if body.plan.is_some_and(|p| !p.is_offered_by(provider.kind)) {
        return Err(Invalid("that plan is not sold for this provider"));
    }
    session::prune(store).await?;
    let pkce = Pkce::new();
    let authorization_url = authorize_url(&provider, &pkce)?;
    let pending = Session {
        owner: owner.into(),
        provider: row.id.clone(),
        provider_incarnation: row.incarnation.clone(),
        provider_version: row.version,
        verifier: pkce.verifier,
        plan: body.plan,
        name: body.name.clone(),
        account: body.account.clone(),
        expires: now() + LIFETIME,
        claimed: false,
        outcome: None,
    };
    session::save(store, &pkce.state, &pending, None).await?;
    Ok(SubscriptionConnectData {
        state: pkce.state,
        provider: row.id,
        authorization_url,
        redirect_uri: oauth_config::redirect_uri(&provider)?.into(),
        expires_at: pending.expires,
    })
}

/// The message for a sign-in refused because the kind's provider is switched off.
pub(super) fn disabled(kind: Kind) -> &'static str {
    match kind {
        Kind::Claude => {
            "The Claude subscription provider is disabled. Enable it to connect accounts."
        }
        Kind::Antigravity => {
            "The Google Antigravity provider is disabled. Enable it to connect accounts."
        }
        _ => "The ChatGPT subscription provider is disabled. Enable it to connect accounts.",
    }
}

// The first enabled provider of the kind, preferring the one named after it; else a new one.
pub(super) async fn provider_for_kind(
    store: &RecordStore,
    kind: Kind,
) -> Result<(RecordData, ProviderConfigData)> {
    let mut found = Vec::new();
    let mut disabled_exists = false;
    for row in store.list("providers").await? {
        if let Ok(p) = decode::<ProviderConfigData>(&row.data)
            && p.kind == kind
        {
            if p.enabled {
                found.push((row, p));
            } else {
                disabled_exists = true;
            }
        }
    }
    found.sort_by_key(|(row, _)| row.id != kind.name());
    if let Some(first) = found.into_iter().next() {
        return Ok(first);
    }
    // A disabled provider of the kind is a choice to honour, not a reason to create a second one.
    if disabled_exists {
        return Err(Invalid(disabled(kind)));
    }
    let name = bochi_ai_provider_catalog::entries()
        .into_iter()
        .find(|e| e.kind == kind)
        .map(|e| e.name);
    let data = json!({"kind":kind,"name":name});
    let tx = store.begin_write().await?;
    let mut id = kind.name().to_owned();
    if store.get_in(&tx, "providers", &id).await?.is_some() {
        id = format!("{id}-subscription");
    }
    validate_links_in(store, &tx, "providers", &data).await?;
    let row = store.put_in(&tx, "providers", &id, data, None).await?;
    tx.commit().await.map_err(|_| SubscriptionError::Storage)?;
    let provider = decode(&row.data)?;
    Ok((row, provider))
}

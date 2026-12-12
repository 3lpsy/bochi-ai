use crate::SubscriptionError::{self, Invalid};
use crate::catalog::Auth;
use crate::catalog::{
    Kind, ProviderConfigData, Result, SubscriptionAccountConfigData, decode, load_in,
    validate_record,
};
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_pools::SubscriptionPoolConfigData;
use bochi_ai_wire_providers::SubscriptionPlan;
use serde_json::Value;

pub async fn validate_links(store: &RecordStore, kind: &str, data: &Value) -> Result<()> {
    validate_links_in(store, store.db(), kind, data).await
}

pub async fn validate_links_in(
    store: &RecordStore,
    db: &impl sea_orm::ConnectionTrait,
    kind: &str,
    data: &Value,
) -> Result<()> {
    validate_links_for_in(store, db, kind, None, data).await
}

/// Validates record links, including inbound references when updating a named provider.
pub async fn validate_links_for_in(
    store: &RecordStore,
    db: &impl sea_orm::ConnectionTrait,
    kind: &str,
    id: Option<&str>,
    data: &Value,
) -> Result<()> {
    validate_record(kind, data)?;
    if kind == "providers" {
        if let Some(id) = id {
            validate_provider_links_in(store, db, id, data).await?;
        }
        return Ok(());
    }
    if !matches!(kind, "subscriptions" | "pools") {
        return Ok(());
    }
    let provider_id = data["provider"]
        .as_str()
        .ok_or(Invalid("missing provider"))?;
    let (_, p) = load_in::<ProviderConfigData>(store, db, "providers", provider_id).await?;
    if p.kind == Kind::Compatible {
        return Err(Invalid("choose a subscription provider"));
    }
    let plan = data
        .get("plan")
        .cloned()
        .and_then(|v| serde_json::from_value::<SubscriptionPlan>(v).ok())
        .ok_or(Invalid("choose a plan"))?;
    if !plan.is_offered_by(p.kind) {
        return Err(Invalid("that plan is not sold for this provider"));
    }
    if kind == "pools" {
        let pool: SubscriptionPoolConfigData = decode(data)?;
        for m in &pool.members {
            let (_, a) =
                load_in::<SubscriptionAccountConfigData>(store, db, "subscriptions", &m.account)
                    .await?;
            if a.provider != pool.provider || a.plan != pool.plan {
                return Err(SubscriptionError::MemberMismatch(m.account.clone()));
            }
        }
        if let Some(id) = pool.fallback {
            let (_, remote) = load_in::<ProviderConfigData>(store, db, "providers", &id).await?;
            if remote.kind != Kind::Compatible || !remote.metered || remote.auth == Auth::None {
                return Err(Invalid(
                    "fallback must be a metered provider with a managed credential",
                ));
            }
        }
    }
    Ok(())
}

/// Rejects provider edits that would break existing models, subscriptions, or pools.
pub async fn validate_provider_links_in(
    store: &RecordStore,
    db: &impl sea_orm::ConnectionTrait,
    id: &str,
    data: &Value,
) -> Result<()> {
    validate_record("providers", data)?;
    let next: ProviderConfigData = decode(data)?;
    let previous = store
        .get_in(db, "providers", id)
        .await?
        .map(|row| decode::<ProviderConfigData>(&row.data))
        .transpose()?;
    let kind_changed = previous.as_ref().is_some_and(|prev| prev.kind != next.kind);
    let direct_target = format!("provider:{id}");
    if next.kind != Kind::Compatible {
        for row in store.list_in(db, "models").await? {
            if row.data["target"] == direct_target || row.data["target"] == id {
                return Err(Invalid(
                    "provider is targeted directly by a model and must remain compatible",
                ));
            }
        }
    }
    for row in store.list_in(db, "subscriptions").await? {
        if row.data["provider"] != id {
            continue;
        }
        let account: SubscriptionAccountConfigData = decode(&row.data)?;
        if next.kind == Kind::Compatible || kind_changed || !account.plan.is_offered_by(next.kind) {
            return Err(Invalid(
                "provider kind cannot change while referenced by subscription accounts",
            ));
        }
    }
    for row in store.list_in(db, "pools").await? {
        let pool: SubscriptionPoolConfigData = decode(&row.data)?;
        if pool.provider == id
            && (next.kind == Kind::Compatible
                || kind_changed
                || !pool.plan.is_offered_by(next.kind))
        {
            return Err(Invalid(
                "provider kind cannot change while referenced by a subscription pool",
            ));
        }
        if pool.fallback.as_deref() == Some(id)
            && (next.kind != Kind::Compatible || !next.metered || next.auth == Auth::None)
        {
            return Err(Invalid(
                "provider is used as a pool fallback and must remain metered with a managed credential",
            ));
        }
    }
    Ok(())
}

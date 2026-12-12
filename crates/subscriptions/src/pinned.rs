use crate::{
    Destination, SubscriptionError,
    accounts::account,
    catalog::{ProviderConfigData, Result, load, now},
    providers,
};
use bochi_ai_record_store::RecordStore;
use bochi_ai_subscription_balancing::is_eligible_member;
use bochi_ai_wire_pools::SubscriptionPoolConfigData;

/// Recheck a long-lived connection without consuming another weighted turn or moving conversation state.
pub async fn ensure_pinned(
    store: &RecordStore,
    target: &str,
    model: &str,
    dst: &Destination,
) -> Result<()> {
    let (row, p) = load::<ProviderConfigData>(store, "providers", &dst.provider_id).await?;
    if !p.enabled || row.version != dst.provider_version {
        return Err(SubscriptionError::Unavailable);
    }
    let pool_id = target.strip_prefix("pool:").unwrap_or(target);
    let pool = if target.starts_with("provider:") {
        None
    } else {
        store.get("pools", pool_id).await?
    };
    if let Some((incarnation, generation)) = &dst.member {
        let pool: SubscriptionPoolConfigData =
            crate::catalog::decode(&pool.ok_or(SubscriptionError::Unavailable)?.data)?;
        let a = account(store, &dst.account).await?;
        let (c, tokens) = crate::candidates::current(store, &a, &pool).await?;
        if &a.row.incarnation != incarnation
            || a.provider_row.id != dst.provider_id
            || tokens.is_none_or(|token| token.generation != *generation)
        {
            return Err(SubscriptionError::Unavailable);
        }
        if !is_eligible_member(&pool, &c, model, now()) {
            return Err(SubscriptionError::Unavailable);
        }
    } else {
        if let Some(pool) = pool {
            let pool: SubscriptionPoolConfigData = crate::catalog::decode(&pool.data)?;
            if pool.fallback.as_deref() != Some(&dst.provider_id) {
                return Err(SubscriptionError::Unavailable);
            }
        } else if target.strip_prefix("provider:").unwrap_or(target) != dst.provider_id {
            return Err(SubscriptionError::Unavailable);
        }
        if providers::token(store, &row, &p).await? != dst.token {
            return Err(SubscriptionError::Unavailable);
        }
    }
    Ok(())
}

impl Destination {
    /// A subscription account serves the request, so its plan covers the cost.
    pub fn is_subscription(&self) -> bool {
        self.provider_kind != "compatible"
    }

    pub fn is_metered_fallback(&self) -> bool {
        self.metered && self.fallback.as_deref() == Some(self.provider_id.as_str())
    }

    /// Identify the resolved provider when a pool lends its subscription or uses a metered fallback.
    pub fn provider_id(&self) -> &str {
        &self.provider_id
    }
}

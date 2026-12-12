use crate::{
    catalog::{Result, SubscriptionAccountConfigData, decode},
    links::validate_links_in,
};
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_meta::RecordData;
use bochi_ai_wire_pools::{PoolMemberData, SubscriptionPoolConfigData};
use bochi_ai_wire_providers::SubscriptionPlan;
use bochi_ai_wire_subscriptions::PoolMovesData;
use sea_orm::DatabaseTransaction;

/// Follows a plan change in the same transaction: the account leaves pools of another plan,
/// and joins the provider's pool on the new plan when exactly one exists.
pub(crate) async fn move_pools(
    store: &RecordStore,
    tx: &DatabaseTransaction,
    account: &str,
    provider: &str,
    plan: SubscriptionPlan,
) -> Result<PoolMovesData> {
    let mut moves = PoolMovesData::default();
    // Each pool the account left empty, with whether a metered fallback still serves it.
    let mut emptied = Vec::new();
    let mut matching = Vec::new();
    moves.missing_pool = true;
    for row in store.list_in(tx, "pools").await? {
        let Ok(mut pool) = decode::<SubscriptionPoolConfigData>(&row.data) else {
            continue;
        };
        let is_member = pool.members.iter().any(|m| m.account == account);
        if pool.provider == provider && pool.plan == plan {
            moves.missing_pool = false;
            if !is_member {
                matching.push((row, pool));
            }
            continue;
        }
        if !is_member {
            continue;
        }
        pool.members.retain(|m| m.account != account);
        if pool.members.is_empty() {
            emptied.push((row.id.clone(), pool.fallback.is_some()));
        }
        let data = serde_json::to_value(&pool).map_err(|_| crate::SubscriptionError::Storage)?;
        store
            .put_in(tx, "pools", &row.id, data, Some(row.version))
            .await?;
        moves.left_pools.push(row.id);
    }
    if let [(row, pool)] = matching.as_mut_slice() {
        pool.members.push(PoolMemberData {
            account: account.to_owned(),
            weight: 1,
        });
        let data = serde_json::to_value(&*pool).map_err(|_| crate::SubscriptionError::Storage)?;
        // A pool that already holds a stale member stays as it is rather than failing sign-in.
        if validate_links_in(store, tx, "pools", &data).await.is_ok() {
            store
                .put_in(tx, "pools", &row.id, data, Some(row.version))
                .await?;
            moves.joined_pool = Some(row.id.clone());
        }
    }
    if !emptied.is_empty() {
        for row in store.list_in(tx, "models").await? {
            let target = row.data["target"].as_str().unwrap_or_default();
            let Some(pool) = target.strip_prefix("pool:") else {
                continue;
            };
            match emptied.iter().find(|(id, _)| id == pool) {
                Some((_, true)) => moves.fallback_models.push(row.id),
                Some((_, false)) => moves.stranded_models.push(row.id),
                None => {}
            }
        }
    }
    Ok(moves)
}

/// Moves an edited account's pools when the edit changed its plan, in the edit's transaction.
pub async fn follow_plan_change(
    store: &RecordStore,
    tx: &DatabaseTransaction,
    previous: &RecordData,
    next: &serde_json::Value,
) -> Result<PoolMovesData> {
    let old: SubscriptionAccountConfigData = decode(&previous.data)?;
    let new: SubscriptionAccountConfigData = decode(next)?;
    if old.plan == new.plan && old.provider == new.provider {
        return Ok(PoolMovesData::default());
    }
    move_pools(store, tx, &previous.id, &new.provider, new.plan).await
}

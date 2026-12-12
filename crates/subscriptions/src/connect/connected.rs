use super::account::Linked;
use crate::{accounts::account, catalog::Result, credentials::Tokens};
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_meta::RecordData;
use bochi_ai_wire_subscriptions::SubscriptionConnectedData;

/// The answer to a committed sign-in or upload. Clearing the old credential's quota errors is
/// housekeeping: a failure is logged, never reported as a failed sign-in.
pub(super) async fn connected(
    store: &RecordStore,
    provider: &RecordData,
    linked: Linked,
    email: Option<String>,
    token: &Tokens,
) -> Result<SubscriptionConnectedData> {
    let reset = match account(store, &linked.id).await {
        Ok(a) => crate::quotas::reset(store, &a, token).await,
        Err(error) => Err(error),
    };
    if let Err(error) = reset {
        tracing::warn!(account = %linked.id, %error, "could not clear quota state after sign-in");
    }
    Ok(SubscriptionConnectedData {
        account: linked.id,
        provider: provider.id.clone(),
        created: linked.created,
        email,
        plan: linked.plan,
        plan_source: linked.plan_source,
        previous_plan: linked.previous_plan,
        pool_moves: linked.pool_moves,
        expires_at: token.expires_at,
    })
}

use crate::{
    SubscriptionError,
    catalog::{Kind, ProviderConfigData, Result, decode},
    credential_state::clear,
};
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_meta::RecordData;
use bochi_ai_wire_providers::validated_base_url;
use sea_orm::DatabaseTransaction;
use serde_json::Value;

async fn retire(
    store: &RecordStore,
    tx: &DatabaseTransaction,
    resource: &str,
    owner: &RecordData,
    kind: &str,
) -> Result<()> {
    let secret = store.get_in(tx, kind, &owner.incarnation).await?;
    if secret.is_some() {
        clear(store, tx, resource, owner, kind, secret.as_ref()).await?;
    }
    Ok(())
}

pub async fn retire_rebound_credentials(
    store: &RecordStore,
    tx: &DatabaseTransaction,
    resource: &str,
    old: &RecordData,
    next: &Value,
) -> Result<()> {
    if resource == "subscriptions" {
        if old.data["provider"] != next["provider"] {
            retire(store, tx, resource, old, "sub_secret").await?;
        }
        return Ok(());
    }
    let previous: ProviderConfigData = decode(&old.data)?;
    let next: ProviderConfigData = decode(next)?;
    let same_kind = previous.kind == next.kind;
    if previous.kind == Kind::Compatible {
        if !same_kind
            || previous.auth != next.auth
            || validated_base_url(&previous)? != validated_base_url(&next)?
        {
            retire(store, tx, "providers", old, "provider_secret").await?;
        }
        return Ok(());
    }
    if same_kind
        && previous.oauth_client_id == next.oauth_client_id
        && previous.redirect_uri == next.redirect_uri
    {
        return Ok(());
    }
    // Retire the old enrollments now. Restoring a previous endpoint or client ID must not revive them.
    let mut after = None;
    loop {
        let accounts =
            bochi_ai_queries::subscription_accounts_for_provider(tx, &old.id, after.as_deref())
                .await
                .map_err(|_| SubscriptionError::Storage)?;
        let Some(last) = accounts.last() else { break };
        after = Some(last.id.clone());
        for account in &accounts {
            retire(store, tx, "subscriptions", account, "sub_secret").await?;
        }
    }
    Ok(())
}

use super::{Account, account_in};
use crate::{
    SubscriptionError,
    catalog::{Result, now},
    credential_state::{clear, ensure_generation, metadata},
    credentials,
};
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_meta::{CredentialStateData, RecordData};
use sea_orm::{DatabaseTransaction, TransactionTrait};
use serde_json::Value;

struct Enrollment {
    account: Account,
    secret: Option<RecordData>,
    state: CredentialStateData,
}

async fn enrollment(store: &RecordStore, tx: &DatabaseTransaction, id: &str) -> Result<Enrollment> {
    let account = account_in(store, tx, id).await?;
    let secret = store
        .get_in(tx, "sub_secret", &account.row.incarnation)
        .await?;
    let tokens = match &secret {
        Some(row) => credentials::open(store, &account.row, &account.provider_row, row.clone())?,
        None => None,
    };
    // Refresh keeps the enrollment ID even when the upstream rotates both access and refresh tokens.
    let configured = tokens.is_some();
    let generation = tokens
        .map(|c| c.tokens.generation)
        .unwrap_or_else(|| secret.as_ref().map_or(0, |row| row.version).to_string());
    let state = metadata(&account.row, &account.provider_row, configured, &generation);
    Ok(Enrollment {
        account,
        secret,
        state,
    })
}

pub async fn get(store: &RecordStore, id: &str) -> Result<CredentialStateData> {
    let tx = store
        .db()
        .begin()
        .await
        .map_err(|_| SubscriptionError::Storage)?;
    let state = enrollment(store, &tx, id).await?.state;
    tx.commit().await.map_err(|_| SubscriptionError::Storage)?;
    Ok(state)
}

pub async fn put(
    store: &RecordStore,
    id: &str,
    expected: &str,
    credential: &Value,
) -> Result<CredentialStateData> {
    let tx = store.begin_write().await?;
    let current = enrollment(store, &tx, id).await?;
    ensure_generation(&current.state, expected)?;
    if current
        .secret
        .as_ref()
        .and_then(|r| r.data["lease_until"].as_i64())
        .is_some_and(|until| until > now())
    {
        return Err(SubscriptionError::Conflict);
    }
    let account = current.account;
    if account.provider.kind == crate::catalog::Kind::Compatible {
        return Err(SubscriptionError::Invalid("subscription provider required"));
    }
    let token = credentials::parse(account.provider.kind, credential)?;
    credentials::save_in(
        store,
        &tx,
        &account.row,
        &account.provider_row,
        &token,
        current.secret.map(|r| r.version),
    )
    .await?;
    let state = metadata(&account.row, &account.provider_row, true, &token.generation);
    tx.commit().await.map_err(|_| SubscriptionError::Storage)?;
    Ok(state)
}

pub async fn remove(store: &RecordStore, id: &str, expected: &str) -> Result<()> {
    let tx = store.begin_write().await?;
    let current = enrollment(store, &tx, id).await?;
    ensure_generation(&current.state, expected)?;
    clear(
        store,
        &tx,
        "subscriptions",
        &current.account.row,
        "sub_secret",
        current.secret.as_ref(),
    )
    .await?;
    if let Some(quota) = store
        .get_in(&tx, "sub_quota", &current.account.row.incarnation)
        .await?
    {
        store
            .delete_in(
                &tx,
                "sub_quota",
                &current.account.row.incarnation,
                quota.version,
            )
            .await?;
    }
    tx.commit().await.map_err(|_| SubscriptionError::Storage)
}

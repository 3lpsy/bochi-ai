use super::Tokens;
use crate::SubscriptionError;
use crate::catalog::{Result, now};
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_meta::RecordData;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Vault {
    sealed: String,
    provider: String,
    lease_until: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    generation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    expires_at: Option<i64>,
}
pub(crate) struct Credential {
    pub tokens: Tokens,
    revision: i64,
    entry: Vault,
}
pub(crate) struct Metadata {
    pub generation: String,
    pub expires_at: Option<i64>,
}

fn scope(account: &RecordData, provider: &RecordData) -> String {
    let kind = provider.data["kind"].as_str().unwrap_or("");
    let client = provider.data["oauth_client_id"].as_str().unwrap_or("");
    format!(
        "subscription/{}/{}/{kind}/{client}",
        account.incarnation, provider.incarnation
    )
}
pub(crate) async fn load(
    store: &RecordStore,
    account: &RecordData,
    provider: &RecordData,
) -> Result<Option<Credential>> {
    load_in(store, store.db(), account, provider).await
}
pub(crate) async fn load_in<C: sea_orm::ConnectionTrait>(
    store: &RecordStore,
    db: &C,
    account: &RecordData,
    provider: &RecordData,
) -> Result<Option<Credential>> {
    let Some(row) = store.get_in(db, "sub_secret", &account.incarnation).await? else {
        return Ok(None);
    };
    open(store, account, provider, row)
}
/// Reads non-secret credential metadata for candidate ranking without decrypting the payload.
pub(crate) fn metadata(
    store: &RecordStore,
    account: &RecordData,
    provider: &RecordData,
    row: RecordData,
) -> Result<Option<Metadata>> {
    if row.data.is_null() {
        return Ok(None);
    }
    let entry: Vault =
        serde_json::from_value(row.data.clone()).map_err(|_| SubscriptionError::Storage)?;
    if entry.provider != scope(account, provider) {
        return Ok(None);
    }
    if let Some(generation) = entry.generation {
        return Ok(Some(Metadata {
            generation,
            expires_at: entry.expires_at,
        }));
    }
    // Legacy rows written before metadata caching fall back to decrypting once.
    Ok(open(store, account, provider, row)?.map(|c| Metadata {
        generation: c.tokens.generation,
        expires_at: c.tokens.expires_at,
    }))
}
pub(crate) fn open(
    store: &RecordStore,
    account: &RecordData,
    provider: &RecordData,
    row: RecordData,
) -> Result<Option<Credential>> {
    if row.data.is_null() {
        return Ok(None);
    }
    let entry: Vault = serde_json::from_value(row.data).map_err(|_| SubscriptionError::Storage)?;
    if entry.provider != scope(account, provider) {
        return Ok(None);
    }
    let raw = store.open(&entry.provider, &entry.sealed)?;
    let tokens = serde_json::from_slice(&raw).map_err(|_| SubscriptionError::Storage)?;
    Ok(Some(Credential {
        tokens,
        revision: row.version,
        entry,
    }))
}
fn seal_vault(
    store: &RecordStore,
    account: &RecordData,
    provider: &RecordData,
    tokens: &Tokens,
) -> Result<Vault> {
    let scope = scope(account, provider);
    let raw = serde_json::to_vec(tokens).map_err(|_| SubscriptionError::Storage)?;
    Ok(Vault {
        sealed: store.seal(&scope, &raw)?,
        provider: scope,
        lease_until: 0,
        generation: Some(tokens.generation.clone()),
        expires_at: tokens.expires_at,
    })
}
/// Persists refreshed tokens, fencing on incarnations, credential scope, and the secret lease.
pub(crate) async fn save(
    store: &RecordStore,
    account: &RecordData,
    provider: &RecordData,
    tokens: &Tokens,
    version: Option<i64>,
) -> Result<i64> {
    let tx = store.begin_write().await?;
    let entry = seal_vault(store, account, provider, tokens)?;
    let revision = write_in(store, &tx, account, provider, &entry, version, false).await?;
    tx.commit().await.map_err(|_| SubscriptionError::Storage)?;
    Ok(revision)
}

pub(crate) async fn save_in(
    store: &RecordStore,
    tx: &sea_orm::DatabaseTransaction,
    account: &RecordData,
    provider: &RecordData,
    tokens: &Tokens,
    version: Option<i64>,
) -> Result<i64> {
    let entry = seal_vault(store, account, provider, tokens)?;
    write_in(store, tx, account, provider, &entry, version, true).await
}

impl Credential {
    pub(crate) fn is_refreshing(&self) -> bool {
        self.entry.lease_until > now()
    }

    pub(crate) async fn claim_refresh(
        &mut self,
        store: &RecordStore,
        account: &RecordData,
        provider: &RecordData,
    ) -> Result<i64> {
        if self.is_refreshing() {
            return Err(SubscriptionError::Conflict);
        }
        // Only the lease changes before the provider confirms rotation.
        self.entry.lease_until = now() + 60;
        let tx = store.begin_write().await?;
        let revision = write_in(
            store,
            &tx,
            account,
            provider,
            &self.entry,
            Some(self.revision),
            false,
        )
        .await?;
        tx.commit().await.map_err(|_| SubscriptionError::Storage)?;
        Ok(revision)
    }
}

async fn write_in(
    store: &RecordStore,
    tx: &sea_orm::DatabaseTransaction,
    account: &RecordData,
    provider: &RecordData,
    entry: &Vault,
    version: Option<i64>,
    strict_version: bool,
) -> Result<i64> {
    let data = serde_json::to_value(entry).map_err(|_| SubscriptionError::Storage)?;
    let current = store
        .get_in(tx, "subscriptions", &account.id)
        .await?
        .ok_or(SubscriptionError::Missing)?;
    let owner = store
        .get_in(tx, "providers", &provider.id)
        .await?
        .ok_or(SubscriptionError::Missing)?;
    let stale_version =
        strict_version && (current.version != account.version || owner.version != provider.version);
    if current.incarnation != account.incarnation
        || owner.incarnation != provider.incarnation
        || current.data["provider"] != owner.id
        || scope(&current, &owner) != entry.provider
        || stale_version
    {
        return Err(SubscriptionError::Conflict);
    }
    let row = store
        .put_in(tx, "sub_secret", &account.incarnation, data, version)
        .await?;
    if entry.lease_until == 0 {
        bochi_ai_admin_audit::record_change(
            tx,
            "subscriptions",
            &account.id,
            "credential_updated",
            row.version,
        )
        .await
        .map_err(|_| SubscriptionError::Storage)?;
    }
    Ok(row.version)
}

use super::{binding, write_token_in};
use crate::{
    SubscriptionError,
    catalog::{Auth, Kind, ProviderConfigData, Result, load_in},
    credential_state::{clear, ensure_generation, metadata},
};
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_meta::{CredentialStateData, RecordData};
use sea_orm::{DatabaseTransaction, TransactionTrait};

struct Slot {
    owner: RecordData,
    secret: Option<RecordData>,
    state: CredentialStateData,
}

async fn slot(store: &RecordStore, tx: &DatabaseTransaction, id: &str) -> Result<Slot> {
    let (owner, config) = load_in::<ProviderConfigData>(store, tx, "providers", id).await?;
    let secret = store
        .get_in(tx, "provider_secret", &owner.incarnation)
        .await?;
    let sealed = secret.as_ref().and_then(|row| row.data["value"].as_str());
    // Older credentials carry their endpoint binding only in the authenticated ciphertext.
    let configured = if let Some(sealed) = sealed
        && config.kind == Kind::Compatible
        && config.auth != Auth::None
    {
        store.open(&binding(&owner, &config)?, sealed).is_ok()
    } else {
        false
    };
    let revision = secret.as_ref().map_or(0, |row| row.version);
    let state = metadata(&owner, &owner, configured, &revision.to_string());
    Ok(Slot {
        owner,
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
    let state = slot(store, &tx, id).await?.state;
    tx.commit().await.map_err(|_| SubscriptionError::Storage)?;
    Ok(state)
}

pub async fn put(
    store: &RecordStore,
    id: &str,
    expected: &str,
    token: &str,
) -> Result<CredentialStateData> {
    let tx = store.begin_write().await?;
    let current = slot(store, &tx, id).await?;
    ensure_generation(&current.state, expected)?;
    let revision = write_token_in(store, &tx, &current.owner, token).await?;
    let state = metadata(&current.owner, &current.owner, true, &revision.to_string());
    tx.commit().await.map_err(|_| SubscriptionError::Storage)?;
    Ok(state)
}

pub async fn remove(store: &RecordStore, id: &str, expected: &str) -> Result<()> {
    let tx = store.begin_write().await?;
    let current = slot(store, &tx, id).await?;
    ensure_generation(&current.state, expected)?;
    clear(
        store,
        &tx,
        "providers",
        &current.owner,
        "provider_secret",
        current.secret.as_ref(),
    )
    .await?;
    tx.commit().await.map_err(|_| SubscriptionError::Storage)
}

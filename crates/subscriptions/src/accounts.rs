pub mod managed;
use crate::SubscriptionError;
use crate::catalog::{Kind, ProviderConfigData, Result, SubscriptionAccountConfigData, load_in};
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_meta::RecordData;

pub(crate) struct Account {
    pub row: RecordData,
    pub info: SubscriptionAccountConfigData,
    pub provider_row: RecordData,
    pub provider: ProviderConfigData,
}
pub(crate) async fn account(store: &RecordStore, id: &str) -> Result<Account> {
    let account = account_in(store, store.db(), id).await?;
    if account.provider.kind == Kind::Compatible {
        return Err(SubscriptionError::Invalid("subscription provider required"));
    }
    Ok(account)
}

pub(crate) async fn account_in(
    store: &RecordStore,
    db: &impl sea_orm::ConnectionTrait,
    id: &str,
) -> Result<Account> {
    let (row, info) =
        load_in::<SubscriptionAccountConfigData>(store, db, "subscriptions", id).await?;
    let (provider_row, provider) =
        load_in::<ProviderConfigData>(store, db, "providers", &info.provider).await?;
    Ok(Account {
        row,
        info,
        provider_row,
        provider,
    })
}

pub async fn refresh_account(
    store: &RecordStore,
    id: &str,
    transport: &crate::Transport,
) -> Result<()> {
    let a = account(store, id).await?;
    crate::oauth::refresh_using(store, &a, transport.subscription()?).await
}

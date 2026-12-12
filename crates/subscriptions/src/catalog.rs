use crate::SubscriptionError::{self, Invalid};
use bochi_ai_record_store::RecordStore;
use bochi_ai_wire_meta::RecordData;
pub(crate) use bochi_ai_wire_meta::is_catalog_id as is_id;
use bochi_ai_wire_pools::SubscriptionPoolConfigData;
use bochi_ai_wire_providers::validated_base_url;
pub(crate) use bochi_ai_wire_providers::{
    ProviderAuth as Auth, ProviderConfigData, ProviderKind as Kind,
};
pub(crate) use bochi_ai_wire_subscriptions::SubscriptionAccountConfigData;
use serde::de::DeserializeOwned;
use serde_json::Value;
use validator::Validate;

pub(crate) type Result<T> = std::result::Result<T, SubscriptionError>;
pub(crate) fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

pub(crate) fn decode<T: DeserializeOwned>(v: &Value) -> Result<T> {
    serde_json::from_value(v.clone()).map_err(|_| Invalid("invalid record fields"))
}
pub(crate) async fn load<T: DeserializeOwned>(
    store: &RecordStore,
    kind: &str,
    id: &str,
) -> Result<(RecordData, T)> {
    load_in(store, store.db(), kind, id).await
}
pub(crate) async fn load_in<T: DeserializeOwned>(
    store: &RecordStore,
    db: &impl sea_orm::ConnectionTrait,
    kind: &str,
    id: &str,
) -> Result<(RecordData, T)> {
    if !is_id(id) {
        return Err(Invalid("invalid record identifier"));
    }
    let row = store
        .get_in(db, kind, id)
        .await?
        .ok_or(SubscriptionError::Missing)?;
    let data = decode(&row.data)?;
    Ok((row, data))
}
pub fn validate_record(kind: &str, data: &Value) -> Result<()> {
    let valid = match kind {
        "providers" => {
            let provider: ProviderConfigData = decode(data)?;
            if provider.validate().is_err() {
                // Keep a precise endpoint error for the operator who configured it.
                validated_base_url(&provider)?;
                return Err(Invalid("invalid gateway configuration"));
            }
            Ok(())
        }
        "subscriptions" => decode::<SubscriptionAccountConfigData>(data)?.validate(),
        "pools" => decode::<SubscriptionPoolConfigData>(data)?.validate(),
        _ => return Ok(()),
    };
    valid.map_err(|_| Invalid("invalid gateway configuration"))
}
